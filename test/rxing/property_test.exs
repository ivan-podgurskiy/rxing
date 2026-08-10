defmodule Rxing.PropertyTest do
  use ExUnit.Case, async: true
  use ExUnitProperties

  alias Rxing.Native
  alias Rxing.Options

  @format_lists [
    [:qr_code],
    [:data_matrix],
    [:code_128],
    [:ean_13],
    [:qr_code, :data_matrix, :code_128, :ean_13]
  ]
  @option_keys [
    :formats,
    :try_harder,
    :try_inverted,
    :max_results,
    :max_input_bytes,
    :max_width,
    :max_height,
    :max_pixels,
    :max_alloc_bytes
  ]
  @limit_keys [:max_input_bytes, :max_width, :max_height, :max_pixels, :max_alloc_bytes]
  @u32_max 4_294_967_295
  @u64_max 18_446_744_073_709_551_615

  property "malformed image binaries and option terms stay within decode/2's documented reply vocabulary" do
    # Regression: an unhandled native decode error or an invalid option shape could escape
    # Rxing.decode/2 as an exception, throw, exit, or unstable error term.
    check all(
            image <- binary(min_length: 0, max_length: 2_048),
            options <- arbitrary_option_term(),
            max_runs: 120,
            max_size: 12
          ) do
      assert {:reply, reply} = invoke_decode(image, options)
      assert documented_decode_reply?(reply)
    end
  end

  property "every accepted complete resource option map survives normalization and native validation" do
    # Regression: a checked conversion at the NIF boundary could reject or alter an accepted
    # u32/u64 resource value, even though normalization accepted it.
    check all(
            formats <- member_of(@format_lists),
            try_harder <- boolean(),
            try_inverted <- boolean(),
            max_results <- integer(1..256),
            max_input_bytes <- positive_u64(),
            max_width <- positive_u32(),
            max_height <- positive_u32(),
            max_pixels <- positive_u64(),
            max_alloc_bytes <- positive_u64(),
            max_runs: 80,
            max_size: 12
          ) do
      expected = %{
        formats: formats,
        try_harder: try_harder,
        try_inverted: try_inverted,
        max_results: max_results,
        max_input_bytes: max_input_bytes,
        max_width: max_width,
        max_height: max_height,
        max_pixels: max_pixels,
        max_alloc_bytes: max_alloc_bytes
      }

      assert {:ok, normalized} = Options.normalize(Map.to_list(expected))
      assert normalized == expected

      # Empty bytes deliberately reach native option decoding but cannot describe an image.
      # :invalid_image therefore proves validation accepted the normalized option map without
      # allocating an image for boundary-sized limits.
      assert Native.decode(<<>>, normalized) == {:error, :invalid_image}
    end
  end

  test "resource boundaries preserve accepted maxima and reject just-outside values" do
    # Regression: changing Elixir or Rust integer conversion could wrap a resource limit,
    # reject a documented maximum, or accept zero/one-past-the-maximum.
    accepted = [
      max_width: @u32_max,
      max_height: @u32_max,
      max_input_bytes: @u64_max,
      max_pixels: @u64_max,
      max_alloc_bytes: @u64_max
    ]

    assert {:ok, normalized} = Options.normalize(accepted)

    assert Map.take(normalized, Keyword.keys(accepted)) == Map.new(accepted)
    assert Native.decode(<<>>, normalized) == {:error, :invalid_image}

    for {key, value} <- [
          {:max_width, 0},
          {:max_height, 0},
          {:max_width, @u32_max + 1},
          {:max_height, @u32_max + 1},
          {:max_input_bytes, 0},
          {:max_pixels, 0},
          {:max_alloc_bytes, 0},
          {:max_input_bytes, @u64_max + 1},
          {:max_pixels, @u64_max + 1},
          {:max_alloc_bytes, @u64_max + 1}
        ] do
      assert Options.normalize([{key, value}]) == {:error, {:invalid_option, key}}
      assert Rxing.decode(<<>>, [{key, value}]) == {:error, {:invalid_option, key}}
    end
  end

  test "conflicting duplicate option keys retain the stable invalid_option reply" do
    # Regression: duplicate-key handling could depend on value equality or let the last value
    # override the first, changing the public validation vocabulary.
    options = [max_results: 1, max_results: 2]

    assert Options.normalize(options) == {:error, {:invalid_option, :max_results}}
    assert Rxing.decode(<<>>, options) == {:error, {:invalid_option, :max_results}}
  end

  defp arbitrary_option_term do
    scalar =
      member_of([
        nil,
        false,
        true,
        -1,
        0,
        1,
        256,
        257,
        @u32_max,
        @u32_max + 1,
        @u64_max,
        @u64_max + 1,
        :aztec,
        :unknown,
        <<0>>,
        "option"
      ])

    value = one_of([scalar, list_of(member_of([:qr_code, :aztec, 0, true]), max_length: 6)])

    keyword =
      list_of(
        tuple({member_of([:unknown | @option_keys]), value}),
        max_length: 12
      )

    duplicate_keyword =
      map(tuple({member_of(@option_keys), value}), fn {key, duplicate_value} ->
        [{key, duplicate_value}, {key, duplicate_value}]
      end)

    improper_keyword =
      map(tuple({member_of([:unknown | @option_keys]), value}), fn pair ->
        [pair | :improper_tail]
      end)

    one_of([
      keyword,
      duplicate_keyword,
      improper_keyword,
      member_of([nil, :not_options, 0, true, %{}]),
      list_of(value, max_length: 12)
    ])
  end

  defp positive_u32 do
    one_of([integer(1..1_000_000), member_of([@u32_max])])
  end

  defp positive_u64 do
    one_of([integer(1..1_000_000), member_of([@u64_max])])
  end

  defp invoke_decode(image, options) do
    {:reply, Rxing.decode(image, options)}
  catch
    kind, reason -> {:caught, kind, reason}
  end

  defp documented_decode_reply?({:ok, results}) when is_list(results),
    do: Enum.all?(results, &documented_result?/1)

  defp documented_decode_reply?({:error, :invalid_image}), do: true
  defp documented_decode_reply?({:error, :internal_error}), do: true
  defp documented_decode_reply?({:error, {:unsupported_format, _format}}), do: true

  defp documented_decode_reply?({:error, {:invalid_option, key}}) when is_atom(key), do: true

  defp documented_decode_reply?({:error, {:limit_exceeded, key}}) when key in @limit_keys,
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
end
