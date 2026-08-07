defmodule Rxing do
  @moduledoc """
  Decodes supported barcodes from PNG and JPEG image binaries.

  The decoding API is added incrementally as the native boundary is built. Use
  `formats/0` to inspect the barcode formats guaranteed by this package.
  """

  @typedoc "A barcode format guaranteed by `rxing`."
  @type format :: :qr_code | :data_matrix | :code_128 | :ean_13

  @typedoc "A stable error returned by a decoding operation."
  @type reason ::
          :invalid_image
          | :unsupported_image_format
          | {:unsupported_format, term()}
          | {:invalid_option, atom()}
          | {:limit_exceeded,
             :max_input_bytes | :max_width | :max_height | :max_pixels | :max_alloc_bytes}
          | {:file, File.posix()}
          | :internal_error

  @doc """
  Returns the barcode formats guaranteed by this package.
  """
  @spec formats() :: [format()]
  def formats, do: [:qr_code, :data_matrix, :code_128, :ean_13]
end
