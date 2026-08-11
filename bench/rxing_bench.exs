Mix.Task.run("app.start")

defmodule RxingBench.PNG do
  @png_signature <<137, 80, 78, 71, 13, 10, 26, 10>>

  @spec blank_rgb8(pos_integer(), pos_integer()) :: binary()
  def blank_rgb8(width, height) when width > 0 and height > 0 do
    row = <<0>> <> :binary.copy(<<255, 255, 255>>, width)
    raw = :binary.copy(row, height)
    compressed = :zlib.compress(raw)

    @png_signature <>
      chunk("IHDR", <<width::32, height::32, 8, 2, 0, 0, 0>>) <>
      chunk("IDAT", compressed) <>
      chunk("IEND", <<>>)
  end

  defp chunk(type, data) when is_binary(type) and byte_size(type) == 4 do
    <<byte_size(data)::32, type::binary, data::binary, :erlang.crc32(type <> data)::32>>
  end
end

defmodule RxingBench.Heartbeat do
  @pulse_interval_ms 10
  @max_pulses 10_000

  @spec observe(String.t(), (-> term())) :: term()
  def observe(title, fun) do
    schedulers_online = :erlang.system_info(:schedulers_online)
    dirty_cpu = :erlang.system_info(:dirty_cpu_schedulers_online)
    dirty_io = :erlang.system_info(:dirty_io_schedulers)
    run_queue_before = :erlang.statistics(:run_queue)

    IO.puts("")
    IO.puts("=== #{title} ===")

    IO.puts(
      "Schedulers: online=#{schedulers_online}, dirty_cpu=#{dirty_cpu}, dirty_io=#{dirty_io}"
    )

    IO.puts("Run queue before: #{run_queue_before}")

    parent = self()
    run_ref = make_ref()

    heartbeat =
      spawn_link(fn ->
        heartbeat_loop(parent, run_ref, 0)
      end)

    send(heartbeat, {:start, run_ref})
    result = fun.()
    send(heartbeat, {:stop, run_ref})

    heartbeat_pulses =
      receive do
        {:heartbeat_done, ^run_ref, pulses} -> pulses
      after
        1_000 -> :timeout
      end

    run_queue_after = :erlang.statistics(:run_queue)

    IO.puts("Heartbeat pulses during run: #{inspect(heartbeat_pulses)}")
    IO.puts("Run queue after: #{run_queue_after}")

    result
  end

  defp heartbeat_loop(parent, run_ref, count) do
    receive do
      {:start, ^run_ref} ->
        Process.send_after(self(), {:pulse, run_ref}, @pulse_interval_ms)
        heartbeat_loop(parent, run_ref, count)

      {:pulse, ^run_ref} when count < @max_pulses ->
        Process.send_after(self(), {:pulse, run_ref}, @pulse_interval_ms)
        heartbeat_loop(parent, run_ref, count + 1)

      {:pulse, ^run_ref} ->
        heartbeat_loop(parent, run_ref, count)

      {:stop, ^run_ref} ->
        send(parent, {:heartbeat_done, run_ref, count})
    end
  end
end

