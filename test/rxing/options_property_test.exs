defmodule Rxing.OptionsPropertyTest do
  use ExUnit.Case, async: true
  use ExUnitProperties

  alias Rxing.Options

  @keys [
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

  property "normalization is deterministic for arbitrary bounded keyword values" do
    option =
      tuple({
        member_of(@keys),
        member_of([nil, false, true, -1, 0, 1, 256, 257, :qr_code, [:qr_code]])
      })

    check all(options <- list_of(option, max_length: 12), max_runs: 100) do
      assert Options.normalize(options) == Options.normalize(options)
    end
  end

  property "accepted resource values survive normalization" do
    check all(
            max_input_bytes <- integer(1..1_000_000),
            max_width <- integer(1..100_000),
            max_height <- integer(1..100_000),
            max_pixels <- integer(1..100_000_000),
            max_alloc_bytes <- integer(1..1_000_000_000),
            max_runs: 100
          ) do
      assert {:ok, options} =
               Options.normalize(
                 max_input_bytes: max_input_bytes,
                 max_width: max_width,
                 max_height: max_height,
                 max_pixels: max_pixels,
                 max_alloc_bytes: max_alloc_bytes
               )

      assert Map.take(options, [
               :max_input_bytes,
               :max_width,
               :max_height,
               :max_pixels,
               :max_alloc_bytes
             ]) == %{
               max_input_bytes: max_input_bytes,
               max_width: max_width,
               max_height: max_height,
               max_pixels: max_pixels,
               max_alloc_bytes: max_alloc_bytes
             }

      assert Map.keys(options) |> Enum.sort() == Enum.sort(@keys)
    end
  end

  property "duplicate known keys are rejected before their values are validated" do
    check all(
            key <- member_of(@keys),
            value <- member_of([nil, false, true, -1, 0, 1, 256, 257]),
            max_runs: 100
          ) do
      assert Options.normalize([{key, value}, {key, value}]) ==
               {:error, {:invalid_option, key}}
    end
  end
end
