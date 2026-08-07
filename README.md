# Rxing

[![CI](https://github.com/ivan-podgurskiy/rxing/actions/workflows/ci.yml/badge.svg)](https://github.com/ivan-podgurskiy/rxing/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Source-built Elixir library for decoding barcodes from PNG and JPEG binaries
through a Rustler NIF powered by `rxing`.

Version 0.1.0 is under active development. The first release will support QR Code,
Data Matrix, Code 128, and EAN-13 decoding on Linux and macOS.

## Installation

Until the first Hex release, depend on the Git repository:

```elixir
def deps do
  [
    {:rxing, github: "ivan-podgurskiy/rxing"}
  ]
end
```

The package will compile its native crate from source and require Rust 1.91 or
newer. Public API documentation will be added together with the implementation.

## License

MIT. See [LICENSE](LICENSE).
