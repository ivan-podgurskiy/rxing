defmodule Rxing.NativeTest do
  use ExUnit.Case, async: true

  alias Rxing.Native
  alias Rxing.Options

  @fixture_dir Path.expand("../fixtures", __DIR__)
  @metadata_keys [
    :orientation,
    :byte_segments,
    :error_correction_level,
    :structured_append_sequence,
    :structured_append_parity,
    :symbology_identifier,
    :is_inverted,
    :is_mirrored
  ]
  @valid_png Base.decode64!(
               "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="
             )

  test "noop/0 proves the source-built NIF loads" do
    assert Native.noop() == :ok
  end

  test "decode/2 accepts the normalized native option map" do
    assert {:ok, options} = Options.normalize([])
    assert Native.decode(<<>>, options) == {:error, :invalid_image}
  end

  test "decode/2 returns an empty result vector for a valid image without barcodes" do
    assert {:ok, options} = Options.normalize([])
    assert Native.decode(@valid_png, options) == {:ok, []}
  end

  test "decode/2 encodes normalized native result maps" do
    assert {:ok, options} = Options.normalize(formats: [:qr_code], max_results: 1)
    image = File.read!(Path.join(@fixture_dir, "qr_basic.png"))

    assert {:ok, [result]} = Native.decode(image, options)
    assert result.format == :qr_code
    assert result.text == "rxing-qr-basic"
    assert result.raw_bytes == "rxing-qr-basic"
    assert Enum.all?(result.points, &match?(%{x: x, y: y} when is_float(x) and is_float(y), &1))
    assert Map.keys(result.metadata) -- @metadata_keys == []
    assert Enum.all?(result.metadata[:byte_segments] || [], &is_binary/1)
    refute Map.has_key?(result.metadata, :structured_append_sequence)
    refute Map.has_key?(result.metadata, :structured_append_parity)
  end

  test "decode/2 preserves non-UTF-8 bytes through the Rustler transport" do
    assert {:ok, options} = Options.normalize(formats: [:qr_code], max_results: 1)
    image = File.read!(Path.join(@fixture_dir, "qr_binary.png"))

    assert {:ok, [result]} = Native.decode(image, options)
    assert result.raw_bytes == <<0x72, 0x78, 0x69, 0x6E, 0x67, 0x00, 0xFF, 0xFE, 0x80, 0x42>>
    assert result.metadata.byte_segments == [result.raw_bytes]
  end

  test "decode/2 returns bounded multiple results through the Rustler transport" do
    image = File.read!(Path.join(@fixture_dir, "qr_multiple.png"))

    assert {:ok, options} = Options.normalize(formats: [:qr_code], max_results: 10)
    assert {:ok, results} = Native.decode(image, options)

    assert Enum.sort(Enum.map(results, & &1.text)) == ["Zażółć gęślą jaźń", "rxing-qr-basic"]

    assert {:ok, limited_options} = Options.normalize(formats: [:qr_code], max_results: 1)
    assert {:ok, [_single]} = Native.decode(image, limited_options)
  end

  test "decode/2 independently rejects security-sensitive bounds" do
    assert {:ok, options} = Options.normalize([])

    invalid_values = [
      formats: [],
      max_results: 0,
      max_results: 257,
      max_input_bytes: 0,
      max_width: 0,
      max_width: 4_294_967_296,
      max_height: 0,
      max_height: 4_294_967_296,
      max_pixels: 0,
      max_alloc_bytes: 0
    ]

    for {key, value} <- invalid_values do
      assert Native.decode(<<>>, Map.put(options, key, value)) ==
               {:error, {:invalid_option, key}}
    end
  end
end
