defmodule RxingTest do
  use ExUnit.Case, async: true

  test "formats/0 returns only guaranteed formats in stable order" do
    assert Rxing.formats() == [:qr_code, :data_matrix, :code_128, :ean_13]
  end
end
