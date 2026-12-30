# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2026-12-31

### Fixed

- Update the Rust rxing decoder from 0.9.2 to 0.9.3 for Data Matrix GS1
  decoding fixes and a fix for a panic in the Telepen reader.

## [0.1.0] - 2026-08-11

### Added

- Source-built Rustler NIF decoding boundary with stable public APIs:
  `Rxing.decode/2`, `Rxing.decode_one/2`, and `Rxing.decode_file/2`.
- Guaranteed barcode support for QR Code, Data Matrix, Code 128, and EAN-13.
- Stable public result model with raw bytes, point coordinates, and metadata.
- Security-focused decode options for format filtering, decode strategy, and
  byte/dimension/pixel/allocation limits.
- Cross-format fixture matrix and public integration/property/concurrency tests.
- Release docs, benchmark script, and Linux/macOS CI coverage including Cargo checks.

[Unreleased]: https://github.com/ivan-podgurskiy/rxing/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/ivan-podgurskiy/rxing/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/ivan-podgurskiy/rxing/releases/tag/v0.1.0
