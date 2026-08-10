defmodule Rxing.ResultTest do
  use ExUnit.Case, async: true

  test "result defaults are stable" do
    assert %Rxing.Result{} == %Rxing.Result{
             format: nil,
             text: nil,
             raw_bytes: nil,
             points: [],
             metadata: %{}
           }
  end

  test "from_native/1 rejects empty or invalid UTF-8 string fields" do
    invalid_utf8 = <<0xFF>>

    for result <- [
          native_result(%{text: ""}),
          native_result(%{text: invalid_utf8}),
          native_result(%{raw_bytes: ""}),
          native_result(%{metadata: %{error_correction_level: invalid_utf8}}),
          native_result(%{metadata: %{symbology_identifier: invalid_utf8}})
        ] do
      assert :error = Rxing.Result.from_native(result)
    end
  end

  test "from_native/1 preserves non-UTF-8 raw bytes" do
    raw_bytes = <<0x00, 0xFF, 0xFE, 0x80, 0x42>>

    assert {:ok, %Rxing.Result{raw_bytes: ^raw_bytes}} =
             Rxing.Result.from_native(native_result(%{raw_bytes: raw_bytes}))
  end

  defp native_result(overrides) do
    Map.merge(
      %{
        format: :qr_code,
        text: "rxing",
        raw_bytes: "rxing",
        points: [],
        metadata: %{}
      },
      overrides
    )
  end
end
