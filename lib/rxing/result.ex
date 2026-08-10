defmodule Rxing.Result do
  @moduledoc """
  A barcode recognized in an image.
  """

  @typedoc "A result point in image pixel coordinates."
  @type point :: %{x: float(), y: float()}

  @type t :: %__MODULE__{
          format: Rxing.format(),
          text: String.t() | nil,
          raw_bytes: binary() | nil,
          points: [point()],
          metadata: map()
        }

  defstruct [:format, :text, :raw_bytes, points: [], metadata: %{}]

  @doc false
  @spec from_native(term()) :: {:ok, t()} | :error
  def from_native(
        %{
          format: format,
          text: text,
          raw_bytes: raw_bytes,
          points: points,
          metadata: metadata
        } = result
      )
      when format in [:qr_code, :data_matrix, :code_128, :ean_13] and
             (is_nil(text) or is_binary(text)) and
             (is_nil(raw_bytes) or is_binary(raw_bytes)) and
             is_list(points) and is_map(metadata) do
    with true <- map_size(result) == 5,
         :ok <- validate_text(text),
         :ok <- validate_raw_bytes(raw_bytes),
         :ok <- validate_points(points),
         :ok <- validate_metadata(metadata) do
      {:ok,
       %__MODULE__{
         format: format,
         text: text,
         raw_bytes: raw_bytes,
         points: points,
         metadata: metadata
       }}
    else
      _invalid -> :error
    end
  end

  def from_native(_result), do: :error

  defp validate_text(nil), do: :ok

  defp validate_text(text) when is_binary(text) and byte_size(text) > 0 do
    if String.valid?(text), do: :ok, else: :error
  end

  defp validate_text(_text), do: :error

  defp validate_raw_bytes(nil), do: :ok

  defp validate_raw_bytes(raw_bytes) when is_binary(raw_bytes) and byte_size(raw_bytes) > 0,
    do: :ok

  defp validate_raw_bytes(_raw_bytes), do: :error

  defp validate_points(points) do
    if Enum.all?(points, &valid_point?/1), do: :ok, else: :error
  end

  defp valid_point?(%{x: x, y: y} = point) when is_float(x) and is_float(y),
    do: map_size(point) == 2

  defp valid_point?(_point), do: false

  defp validate_metadata(metadata) do
    if Enum.all?(metadata, fn {key, value} -> valid_metadata?(key, value) end),
      do: :ok,
      else: :error
  end

  defp valid_metadata?(:orientation, value), do: is_integer(value)

  defp valid_metadata?(:byte_segments, value) when is_list(value),
    do: Enum.all?(value, &is_binary/1)

  defp valid_metadata?(:error_correction_level, value) when is_binary(value),
    do: String.valid?(value)

  defp valid_metadata?(:structured_append_sequence, value), do: is_integer(value)
  defp valid_metadata?(:structured_append_parity, value), do: is_integer(value)

  defp valid_metadata?(:symbology_identifier, value) when is_binary(value),
    do: String.valid?(value)

  defp valid_metadata?(:is_inverted, value), do: is_boolean(value)
  defp valid_metadata?(:is_mirrored, value), do: is_boolean(value)
  defp valid_metadata?(_key, _value), do: false
end
