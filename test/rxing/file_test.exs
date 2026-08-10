defmodule Rxing.FileTest do
  use ExUnit.Case, async: false

  test "decode_file/2 preserves a missing path error" do
    missing_path = temporary_path("missing", ".png")

    assert {:error, {:file, :enoent}} = Rxing.decode_file(missing_path)
  end

  test "decode_file/2 preserves a directory read error" do
    path = temporary_path("directory")
    File.mkdir!(path)

    on_exit(fn -> File.rmdir(path) end)

    trace_calls({File, :read, 1}, :global, fn pid ->
      assert {:error, {:file, :eisdir}} = Rxing.decode_file(path)
      await_trace_delivery(pid)
      assert_receive {:trace_event, {:trace, ^pid, :call, {File, :read, [^path]}}}
    end)
  end

  test "decode_file/2 rejects an oversized regular file before reading it" do
    path = regular_file("too large")

    trace_calls({File, :read, 1}, :global, fn pid ->
      assert {:error, {:limit_exceeded, :max_input_bytes}} =
               Rxing.decode_file(path, max_input_bytes: 1)

      await_trace_delivery(pid)
      refute_receive {:trace_event, {:trace, ^pid, :call, {File, :read, [^path]}}}
    end)
  end

  @tag :unix
  test "decode_file/2 rechecks bytes read from a special file" do
    path = temporary_path("fifo")
    assert {"", 0} = System.cmd("mkfifo", [path])

    on_exit(fn -> File.rm(path) end)

    shell = System.find_executable("sh")

    writer =
      Port.open({:spawn_executable, shell}, [
        :binary,
        :exit_status,
        args: ["-c", "printf 'too large' > \"$1\"", "rxing-fifo-writer", path]
      ])

    trace_calls({Rxing, :native_decode, 2}, :local, fn pid ->
      assert {:error, {:limit_exceeded, :max_input_bytes}} =
               Rxing.decode_file(path, max_input_bytes: 1)

      await_trace_delivery(pid)
      refute_receive {:trace_event, {:trace, ^pid, :call, {Rxing, :native_decode, _arguments}}}
    end)

    assert_receive {^writer, {:exit_status, 0}}
  end

  defp regular_file(contents) do
    path = temporary_path("file", ".png")

    File.write!(path, contents)

    on_exit(fn -> File.rm(path) end)

    path
  end

  defp temporary_path(kind, extension \\ "") do
    suffix = :crypto.strong_rand_bytes(16) |> Base.url_encode64(padding: false)
    Path.join(System.tmp_dir!(), "rxing-#{kind}-#{suffix}#{extension}")
  end

  defp trace_calls(mfa, scope, test) do
    mfa |> elem(0) |> Code.ensure_loaded!()

    pid = self()
    tracer = spawn(fn -> relay_trace_messages(pid) end)
    monitor = Process.monitor(tracer)
    Process.put(:rxing_trace_relay, tracer)
    :erlang.trace(pid, true, [:call, {:tracer, tracer}])
    registration_count = :erlang.trace_pattern(mfa, true, [scope])

    try do
      1 = registration_count
      test.(pid)
    after
      cleanup_trace(mfa, scope, pid, tracer, monitor, registration_count)
    end
  end

  defp cleanup_trace(mfa, scope, pid, tracer, monitor, registration_count) do
    :erlang.trace(pid, false, [:call])

    try do
      await_trace_delivery(pid)
    after
      try do
        if registration_count == 1 do
          1 = :erlang.trace_pattern(mfa, false, [scope])
        end
      after
        shutdown_trace_relay(tracer, monitor)
      end
    end
  end

  defp shutdown_trace_relay(tracer, monitor) do
    send(tracer, :stop)
    await_relay_stop(monitor)
  after
    Process.demonitor(monitor, [:flush])

    if Process.alive?(tracer) do
      Process.exit(tracer, :kill)
    end

    Process.delete(:rxing_trace_relay)
    flush_trace_messages()
  end

  defp await_trace_delivery(pid) do
    reference = :erlang.trace_delivered(pid)

    receive do
      {:trace_delivered, ^pid, ^reference} -> :ok
    after
      1_000 -> raise "timed out waiting for trace delivery"
    end

    barrier = make_ref()
    tracer = Process.get(:rxing_trace_relay) || raise "trace relay is not running"
    send(tracer, {:barrier, self(), barrier})

    receive do
      {:trace_barrier, ^barrier} -> :ok
    after
      1_000 -> raise "timed out waiting for trace relay barrier"
    end
  end

  defp await_relay_stop(monitor) do
    receive do
      {:DOWN, ^monitor, :process, _tracer, :normal} -> :ok
    after
      1_000 -> raise "timed out waiting for trace relay shutdown"
    end
  end

  defp relay_trace_messages(test_process) do
    receive do
      :stop ->
        send(test_process, {:trace_relay_stopped, self()})

      {:barrier, barrier_process, reference} ->
        send(barrier_process, {:trace_barrier, reference})
        relay_trace_messages(test_process)

      message ->
        send(test_process, {:trace_event, message})
        relay_trace_messages(test_process)
    end
  end

  defp flush_trace_messages do
    receive do
      {:trace_event, {:trace, _pid, :call, _mfa}} -> flush_trace_messages()
      {:trace_delivered, _pid, _reference} -> flush_trace_messages()
      {:trace_barrier, _reference} -> flush_trace_messages()
      {:trace_relay_stopped, _tracer} -> flush_trace_messages()
    after
      0 -> :ok
    end
  end
end
