defmodule Rxing.MixProject do
  use Mix.Project

  @version "0.1.1"
  @source_url "https://github.com/ivan-podgurskiy/rxing"

  def project do
    [
      app: :rxing,
      version: @version,
      elixir: "~> 1.15",
      start_permanent: Mix.env() == :prod,
      deps: deps(),

      # Hex package metadata
      description: description(),
      package: package(),

      # Docs
      name: "Rxing",
      source_url: @source_url,
      docs: docs(),

      # Dialyzer
      dialyzer: [
        plt_add_apps: [:ex_unit, :mix],
        plt_local_path: "priv/plts/local.plt",
        plt_core_path: "priv/plts/core.plt"
      ]
    ]
  end

  def application do
    [extra_applications: [:logger]]
  end

  defp deps do
    [
      {:benchee, "~> 1.3", only: :dev},
      {:stream_data, "~> 1.0", only: [:dev, :test]},
      {:rustler, "~> 0.38", runtime: false},
      {:ex_doc, "~> 0.34", only: :dev, runtime: false},
      {:credo, "~> 1.7", only: [:dev, :test], runtime: false},
      {:dialyxir, "~> 1.4", only: [:dev, :test], runtime: false}
    ]
  end

  defp description do
    "Decode barcodes from image binaries with Rust-backed performance."
  end

  defp package do
    [
      files:
        ~w(lib native/rxing_nif/src native/rxing_nif/Cargo.toml native/rxing_nif/Cargo.lock .formatter.exs mix.exs mix.lock README.md LICENSE CHANGELOG.md),
      licenses: ["MIT"],
      links: %{"GitHub" => @source_url}
    ]
  end

  defp docs do
    [
      main: "Rxing",
      source_ref: "v0.1.1",
      source_url: @source_url,
      extras: ["README.md", "CHANGELOG.md", "LICENSE"]
    ]
  end
end
