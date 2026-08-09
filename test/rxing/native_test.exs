defmodule Rxing.NativeTest do
  use ExUnit.Case, async: true

  alias Rxing.Native
  alias Rxing.Options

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
