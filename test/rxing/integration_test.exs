defmodule Rxing.IntegrationTest do
  use ExUnit.Case, async: false

  @fixture_dir Path.expand("../fixtures", __DIR__)
  @input_bytes_virtual_fixture_size 20_972_673
  @input_bytes_virtual_fixture_sha256 "fec77d9555996158d8ddb3601d5c63ada0454b62fb114c1fdaeb46e1e7582578"

  test "decode/2 preserves QR text, binary bytes, and public point maps" do
    # Regression: result normalization could lose non-UTF-8 raw bytes or expose malformed points.
    assert_result("qr_basic.png", :qr_code, "rxing-qr-basic", "rxing-qr-basic")

    assert {:ok, [binary]} = Rxing.decode(fixture!("qr_binary.png"), formats: [:qr_code])
    assert binary.format == :qr_code
    assert binary.text == nil
    assert binary.raw_bytes == <<0x72, 0x78, 0x69, 0x6E, 0x67, 0x00, 0xFF, 0xFE, 0x80, 0x42>>
    assert_points(binary.points)
  end

  test "decode/2 recognizes every guaranteed barcode format and filters by the requested format" do
    # Regression: a reader order or format-hint regression could silently drop a guaranteed format.
    assert_result(
      "data_matrix.png",
      :data_matrix,
      "RXING-DATA-MATRIX",
      <<230, 199, 159, 171, 226, 77, 183, 208, 114, 79, 31, 211, 47, 254, 89, 129>>
    )

    assert_result(
      "code_128.png",
      :code_128,
      "RXING-CODE128",
      <<104, 50, 56, 41, 46, 39, 13, 35, 47, 36, 37, 17, 18, 24, 95, 106>>
    )

    assert_result("ean_13.png", :ean_13, "5901234123457", nil)

    assert {:ok, []} = Rxing.decode(fixture!("data_matrix.png"), formats: [:qr_code])
    assert {:ok, []} = Rxing.decode(fixture!("code_128.png"), formats: [:ean_13])
    assert {:ok, []} = Rxing.decode(fixture!("ean_13.png"), formats: [:code_128])
  end

  test "decode/2 accepts every enabled image encoding for a QR fixture" do
    # Regression: changing image crate features or content sniffing could reject an enabled format.
    for name <- ["qr_jpeg.jpg", "qr_gif.gif", "qr_bmp.bmp", "qr_webp.webp"] do
      assert_result(name, :qr_code, "rxing-qr-basic", "rxing-qr-basic")
    end
  end

  test "decode/2 handles Unicode, damage, rotation, inversion, multiple symbols, and mixed formats" do
    # Regression: option propagation or multi-result scanning could drop supported QR and mixed symbols.
    assert_result("qr_unicode.png", :qr_code, "Zażółć gęślą jaźń", "Zażółć gęślą jaźń")
    assert_result("qr_damaged.png", :qr_code, "rxing-qr-basic", "rxing-qr-basic")

    assert_result(
      "qr_rotated.png",
      :qr_code,
      "rxing-qr-basic",
      "rxing-qr-basic",
      try_harder: true
    )

    assert {:ok, []} = Rxing.decode(fixture!("code_128_rotated.png"), formats: [:code_128])

    assert_result(
      "code_128_rotated.png",
      :code_128,
      "RXING-CODE128",
      <<104, 50, 56, 41, 46, 39, 13, 35, 47, 36, 37, 17, 18, 24, 95, 106>>,
      try_harder: true
    )

    assert {:ok, []} = Rxing.decode(fixture!("qr_inverted.png"), formats: [:qr_code])

    assert_result(
      "qr_inverted.png",
      :qr_code,
      "rxing-qr-basic",
      "rxing-qr-basic",
      try_inverted: true
    )

    assert {:ok, multiple} = Rxing.decode(fixture!("qr_multiple.png"), formats: [:qr_code])

    assert Enum.sort(Enum.map(multiple, & &1.text)) == ["Zażółć gęślą jaźń", "rxing-qr-basic"]
    assert Enum.all?(multiple, &(&1.format == :qr_code))
    assert Enum.all?(multiple, &(is_binary(&1.raw_bytes) and &1.raw_bytes == &1.text))
    assert Enum.all?(multiple, &(assert_points(&1.points) == :ok))

    assert {:ok, mixed} = Rxing.decode(fixture!("mixed_formats.png"))

    assert Enum.sort(Enum.map(mixed, &{&1.format, &1.text, &1.raw_bytes})) == [
             {:code_128, "RXING-CODE128",
              <<104, 50, 56, 41, 46, 39, 13, 35, 47, 36, 37, 17, 18, 24, 95, 106>>},
             {:qr_code, "rxing-qr-basic", "rxing-qr-basic"}
           ]

    assert Enum.all?(mixed, &(assert_points(&1.points) == :ok))

    assert {:ok, [code_128]} = Rxing.decode(fixture!("mixed_formats.png"), formats: [:code_128])
    assert code_128.text == "RXING-CODE128"

    assert code_128.raw_bytes ==
             <<104, 50, 56, 41, 46, 39, 13, 35, 47, 36, 37, 17, 18, 24, 95, 106>>

    assert_points(code_128.points)
  end

  test "decode/2 classifies malformed images, option errors, and recognition misses in the public vocabulary" do
    # Regression: native error handling could leak decoder-specific failures instead of stable errors.
    assert {:error, :invalid_image} = Rxing.decode(<<>>)

    assert {:error, :invalid_image} =
             Rxing.decode(<<0x8B, 0x16, 0xFD, 0x20, 0xC4, 0x7A, 0x91, 0x5E, 0x03, 0xD8>>)

    assert {:error, :invalid_image} = Rxing.decode(fixture!("truncated_png.png"))
    assert {:error, :invalid_image} = Rxing.decode(fixture!("truncated_jpeg.jpg"))

    assert {:error, {:unsupported_format, :aztec}} =
             Rxing.decode(fixture!("no_code.png"), formats: [:aztec])

    assert {:ok, []} = Rxing.decode(fixture!("no_code.png"))
  end

  test "decode/2 lets matching input, dimension, and pixel limit opt-ins through" do
    # Regression: bound checks could be skipped, mislabeled, or alter unrelated limits.
    input_above_default = input_bytes_virtual_fixture!()

    no_code = fixture!("no_code.png")

    assert byte_size(input_above_default) == @input_bytes_virtual_fixture_size

    assert Base.encode16(:crypto.hash(:sha256, input_above_default), case: :lower) ==
             @input_bytes_virtual_fixture_sha256

    assert {:error, {:limit_exceeded, :max_input_bytes}} = Rxing.decode(input_above_default)

    assert {:ok, []} =
             Rxing.decode(input_above_default, max_input_bytes: byte_size(input_above_default))

    assert {:error, {:limit_exceeded, :max_width}} = Rxing.decode(fixture!("oversized_width.png"))

    assert {:error, {:limit_exceeded, :max_height}} =
             Rxing.decode(fixture!("oversized_height.png"))

    assert {:error, {:limit_exceeded, :max_pixels}} =
             Rxing.decode(fixture!("oversized_pixels.png"))

    assert {:ok, []} = Rxing.decode(fixture!("wide_no_code.png"), max_width: 10_001)
    assert {:ok, []} = Rxing.decode(fixture!("tall_no_code.png"), max_height: 10_001)

    assert {:error, {:limit_exceeded, :max_alloc_bytes}} =
             Rxing.decode(no_code, max_alloc_bytes: 1)

    assert {:ok, []} = Rxing.decode(no_code, max_alloc_bytes: 1_000_000)

    assert {:ok, []} = Rxing.decode(fixture!("pixel_limit.jpg"), max_pixels: 40_010_000)
  end

  defp assert_result(name, format, text, raw_bytes, options \\ []) do
    assert {:ok, [result]} =
             Rxing.decode(fixture!(name), Keyword.put(options, :formats, [format]))

    assert result.format == format
    assert result.text == text
    assert result.raw_bytes == raw_bytes
    assert_points(result.points)
  end

  defp assert_points(points) when is_list(points) and points != [] do
    assert Enum.all?(points, &match?(%{x: x, y: y} when is_float(x) and is_float(y), &1))
    :ok
  end

  defp input_bytes_virtual_fixture! do
    fixture!("no_code.png") <> :binary.copy(<<0>>, 20 * 1024 * 1024)
  end

  defp fixture!(name), do: File.read!(Path.join(@fixture_dir, name))
end
