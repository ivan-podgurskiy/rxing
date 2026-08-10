defmodule RxingTest do
  use ExUnit.Case, async: false

  @fixture_dir Path.expand("fixtures", __DIR__)
  @blank_png Base.decode64!(
               "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
             )

  test "formats/0 returns only guaranteed formats in stable order" do
    assert Rxing.formats() == [:qr_code, :data_matrix, :code_128, :ean_13]
  end

  test "decode/2 rejects a non-binary image before options" do
    trace_native_decode(fn pid ->
      assert {:error, {:invalid_option, :image}} = Rxing.decode(:not_binary, formats: [])
      await_trace_delivery(pid)
      refute_receive {:trace_event, {:trace, ^pid, :call, {Rxing, :native_decode, _arguments}}}
    end)
  end

  test "decode/2 rejects invalid options" do
    trace_native_decode(fn pid ->
      assert {:error, {:invalid_option, :max_results}} =
               Rxing.decode(@blank_png, max_results: 1, max_results: 1)

      await_trace_delivery(pid)
      refute_receive {:trace_event, {:trace, ^pid, :call, {Rxing, :native_decode, _arguments}}}
    end)
  end

  test "decode/2 rejects input larger than max_input_bytes" do
    trace_native_decode(fn pid ->
      assert {:error, {:limit_exceeded, :max_input_bytes}} =
               Rxing.decode(@blank_png, max_input_bytes: byte_size(@blank_png) - 1)

      await_trace_delivery(pid)
      refute_receive {:trace_event, {:trace, ^pid, :call, {Rxing, :native_decode, _arguments}}}
    end)
  end

  test "decode/2 returns an empty list for an image without barcodes" do
    assert {:ok, []} = Rxing.decode(@blank_png)
  end

  test "decode/2 converts native results into public result structs" do
    image = File.read!(Path.join(@fixture_dir, "qr_basic.png"))

    assert {:ok, [%Rxing.Result{} = result]} = Rxing.decode(image, formats: [:qr_code])
    assert result.format == :qr_code
    assert result.text == "rxing-qr-basic"
    assert result.raw_bytes == "rxing-qr-basic"
    assert Enum.all?(result.points, &match?(%{x: x, y: y} when is_float(x) and is_float(y), &1))
    assert result.metadata[:byte_segments] == ["rxing-qr-basic"]
  end

  test "decode/2 preserves native result order" do
    image = File.read!(Path.join(@fixture_dir, "qr_multiple.png"))
    options = [formats: [:qr_code], max_results: 10]
    assert {:ok, normalized_options} = Rxing.Options.normalize(options)
    assert {:ok, native_results} = Rxing.Native.decode(image, normalized_options)
    assert {:ok, results} = Rxing.decode(image, options)

    assert Enum.map(results, & &1.text) == Enum.map(native_results, & &1.text)
  end

  test "decode_one/2 forces one result after validating duplicate options" do
    image = File.read!(Path.join(@fixture_dir, "qr_multiple.png"))

    trace_native_decode(fn pid ->
      assert {:error, {:invalid_option, :max_results}} =
               Rxing.decode_one(image, max_results: 2, max_results: 2)

      await_trace_delivery(pid)
      refute_receive {:trace_event, {:trace, ^pid, :call, {Rxing, :native_decode, _arguments}}}
    end)

    trace_native_decode(fn pid ->
      assert {:ok, %Rxing.Result{}} =
               Rxing.decode_one(image, formats: [:qr_code], max_results: 2)

      await_trace_delivery(pid)

      assert_receive {:trace_event,
                      {:trace, ^pid, :call, {Rxing, :native_decode, [^image, native_options]}}}

      assert native_options.max_results == 1
    end)
  end

  defp trace_native_decode(test) do
    trace_calls({Rxing, :native_decode, 2}, test)
  end

  defp trace_calls(mfa, test) do
    mfa |> elem(0) |> Code.ensure_loaded!()

    pid = self()
    tracer = spawn(fn -> relay_trace_messages(pid) end)
    monitor = Process.monitor(tracer)
    Process.put(:rxing_trace_relay, tracer)
    :erlang.trace(pid, true, [:call, {:tracer, tracer}])
    registration_count = :erlang.trace_pattern(mfa, true, [:local])

    try do
      1 = registration_count
      test.(pid)
    after
      cleanup_trace(mfa, :local, pid, tracer, monitor, registration_count)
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

  test "decode_one/2 returns not_found for an image without barcodes" do
    assert {:error, :not_found} = Rxing.decode_one(@blank_png)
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
