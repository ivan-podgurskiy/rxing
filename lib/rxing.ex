defmodule Rxing do
  @moduledoc """
  Decodes supported barcodes from image binaries and files.

  Use `decode/2` for every result, `decode_one/2` for the first result, and
  `decode_file/2` to read and decode a file. Use `formats/0` to inspect the
  barcode formats guaranteed by this package.
  """

  @typedoc "A barcode format guaranteed by `rxing`."
  @type format :: :qr_code | :data_matrix | :code_128 | :ean_13

  @typedoc "A stable error returned by a decoding operation."
  @type reason ::
          :invalid_image
          | {:unsupported_format, term()}
          | {:invalid_option, atom()}
          | {:limit_exceeded,
             :max_input_bytes | :max_width | :max_height | :max_pixels | :max_alloc_bytes}
          | {:file, File.posix()}
          | :internal_error

  @compile {:no_inline, native_decode: 2}

  @doc """
  Returns the barcode formats guaranteed by this package.
  """
  @spec formats() :: [format()]
  def formats, do: [:qr_code, :data_matrix, :code_128, :ean_13]

  @doc """
  Decodes every supported barcode in an image binary.
  """
  @spec decode(binary(), keyword()) :: {:ok, [Rxing.Result.t()]} | {:error, reason()}
  def decode(binary, options \\ []) do
    with :ok <- validate_binary(binary),
         {:ok, normalized_options} <- Rxing.Options.normalize(options) do
      decode_normalized(binary, normalized_options)
    end
  end

  @doc """
  Decodes the first supported barcode in an image binary.
  """
  @spec decode_one(binary(), keyword()) ::
          {:ok, Rxing.Result.t()} | {:error, :not_found | reason()}
  def decode_one(binary, options \\ []) do
    with {:ok, normalized_options} <- Rxing.Options.normalize(options),
         {:ok, results} <- decode_normalized(binary, %{normalized_options | max_results: 1}) do
      case results do
        [result | _results] -> {:ok, result}
        [] -> {:error, :not_found}
      end
    end
  end

  @doc """
  Decodes every supported barcode in an image file.
  """
  @spec decode_file(Path.t(), keyword()) :: {:ok, [Rxing.Result.t()]} | {:error, reason()}
  def decode_file(path, options \\ []) do
    with {:ok, normalized_options} <- Rxing.Options.normalize(options),
         {:ok, stat} <- stat_file(path),
         :ok <- reject_oversized_regular_file(stat, normalized_options.max_input_bytes),
         {:ok, binary} <- read_file(path) do
      decode_normalized(binary, normalized_options)
    end
  end

  defp validate_binary(binary) when is_binary(binary), do: :ok
  defp validate_binary(_binary), do: {:error, {:invalid_option, :image}}

  defp decode_normalized(binary, options) do
    with :ok <- validate_binary(binary),
         :ok <- check_input_bytes(binary, options.max_input_bytes) do
      case native_decode(binary, options) do
        {:ok, native_results} when is_list(native_results) ->
          convert_results(native_results)

        {:error, reason} when reason in [:invalid_image, :internal_error] ->
          {:error, reason}

        {:error, {:invalid_option, key}}
        when key in [
               :options,
               :formats,
               :max_results,
               :max_input_bytes,
               :max_width,
               :max_height,
               :max_pixels,
               :max_alloc_bytes
             ] ->
          {:error, {:invalid_option, key}}

        {:error, {:limit_exceeded, limit}}
        when limit in [:max_input_bytes, :max_width, :max_height, :max_pixels, :max_alloc_bytes] ->
          {:error, {:limit_exceeded, limit}}

        _reply ->
          {:error, :internal_error}
      end
    end
  end

  defp check_input_bytes(binary, max_input_bytes) do
    if byte_size(binary) > max_input_bytes do
      {:error, {:limit_exceeded, :max_input_bytes}}
    else
      :ok
    end
  end

  defp native_decode(binary, options), do: Rxing.Native.decode(binary, options)

  defp convert_results(native_results) do
    native_results
    |> Enum.reduce_while({:ok, []}, fn native_result, {:ok, results} ->
      case Rxing.Result.from_native(native_result) do
        {:ok, result} -> {:cont, {:ok, [result | results]}}
        :error -> {:halt, {:error, :internal_error}}
      end
    end)
    |> case do
      {:ok, results} -> {:ok, Enum.reverse(results)}
      error -> error
    end
  end

  defp stat_file(path) do
    case File.stat(path) do
      {:ok, stat} -> {:ok, stat}
      {:error, reason} -> {:error, {:file, reason}}
    end
  end

  defp reject_oversized_regular_file(%File.Stat{type: :regular, size: size}, max_input_bytes)
       when size > max_input_bytes,
       do: {:error, {:limit_exceeded, :max_input_bytes}}

  defp reject_oversized_regular_file(_stat, _max_input_bytes), do: :ok

  defp read_file(path) do
    case File.read(path) do
      {:ok, binary} -> {:ok, binary}
      {:error, reason} -> {:error, {:file, reason}}
    end
  end
end
