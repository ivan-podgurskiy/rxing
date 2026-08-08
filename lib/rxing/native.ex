defmodule Rxing.Native do
  @moduledoc false

  use Rustler,
    otp_app: :rxing,
    crate: :rxing_nif,
    mode: if(Mix.env() == :prod, do: :release, else: :debug)

  def decode(_binary, _options), do: :erlang.nif_error(:nif_not_loaded)
  def noop, do: :erlang.nif_error(:nif_not_loaded)
end
