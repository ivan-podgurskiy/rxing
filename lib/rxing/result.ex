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
end
