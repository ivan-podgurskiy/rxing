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
end