defmodule RxingBench do
  @concurrency_levels [1, 2, 4, 8, 16, 32]
  @size_inputs [
    {"256x256", {256, 256}},
    {"512x512", {512, 512}},
    {"1024x768", {1024, 768}},
    {"1920x1080", {1920, 1080}},
    {"2560x1440", {2560, 1440}},
    {"3840x2160", {3840, 2160}}
  ]

  @runtime_opts [
    warmup: 1,
    time: 2,
    memory_time: 0.5,
    percentiles: [50, 95, 99],
    print: [benchmarking: true, fast_warning: false]
  ]

  @fixture_dir Path.expand("../test/fixtures", __DIR__)

  def run do
    IO.puts("Rxing benchmark script (report-only, non-gating)")
    IO.puts("This script prints latency percentiles and throughput (IPS) via Benchee.")

    benchmark_noop()
    benchmark_public_conversion()
    benchmark_required_formats_and_scenarios()
    benchmark_image_sizes()
    benchmark_concurrency()
  end

  defp benchmark_noop do
    RxingBench.Heartbeat.observe("Native boundary baseline", fn ->
      run_benchmark(
        %{
          "Rxing.Native.noop/0" => fn -> Rxing.Native.noop() end
        },
        Keyword.merge(@runtime_opts, title: "Private noop/0 boundary cost")
      )
    end)
  end

  defp benchmark_public_conversion do
    native_result = %{
      format: :qr_code,
      text: "rxing-qr-basic",
      raw_bytes: "rxing-qr-basic",
      points: [%{x: 12.5, y: 42.0}, %{x: 96.0, y: 87.25}],
      metadata: %{byte_segments: ["rxing-qr-basic"], symbology_identifier: "]Q1"}
    }

    RxingBench.Heartbeat.observe("Public result conversion", fn ->
      run_benchmark(
        %{
          "Rxing.Result.from_native/1" => fn -> Rxing.Result.from_native(native_result) end
        },
        Keyword.merge(@runtime_opts, title: "Public result conversion")
      )
    end)
  end

  defp benchmark_required_formats_and_scenarios do
    jobs = %{
      "QR decode (png)" => decode_fixture_job!("qr_basic.png", formats: [:qr_code]),
      "Data Matrix decode" => decode_fixture_job!("data_matrix.png", formats: [:data_matrix]),
      "Code 128 decode" => decode_fixture_job!("code_128.png", formats: [:code_128]),
      "EAN-13 decode" => decode_fixture_job!("ean_13.png", formats: [:ean_13]),
      "Mixed formats decode" => decode_fixture_job!("mixed_formats.png"),
      "Multiple QR decode" =>
        decode_fixture_job!("qr_multiple.png", formats: [:qr_code], max_results: 2),
      "Rotated QR (try_harder)" =>
        decode_fixture_job!("qr_rotated.png", formats: [:qr_code], try_harder: true),
      "Inverted QR (try_inverted)" =>
        decode_fixture_job!("qr_inverted.png", formats: [:qr_code], try_inverted: true),
      "Damaged QR decode" => decode_fixture_job!("qr_damaged.png", formats: [:qr_code]),
      "No barcode path" => decode_fixture_job!("no_code.png")
    }

    RxingBench.Heartbeat.observe("Required formats and scenarios", fn ->
      run_benchmark(jobs, Keyword.merge(@runtime_opts, title: "Format/scenario decode"))
    end)
  end

  defp benchmark_image_sizes do
    inputs =
      Enum.into(@size_inputs, %{}, fn {label, {width, height}} ->
        {label, RxingBench.PNG.blank_rgb8(width, height)}
      end)

    RxingBench.Heartbeat.observe("Image size sweep (256x256 to 3840x2160)", fn ->
      run_benchmark(
        %{
          "decode blank PNG by size" => fn image ->
            Rxing.decode(image)
          end
        },
        Keyword.merge(@runtime_opts, title: "Image-size sweep", inputs: inputs)
      )
    end)
  end

  defp benchmark_concurrency do
    image = fixture!("qr_multiple.png")

    Enum.each(@concurrency_levels, fn parallelism ->
      RxingBench.Heartbeat.observe("Concurrency #{parallelism}", fn ->
        run_benchmark(
          %{
            "decode/2 parallel=#{parallelism}" => fn ->
              Rxing.decode(image, formats: [:qr_code], max_results: 2)
            end
          },
          Keyword.merge(@runtime_opts,
            title: "Concurrency level #{parallelism}",
            parallel: parallelism
          )
        )
      end)
    end)
  end

  defp decode_fixture_job!(name, options \\ []) do
    image = fixture!(name)

    fn ->
      case Rxing.decode(image, options) do
        {:ok, _results} = ok ->
          ok

        {:error, reason} ->
          raise """
          benchmark fixture scenario failed for #{name} with options #{inspect(options)}:
          #{inspect(reason)}
          """
      end
    end
  end

  defp run_benchmark(jobs, options) do
    suite = Benchee.run(jobs, options)
    print_latency_percentiles(suite)
    suite
  end

  defp print_latency_percentiles(%Benchee.Suite{scenarios: scenarios}) do
    IO.puts("")
    IO.puts("Latency percentiles:")

    Enum.each(scenarios, fn scenario ->
      percentiles = scenario.run_time_data.statistics.percentiles

      IO.puts(
        "#{scenario_label(scenario)}: " <>
          "p50=#{format_duration(Map.fetch!(percentiles, 50))}, " <>
          "p95=#{format_duration(Map.fetch!(percentiles, 95))}, " <>
          "p99=#{format_duration(Map.fetch!(percentiles, 99))}"
      )
    end)
  end

  defp scenario_label(%Benchee.Scenario{input_name: input_name, name: name}) do
    if input_name == Benchee.Benchmark.no_input(), do: name, else: "#{name} [#{input_name}]"
  end

  defp format_duration(nanoseconds) when nanoseconds >= 1_000_000_000,
    do: "#{Float.round(nanoseconds / 1_000_000_000, 2)} s"

  defp format_duration(nanoseconds) when nanoseconds >= 1_000_000,
    do: "#{Float.round(nanoseconds / 1_000_000, 2)} ms"

  defp format_duration(nanoseconds) when nanoseconds >= 1_000,
    do: "#{Float.round(nanoseconds / 1_000, 2)} μs"

  defp format_duration(nanoseconds), do: "#{Float.round(nanoseconds * 1.0, 2)} ns"

  defp fixture!(name), do: File.read!(Path.join(@fixture_dir, name))
end

RxingBench.run()
