defmodule Rxing.Options do
  @moduledoc false

  @formats [:qr_code, :data_matrix, :code_128, :ean_13]
  @u32_max 4_294_967_295
  @u64_max 18_446_744_073_709_551_615

  @defaults %{
    formats: @formats,
    try_harder: false,
    try_inverted: false,
    max_results: 32,
    max_input_bytes: 20 * 1024 * 1024,
    max_width: 10_000,
    max_height: 10_000,
    max_pixels: 40_000_000,
    max_alloc_bytes: 256 * 1024 * 1024
  }

  @keys Map.keys(@defaults)

  @type native_options :: %{
          formats: [Rxing.format()],
          try_harder: boolean(),
          try_inverted: boolean(),
          max_results: pos_integer(),
          max_input_bytes: pos_integer(),
          max_width: pos_integer(),
          max_height: pos_integer(),
          max_pixels: pos_integer(),
          max_alloc_bytes: pos_integer()
        }

  @spec normalize(term()) :: {:ok, native_options()} | {:error, Rxing.reason()}
  def normalize(options) when is_list(options) do
    if Keyword.keyword?(options) do
      normalize_keyword(options)
    else
      invalid(:options)
    end
  end

  def normalize(_options), do: invalid(:options)

  defp normalize_keyword(options) do
    with :ok <- validate_keys(options),
         merged = Map.merge(@defaults, Map.new(options)),
         {:ok, formats} <- normalize_formats(merged.formats),
         :ok <- validate_boolean(merged.try_harder, :try_harder),
         :ok <- validate_boolean(merged.try_inverted, :try_inverted),
         :ok <- validate_integer(merged.max_results, :max_results, 256),
         :ok <- validate_integer(merged.max_input_bytes, :max_input_bytes, @u64_max),
         :ok <- validate_integer(merged.max_width, :max_width, @u32_max),
         :ok <- validate_integer(merged.max_height, :max_height, @u32_max),
         :ok <- validate_integer(merged.max_pixels, :max_pixels, @u64_max),
         :ok <- validate_integer(merged.max_alloc_bytes, :max_alloc_bytes, @u64_max) do
      {:ok, %{merged | formats: formats}}
    end
  end

  defp validate_keys(options) do
    Enum.reduce_while(options, MapSet.new(), fn {key, _value}, seen ->
      cond do
        key not in @keys ->
          {:halt, invalid(key)}

        MapSet.member?(seen, key) ->
          {:halt, invalid(key)}

        true ->
          {:cont, MapSet.put(seen, key)}
      end
    end)
    |> case do
      %MapSet{} -> :ok
      error -> error
    end
  end

  defp normalize_formats([format | rest]) do
    normalize_formats(rest, format, MapSet.new(), [])
  end

  defp normalize_formats(_formats), do: invalid(:formats)

  defp normalize_formats(rest, format, seen, formats) when format in @formats do
    if MapSet.member?(seen, format) do
      normalize_formats(rest, seen, formats)
    else
      normalize_formats(rest, MapSet.put(seen, format), [format | formats])
    end
  end

  defp normalize_formats(_rest, format, _seen, _formats) when is_atom(format) do
    {:error, {:unsupported_format, format}}
  end

  defp normalize_formats(_rest, _format, _seen, _formats), do: invalid(:formats)

  defp normalize_formats([format | rest], seen, formats) do
    normalize_formats(rest, format, seen, formats)
  end

  defp normalize_formats([], _seen, formats), do: {:ok, Enum.reverse(formats)}
  defp normalize_formats(_improper, _seen, _formats), do: invalid(:formats)

  defp validate_boolean(value, _key) when is_boolean(value), do: :ok
  defp validate_boolean(_value, key), do: invalid(key)

  defp validate_integer(value, _key, max) when is_integer(value) and value > 0 and value <= max,
    do: :ok

  defp validate_integer(_value, key, _max), do: invalid(key)

  defp invalid(key), do: {:error, {:invalid_option, key}}
end
