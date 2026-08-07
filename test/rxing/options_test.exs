defmodule Rxing.OptionsTest do
  use ExUnit.Case, async: true

  alias Rxing.Options

  @defaults %{
    formats: [:qr_code, :data_matrix, :code_128, :ean_13],
    try_harder: false,
    try_inverted: false,
    max_results: 32,
    max_input_bytes: 20 * 1024 * 1024,
    max_width: 10_000,
    max_height: 10_000,
    max_pixels: 40_000_000,
    max_alloc_bytes: 256 * 1024 * 1024
  }

  @u32_max 4_294_967_295
  @u64_max 18_446_744_073_709_551_615

  test "normalize/1 applies every default" do
    assert Options.normalize([]) == {:ok, @defaults}
  end

  test "normalize/1 overrides defaults" do
    assert {:ok, options} =
             Options.normalize(
               formats: [:ean_13],
               try_harder: true,
               try_inverted: true,
               max_results: 1,
               max_input_bytes: 1,
               max_width: 2,
               max_height: 3,
               max_pixels: 4,
               max_alloc_bytes: 5
             )

    assert options == %{
             formats: [:ean_13],
             try_harder: true,
             try_inverted: true,
             max_results: 1,
             max_input_bytes: 1,
             max_width: 2,
             max_height: 3,
             max_pixels: 4,
             max_alloc_bytes: 5
           }
  end

  test "formats are deduplicated in first-occurrence order" do
    assert {:ok, %{formats: [:ean_13, :qr_code]}} =
             Options.normalize(formats: [:ean_13, :qr_code, :ean_13, :qr_code])
  end

  test "unsupported format atoms have their own error" do
    assert Options.normalize(formats: [:aztec]) ==
             {:error, {:unsupported_format, :aztec}}
  end

  test "unknown and duplicate option keys identify the key" do
    assert Options.normalize(unknown: true) ==
             {:error, {:invalid_option, :unknown}}

    assert Options.normalize(max_results: 1, max_results: 2) ==
             {:error, {:invalid_option, :max_results}}
  end

  test "the outer options value must be a proper keyword list" do
    assert Options.normalize(%{}) == {:error, {:invalid_option, :options}}
    assert Options.normalize([:not_a_pair]) == {:error, {:invalid_option, :options}}

    assert Options.normalize([{:max_results, 1} | :tail]) ==
             {:error, {:invalid_option, :options}}
  end

  test "formats must be a non-empty proper list of supported atoms" do
    for value <- [[], :qr_code, [:qr_code | :tail], ["qr_code"]] do
      assert Options.normalize(formats: value) ==
               {:error, {:invalid_option, :formats}}
    end
  end

  test "boolean options accept only booleans" do
    for key <- [:try_harder, :try_inverted], value <- [nil, 0, 1, :truthy] do
      assert Options.normalize([{key, value}]) ==
               {:error, {:invalid_option, key}}
    end
  end

  test "max_results accepts only integers in 1..256" do
    for value <- [nil, false, 0, 257, 1.0] do
      assert Options.normalize(max_results: value) ==
               {:error, {:invalid_option, :max_results}}
    end

    assert {:ok, %{max_results: 1}} = Options.normalize(max_results: 1)
    assert {:ok, %{max_results: 256}} = Options.normalize(max_results: 256)
  end

  test "dimension limits accept only positive u32 values" do
    for key <- [:max_width, :max_height], value <- [nil, false, 0, -1, 1.0, @u32_max + 1] do
      assert Options.normalize([{key, value}]) ==
               {:error, {:invalid_option, key}}
    end

    assert {:ok, %{max_width: @u32_max, max_height: @u32_max}} =
             Options.normalize(max_width: @u32_max, max_height: @u32_max)
  end

  test "byte, pixel, and allocation limits accept only positive u64 values" do
    for key <- [:max_input_bytes, :max_pixels, :max_alloc_bytes],
        value <- [nil, false, 0, -1, 1.0, @u64_max + 1] do
      assert Options.normalize([{key, value}]) ==
               {:error, {:invalid_option, key}}
    end

    assert {:ok,
            %{
              max_input_bytes: @u64_max,
              max_pixels: @u64_max,
              max_alloc_bytes: @u64_max
            }} =
             Options.normalize(
               max_input_bytes: @u64_max,
               max_pixels: @u64_max,
               max_alloc_bytes: @u64_max
             )
  end
end
