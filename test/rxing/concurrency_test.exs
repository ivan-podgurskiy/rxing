defmodule Rxing.ConcurrencyTest do
  use ExUnit.Case, async: false

  @fixture Path.expand("../fixtures/qr_multiple.png", __DIR__)
  @concurrency 8
  @repetitions 6
  @timeout 15_000
  @heartbeat_max_pulses 512
  @native_decode_mfa {Rxing, :native_decode, 2}

  test "eight concurrent dirty decodes leave the BEAM heartbeat runnable during the native boundary" do
    # Regression: removing DirtyCpu scheduling could monopolize normal schedulers and prevent
    # unrelated BEAM work from running while real native decode calls are in flight.
    image = File.read!(@fixture)
    parent = self()
    run_ref = make_ref()
    supervisor = start_supervised!(Task.Supervisor)

    {heartbeat, heartbeat_monitor} =
      spawn_monitor(fn -> heartbeat_loop(parent, run_ref, 0, @heartbeat_max_pulses, nil) end)

    try do
      with_native_trace(parent, run_ref, fn trace_context ->
        runner =
          Task.Supervisor.async_nolink(supervisor, fn ->
            Task.Supervisor.async_stream_nolink(
              supervisor,
              1..@concurrency,
              fn worker -> decode_workload(worker, parent, image, run_ref) end,
              max_concurrency: 8,
              ordered: false,
              timeout: @timeout,
              on_timeout: :kill_task
            )
            |> Enum.to_list()
          end)

        try do
          workers = await_workers_and_enable_trace(@concurrency, run_ref, trace_context)
          Enum.each(workers, &send(&1, {:decode_start, run_ref}))
          await_native_decode_call_trace(run_ref)
          send(heartbeat, {:heartbeat_start, run_ref})

          heartbeat_ticks =
            await_workers_finished(@concurrency, heartbeat, run_ref, [], MapSet.new())

          native_intervals = finish_native_trace(trace_context, run_ref)

          assert Enum.any?(heartbeat_ticks)
          assert_heartbeat_tick_inside_native_decode(native_intervals, heartbeat_ticks)

          Enum.each(workers, &send(&1, {:decode_complete, run_ref}))
          assert_documented_workload_replies(Task.await(runner, @timeout))
        after
          shutdown_runner(runner)
        end
      end)
    after
      cleanup_workers_and_heartbeat(supervisor, heartbeat, heartbeat_monitor, run_ref)
    end
  end

  defp decode_workload(worker, parent, image, run_ref) do
    send(parent, {:decode_worker_ready, run_ref, worker, self()})

    receive do
      {:decode_start, ^run_ref} -> :ok
    end

    replies =
      for _ <- 1..@repetitions do
        Rxing.decode(image, formats: [:qr_code], max_results: 2)
      end

    send(parent, {:decode_worker_finished, run_ref, self()})

    receive do
      {:decode_complete, ^run_ref} -> replies
    end
  end

  defp heartbeat_loop(parent, run_ref, count, remaining, waiting_for) do
    receive do
      {:heartbeat_start, ^run_ref} when count == 0 and is_nil(waiting_for) ->
        send(self(), {:heartbeat_pulse, run_ref})
        heartbeat_loop(parent, run_ref, count, remaining, waiting_for)

      {:heartbeat_pulse, ^run_ref} when remaining > 0 and is_nil(waiting_for) ->
        next_count = count + 1
        send(parent, {:heartbeat_tick, run_ref, next_count, System.monotonic_time()})
        heartbeat_loop(parent, run_ref, next_count, remaining - 1, next_count)

      {:heartbeat_ack, ^run_ref, ^waiting_for} when is_integer(waiting_for) ->
        if remaining > 0 do
          send(self(), {:heartbeat_pulse, run_ref})
        else
          send(parent, {:heartbeat_exhausted, run_ref})
        end

        heartbeat_loop(parent, run_ref, count, remaining, nil)

      {:heartbeat_stop, ^run_ref} ->
        send(parent, {:heartbeat_stopped, run_ref})
    end
  end

  defp with_native_trace(parent, run_ref, test) do
    Code.ensure_loaded!(Rxing)
    {tracer, tracer_monitor} = spawn_monitor(fn -> trace_relay(parent, run_ref) end)
    trace_context = %{tracer: tracer, tracer_monitor: tracer_monitor}

    try do
      assert 1 = :erlang.trace_pattern(@native_decode_mfa, return_trace_match_spec(), [:local])
      test.(trace_context)
    after
      cleanup_native_trace(trace_context, run_ref)
    end
  end

  defp return_trace_match_spec, do: [{:_, [], [{:return_trace}]}]

  defp await_workers_and_enable_trace(count, run_ref, trace_context) do
    for _ <- 1..count do
      receive do
        {:decode_worker_ready, ^run_ref, _worker, worker_pid} ->
          track_worker(worker_pid, run_ref)

          assert 1 =
                   :erlang.trace(worker_pid, true, [
                     :call,
                     :monotonic_timestamp,
                     {:tracer, trace_context.tracer}
                   ])

          worker_pid
      after
        @timeout ->
          flunk("timed out waiting for #{count} concurrent decode workers to become ready")
      end
    end
  end

  defp await_workers_finished(total, heartbeat, run_ref, heartbeat_ticks, finished_workers) do
    if MapSet.size(finished_workers) == total do
      Enum.reverse(heartbeat_ticks)
    else
      receive do
        {:heartbeat_tick, ^run_ref, sequence, tick_at} ->
          send(heartbeat, {:heartbeat_ack, run_ref, sequence})

          await_workers_finished(
            total,
            heartbeat,
            run_ref,
            [tick_at | heartbeat_ticks],
            finished_workers
          )

        {:decode_worker_finished, ^run_ref, worker_pid} ->
          await_workers_finished(
            total,
            heartbeat,
            run_ref,
            heartbeat_ticks,
            MapSet.put(finished_workers, worker_pid)
          )

        {:heartbeat_exhausted, ^run_ref} ->
          await_workers_finished(total, heartbeat, run_ref, heartbeat_ticks, finished_workers)
      after
        @timeout -> flunk("concurrent decode workers did not complete their native calls")
      end
    end
  end

  defp finish_native_trace(trace_context, run_ref) do
    cleanup_native_trace(trace_context, run_ref)
    native_call_intervals(collect_native_trace_events(run_ref, []))
  end

  defp await_native_decode_call_trace(run_ref) do
    receive do
      {:native_trace_event, ^run_ref, event} ->
        buffer_native_trace_event(run_ref, event)

        if native_decode_call_trace?(event) do
          :ok
        else
          await_native_decode_call_trace(run_ref)
        end
    after
      @timeout -> flunk("timed out waiting for a traced Rxing.native_decode/2 call")
    end
  end

  defp native_decode_call_trace?(
         {:trace_ts, _worker, :call, {Rxing, :native_decode, [_binary, _options]}, _timestamp}
       ),
       do: true

  defp native_decode_call_trace?(_event), do: false

  defp cleanup_native_trace(trace_context, run_ref) do
    unless Process.get({__MODULE__, run_ref, :native_trace_cleaned}, false) do
      Process.put({__MODULE__, run_ref, :native_trace_cleaned}, :closing)

      try do
        disable_worker_tracing(run_ref)
        synchronize_trace_delivery(run_ref, trace_context.tracer)
      after
        try do
          :erlang.trace_pattern(@native_decode_mfa, false, [:local])
        after
          try do
            stop_trace_relay(trace_context, run_ref)
          after
            Process.put({__MODULE__, run_ref, :native_trace_cleaned}, true)
          end
        end
      end
    end
  end

  defp disable_worker_tracing(run_ref) do
    for {worker, _monitor} <- worker_monitors(run_ref), Process.alive?(worker) do
      :erlang.trace(worker, false, [:call])
    end
  end

  defp synchronize_trace_delivery(run_ref, tracer) do
    for {worker, _monitor} <- worker_monitors(run_ref), Process.alive?(worker) do
      delivery_ref = :erlang.trace_delivered(worker)

      receive do
        {:trace_delivered, ^worker, ^delivery_ref} -> :ok
      after
        @timeout -> flunk("timed out waiting for native trace delivery from #{inspect(worker)}")
      end
    end

    barrier = make_ref()
    send(tracer, {:trace_barrier, self(), run_ref, barrier})

    receive do
      {:native_trace_barrier, ^run_ref, ^barrier} -> :ok
    after
      @timeout -> flunk("timed out waiting for native trace relay barrier")
    end
  end

  defp stop_trace_relay(%{tracer: tracer, tracer_monitor: monitor}, run_ref) do
    if Process.alive?(tracer) do
      send(tracer, {:trace_stop, run_ref})

      receive do
        {:native_trace_stopped, ^run_ref} -> :ok
      after
        @timeout -> Process.exit(tracer, :kill)
      end
    end

    await_down(tracer, monitor)
  after
    Process.demonitor(monitor, [:flush])
  end

  defp trace_relay(test_process, run_ref) do
    receive do
      {:trace_stop, ^run_ref} ->
        send(test_process, {:native_trace_stopped, run_ref})

      {:trace_barrier, barrier_process, ^run_ref, barrier} ->
        send(barrier_process, {:native_trace_barrier, run_ref, barrier})
        trace_relay(test_process, run_ref)

      trace_message ->
        send(test_process, {:native_trace_event, run_ref, trace_message})
        trace_relay(test_process, run_ref)
    end
  end

  defp collect_native_trace_events(run_ref, events) do
    buffered_events =
      Process.get({__MODULE__, run_ref, :native_trace_events}, []) |> Enum.reverse()

    Process.delete({__MODULE__, run_ref, :native_trace_events})
    collect_native_trace_events_from_mailbox(run_ref, buffered_events ++ Enum.reverse(events))
  end

  defp collect_native_trace_events_from_mailbox(run_ref, events) do
    receive do
      {:native_trace_event, ^run_ref, event} ->
        collect_native_trace_events_from_mailbox(run_ref, [event | events])
    after
      0 -> Enum.reverse(events)
    end
  end

  defp buffer_native_trace_event(run_ref, event) do
    events = Process.get({__MODULE__, run_ref, :native_trace_events}, [])
    Process.put({__MODULE__, run_ref, :native_trace_events}, [event | events])
  end

  defp native_call_intervals(events) do
    {open_calls, intervals} =
      Enum.reduce(events, {%{}, []}, fn
        {:trace_ts, worker, :call, {Rxing, :native_decode, [_binary, _options]}, started_at},
        {open_calls, intervals} ->
          {Map.put(open_calls, worker, started_at), intervals}

        {:trace_ts, worker, :return_from, {Rxing, :native_decode, 2}, _reply, finished_at},
        {open_calls, intervals} ->
          case Map.pop(open_calls, worker) do
            {nil, remaining_calls} ->
              {remaining_calls, intervals}

            {started_at, remaining_calls} ->
              {remaining_calls, [{started_at, finished_at} | intervals]}
          end

        _other, state ->
          state
      end)

    assert open_calls == %{}
    assert length(intervals) == @concurrency * @repetitions
    intervals
  end

  defp assert_heartbeat_tick_inside_native_decode(native_intervals, heartbeat_ticks) do
    assert Enum.any?(heartbeat_ticks, fn tick_at ->
             Enum.any?(native_intervals, fn {started_at, finished_at} ->
               started_at < tick_at and tick_at < finished_at
             end)
           end),
           "no heartbeat timestamp fell strictly inside a traced Rxing.native_decode/2 interval"
  end

  defp assert_documented_workload_replies(workloads) when is_list(workloads) do
    assert length(workloads) == @concurrency

    assert Enum.all?(workloads, fn
             {:ok, replies} when is_list(replies) and length(replies) == @repetitions ->
               Enum.all?(replies, &documented_decode_reply?/1)

             _other ->
               false
           end)
  end

  defp documented_decode_reply?({:ok, results}) when is_list(results),
    do: Enum.all?(results, &documented_result?/1)

  defp documented_decode_reply?({:error, :invalid_image}), do: true
  defp documented_decode_reply?({:error, :internal_error}), do: true
  defp documented_decode_reply?({:error, {:unsupported_format, _format}}), do: true
  defp documented_decode_reply?({:error, {:invalid_option, key}}) when is_atom(key), do: true

  defp documented_decode_reply?({:error, {:limit_exceeded, key}})
       when key in [:max_input_bytes, :max_width, :max_height, :max_pixels, :max_alloc_bytes],
       do: true

  defp documented_decode_reply?(_reply), do: false

  defp documented_result?(%Rxing.Result{
         format: format,
         text: text,
         raw_bytes: raw_bytes,
         points: points,
         metadata: metadata
       })
       when format in [:qr_code, :data_matrix, :code_128, :ean_13] and
              is_list(points) and is_map(metadata) do
    documented_text?(text) and documented_raw_bytes?(raw_bytes) and
      Enum.all?(points, &documented_point?/1)
  end

  defp documented_result?(_result), do: false
  defp documented_text?(nil), do: true

  defp documented_text?(text) when is_binary(text) and byte_size(text) > 0,
    do: String.valid?(text)

  defp documented_text?(_text), do: false
  defp documented_raw_bytes?(nil), do: true
  defp documented_raw_bytes?(raw_bytes) when is_binary(raw_bytes), do: byte_size(raw_bytes) > 0
  defp documented_raw_bytes?(_raw_bytes), do: false

  defp documented_point?(%{x: x, y: y} = point) when is_float(x) and is_float(y),
    do: map_size(point) == 2

  defp documented_point?(_point), do: false

  defp track_worker(worker_pid, run_ref) do
    monitor = Process.monitor(worker_pid)

    Process.put({__MODULE__, run_ref, :worker_monitors}, [
      {worker_pid, monitor} | worker_monitors(run_ref)
    ])
  end

  defp worker_monitors(run_ref), do: Process.get({__MODULE__, run_ref, :worker_monitors}, [])

  defp cleanup_workers_and_heartbeat(supervisor, heartbeat, heartbeat_monitor, run_ref) do
    shutdown_workers(run_ref)
  after
    cleanup_heartbeat_and_supervisor(supervisor, heartbeat, heartbeat_monitor, run_ref)
  end

  defp cleanup_heartbeat_and_supervisor(supervisor, heartbeat, heartbeat_monitor, run_ref) do
    stop_heartbeat(heartbeat, heartbeat_monitor, run_ref)
  after
    cleanup_supervisor_and_registry(supervisor, run_ref)
  end

  defp cleanup_supervisor_and_registry(supervisor, run_ref) do
    shutdown_supervisor(supervisor)
  after
    Process.delete({__MODULE__, run_ref, :worker_monitors})
    Process.delete({__MODULE__, run_ref, :native_trace_cleaned})
    Process.delete({__MODULE__, run_ref, :native_trace_events})
    flush_run_messages(run_ref)
  end

  defp shutdown_runner(runner) do
    Task.shutdown(runner, :brutal_kill)
  after
    Process.demonitor(runner.ref, [:flush])
  end

  defp shutdown_workers(run_ref) do
    errors =
      Enum.reduce(worker_monitors(run_ref), [], fn {worker, monitor}, errors ->
        try do
          shutdown_monitored_process(worker, monitor)
          errors
        catch
          kind, reason -> [{worker, {kind, reason}} | errors]
        end
      end)

    if errors != [] do
      flunk("failed to clean up workers: #{inspect(Enum.reverse(errors))}")
    end
  end

  defp stop_heartbeat(heartbeat, monitor, run_ref) do
    if Process.alive?(heartbeat) do
      send(heartbeat, {:heartbeat_stop, run_ref})

      receive do
        {:heartbeat_stopped, ^run_ref} -> :ok
      after
        @timeout -> Process.exit(heartbeat, :kill)
      end
    end

    await_down(heartbeat, monitor)
  after
    Process.demonitor(monitor, [:flush])
  end

  defp shutdown_supervisor(supervisor) do
    if Process.alive?(supervisor), do: Supervisor.stop(supervisor, :shutdown, @timeout)
  end

  defp shutdown_monitored_process(process, monitor) do
    if Process.alive?(process), do: Process.exit(process, :kill)
    await_down(process, monitor)
  after
    Process.demonitor(monitor, [:flush])
  end

  defp await_down(process, monitor) do
    receive do
      {:DOWN, ^monitor, :process, ^process, _reason} -> :ok
    after
      @timeout ->
        Process.exit(process, :kill)

        receive do
          {:DOWN, ^monitor, :process, ^process, _reason} -> :ok
        after
          @timeout -> flunk("timed out terminating monitored process #{inspect(process)}")
        end
    end
  end

  defp flush_run_messages(run_ref) do
    receive do
      {:decode_worker_ready, ^run_ref, _worker, _worker_pid} -> flush_run_messages(run_ref)
      {:decode_worker_finished, ^run_ref, _worker_pid} -> flush_run_messages(run_ref)
      {:heartbeat_tick, ^run_ref, _sequence, _tick_at} -> flush_run_messages(run_ref)
      {:heartbeat_exhausted, ^run_ref} -> flush_run_messages(run_ref)
      {:heartbeat_stopped, ^run_ref} -> flush_run_messages(run_ref)
      {:native_trace_event, ^run_ref, _event} -> flush_run_messages(run_ref)
      {:native_trace_barrier, ^run_ref, _barrier} -> flush_run_messages(run_ref)
      {:native_trace_stopped, ^run_ref} -> flush_run_messages(run_ref)
      {:trace_delivered, _worker, _delivery_ref} -> flush_run_messages(run_ref)
    after
      0 -> :ok
    end
  end
end
