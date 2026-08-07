defmodule Rxing.ProjectTest do
  use ExUnit.Case, async: true

  test "package identity and application shape are stable" do
    project = Rxing.MixProject.project()
    application = Rxing.MixProject.application()

    assert project[:app] == :rxing
    assert project[:version] == "0.1.0"
    refute Keyword.has_key?(application, :mod)
  end
end
