# `rxing` 0.1.0 MVP Design

**Status:** Approved

**Date:** 2026-08-07

## 1. Purpose

`rxing` is an Elixir library for decoding barcodes from image binaries supported by the Rust `image` crate through Rustler NIFs and the Rust `rxing` engine. It provides a small, binary-first Elixir API while keeping image parsing, pixel conversion, multi-barcode detection, and barcode decoding in Rust.

The MVP prioritizes predictable behavior on untrusted uploads, a stable public API, and BEAM-safe scheduling. It does not attempt to reimplement image or barcode algorithms in Elixir.

## 2. Scope

Version `0.1.0` includes:

- source-built Rustler integration;
- one dirty CPU decoding NIF;
- image binaries supported by the enabled `image` crate formats;
- QR Code, Data Matrix, Code 128, and EAN-13 decoding;
- multiple results per image;
- format filtering;
- inverted and higher-effort decoding options;
- `%Rxing.Result{}` with raw bytes, points, and normalized metadata;
- binary, single-result, and file convenience APIs;
- layered resource limits;
- Linux and macOS source compilation;
- fixtures, integration tests, concurrency checks, benchmarks, and HexDocs.

The following are explicitly outside `0.1.0`:

- barcode encoding;
- formats other than the four guaranteed formats;
- precompiled NIF artifacts;
- Windows support;
- telemetry;
- OCR, general image manipulation, video, webcam, GPU, or distributed processing;
- property-based encode/decode round trips.

## 3. Compatibility and dependencies

- Project scaffold: [`ivan-podgurskiy/hex-skeleton`](https://github.com/ivan-podgurskiy/hex-skeleton), inspected at commit `2ee3fd6`.
- Package conventions: [`ivan-podgurskiy/shell_words`](https://github.com/ivan-podgurskiy/shell_words), inspected at commit `71fea52`.
- Hex package and OTP application: `rxing`.
- Public namespace: `Rxing` and `Rxing.Result`.
- License: MIT, copyright `2026 Ivan Podgurskiy`.
- Minimum Elixir: `1.15`; the minimum CI lane is Elixir `1.15.8` on OTP `26`.
- Current CI lane: Elixir `1.20` on OTP `29`.
- Rust toolchain floor: Rust `1.91`, matching the selected Rustler MSRV.
- Rustler: `0.38` line, locked in both `mix.lock` and `Cargo.lock`.
- `rxing`: `0.9.2`, locked in `Cargo.lock`.
- `image`: `0.25` line, locked in `Cargo.lock` to the version resolved with `rxing`.
- Native targets: Linux x86_64/ARM64 and macOS x86_64/ARM64 when a compatible local Rust toolchain is present.

The `rxing` crate is built with default features disabled. The native crate enables `image_formats` together with only the features required for multiple readers, character decoding, QR Code, Data Matrix, and one-dimensional formats. The direct `image` dependency uses its standard format set. Encoders, the `rxing` client parsing layer, unrelated symbologies, SVG, and experimental features are excluded.

Both lock files are committed. Dependency upgrades are explicit changes that rerun the complete fixture, malformed-input, concurrency, and benchmark suites.

The initial repository layout is derived from `hex-skeleton` rather than generated with a bare `mix new`. Its `mix.exs`, `.formatter.exs`, `.gitignore`, README, changelog, license, test layout, ExDoc metadata, Credo configuration, Dialyzer paths, and CI shape are renamed and adapted for `rxing`. The implementation follows the documentation and release style demonstrated by `shell_words`; placeholder names, URLs, descriptions, tarball patterns, and release links are replaced before the first commit.

The skeleton's development dependencies remain unless this design explicitly supersedes them: StreamData, ExDoc, Credo, and Dialyxir. Rustler is added as the package's native build dependency, and Benchee is added for local benchmark scripts. There is no application supervision tree.

## 4. Architecture

The package is a library without an application supervision tree.

### 4.1 Elixir modules

- `Rxing` owns the public functions, public return contracts, file access, and conversion of native transport values into `%Rxing.Result{}`.
- `Rxing.Options` validates keyword options, rejects unknown or duplicate keys, applies defaults, and produces the private native options map.
- `Rxing.Result` defines the public result struct and types.
- `Rxing.Native` loads the NIF and declares the private NIF stubs.

### 4.2 Rust modules

- `lib.rs` registers `decode/2` and the private benchmark-only `noop/0` NIF.
- `decode.rs` owns image recognition, dimension inspection, image decoding, luminance-source construction, hints, and the top-level detection pipeline.
- `multi.rs` owns bounded multi-barcode region scanning and stops scheduling new regions as soon as `max_results` is reached.
- `options.rs` decodes the private options map and independently validates all security-sensitive values.
- `formats.rs` maps the four Elixir format atoms to and from `rxing::BarcodeFormat`.
- `result.rs` converts `rxing::RXingResult` values to private Rustler transport maps.
- `error.rs` classifies image, limit, recognition, and internal errors into the stable native error vocabulary.

Each file has one responsibility. Public Elixir types never expose `rxing`, `image`, or Rustler implementation types.

## 5. Native boundary and performance contract

The private boundary is conceptually:

```elixir
Rxing.Native.decode(binary, native_options)
# => {:ok, [native_result]} | {:error, native_reason}
```

The Rust implementation is registered with:

```rust
#[rustler::nif(schedule = "DirtyCpu")]
```

The complete expensive path occurs during that one dirty CPU call:

```text
borrow BEAM binary
  -> inspect the image header
  -> apply dimensions and allocation limits
  -> decode compressed pixels
  -> construct luminance source
  -> run bounded multi-format recognition
  -> encode small result terms for BEAM
```

Rustler receives the input as a borrowed `Binary`/`&[u8]`; the compressed input is not copied merely to cross the NIF boundary. Pixel decoding necessarily allocates native buffers. The Elixir layer performs only constant-size option work and converts the small result list into public structs.

`Rxing.Native.noop/0` is private and exists only to measure the NIF boundary baseline. No application code relies on it.

## 6. Public API

### 6.1 Decode all results

```elixir
@spec decode(binary(), keyword()) ::
        {:ok, [Rxing.Result.t()]} | {:error, reason()}
def decode(binary, opts \\ [])
```

Successful recognition returns every result up to `max_results`. No recognized barcode returns `{:ok, []}`. Result order follows upstream detection order and is not a spatial or format ordering guarantee.

### 6.2 Decode one result

```elixir
@spec decode_one(binary(), keyword()) ::
        {:ok, Rxing.Result.t()} | {:error, :not_found | reason()}
def decode_one(binary, opts \\ [])
```

`decode_one/2` uses the same validation and native pipeline while forcing `max_results: 1`. It returns `{:error, :not_found}` for an empty successful result list. Callers cannot override the forced value through a duplicate `max_results` option.

### 6.3 Decode a file

```elixir
@spec decode_file(Path.t(), keyword()) ::
        {:ok, [Rxing.Result.t()]} | {:error, reason()}
def decode_file(path, opts \\ [])
```

`decode_file/2` performs `File.stat/1`, rejects an oversized regular file before reading when its size exceeds `max_input_bytes`, reads it through `File.read/1`, and delegates to `decode/2`. The binary size is checked again after the read to avoid relying on a time-of-check/time-of-use assumption. The NIF never opens paths.

### 6.4 Supported formats

```elixir
@type format :: :qr_code | :data_matrix | :code_128 | :ean_13

@spec formats() :: [format()]
def formats(), do: [:qr_code, :data_matrix, :code_128, :ean_13]
```

A format is added to this list only together with a committed fixture, a positive integration test, a filtering test, and documentation. The presence of a variant in `rxing::BarcodeFormat` is not by itself a public support promise.

## 7. Decode options

`Rxing.Options` accepts a keyword list with these keys and defaults:

```elixir
[
  formats: [:qr_code, :data_matrix, :code_128, :ean_13],
  try_harder: false,
  try_inverted: false,
  max_results: 32,
  max_input_bytes: 20 * 1024 * 1024,
  max_width: 10_000,
  max_height: 10_000,
  max_pixels: 40_000_000,
  max_alloc_bytes: 256 * 1024 * 1024
]
```

Validation rules:

- `formats` is a non-empty list containing only the four atoms returned by `formats/0`; repeated formats are removed while preserving first occurrence order.
- `try_harder` and `try_inverted` are booleans.
- `max_results` is an integer in `1..256`.
- `max_input_bytes`, `max_pixels`, and `max_alloc_bytes` are positive integers representable as unsigned 64-bit values.
- `max_width` and `max_height` are positive integers representable as unsigned 32-bit values.
- unknown keys, duplicate keyword keys, improper keyword lists, and values of the wrong type are invalid options.

The resource defaults are safe operating defaults, not claims about the maximum values Rust can represent. Raising them is an explicit opt-in to greater memory or CPU exposure and is documented as such.

## 8. Image and decoding data flow

1. Elixir validates the image is a binary, validates options, and checks `byte_size/1` against `max_input_bytes`.
2. Rustler borrows the binary without making an input copy.
3. Rust repeats the byte-length check.
4. Rust recognizes image signatures from content, not filename. Any format enabled by the `image` crate continues to decoding; unknown, disabled, malformed, or otherwise undecodable image content returns `:invalid_image`.
5. `image::ImageReader` reads dimensions before the full pixel decode.
6. Strict width and height limits are installed through `image::Limits`.
7. Rust computes `width * height` with checked unsigned arithmetic and compares it with `max_pixels`.
8. `max_alloc_bytes` is passed as the `image` allocation limit. It is treated as a best-effort defense because not every decoder allocation is guaranteed to honor it.
9. The image is decoded and passed through `rxing`'s well-tested image-backed luminance source.
10. `DecodeHints` receives `PossibleFormats`, `TryHarder`, and `AlsoInverted` from the normalized options.
11. The bounded multi-reader recursively scans remaining regions, deduplicates equivalent detections, and checks `max_results` before every new region scan.
12. Native results are encoded as private transport maps; Elixir builds `%Rxing.Result{}` values.

No stage shells out, writes a temporary image, or opens a path from Rust.

## 9. Result model

```elixir
defmodule Rxing.Result do
  @type point :: %{x: float(), y: float()}

  @type t :: %__MODULE__{
          format: :qr_code | :data_matrix | :code_128 | :ean_13,
          text: String.t() | nil,
          raw_bytes: binary() | nil,
          points: [point()],
          metadata: map()
        }

  defstruct [:format, :text, :raw_bytes, points: [], metadata: %{}]
end
```

Empty upstream text or raw-byte values are represented as `nil`. Points are maps with floating-point `x` and `y` values and preserve upstream order.

The MVP normalizes only these stable metadata fields when present:

- `:orientation` as an integer in degrees;
- `:byte_segments` as a list of binaries;
- `:error_correction_level` as a string;
- `:structured_append_sequence` as an integer;
- `:structured_append_parity` as an integer;
- `:symbology_identifier` as a string;
- `:is_inverted` as a boolean;
- `:is_mirrored` as a boolean.

Other `rxing` metadata variants are omitted in `0.1.0` rather than exposed as unstable debug strings or implementation-specific Rust values.

## 10. Error model

The public reasons are:

```elixir
@type reason ::
        :invalid_image
        | {:unsupported_format, term()}
        | {:invalid_option, atom()}
        | {:limit_exceeded,
           :max_input_bytes
           | :max_width
           | :max_height
           | :max_pixels
           | :max_alloc_bytes}
        | {:file, File.posix()}
        | :internal_error
```

Behavior is classified as follows:

- malformed, truncated, unknown, disabled, or otherwise undecodable image data returns `:invalid_image`;
- an atom not in the guaranteed barcode format list returns `{:unsupported_format, format}`;
- invalid option shape or value returns `{:invalid_option, key}`; a non-keyword options term uses key `:options`, and a non-binary image uses key `:image`;
- an exceeded resource limit identifies the specific limit;
- filesystem errors preserve the POSIX reason inside `{:file, reason}`;
- `rxing` recognition misses, checksum failures, and barcode-format failures return an empty successful list;
- unexpected native invariant failures return `:internal_error` without exposing dependency error strings.

If some regions succeed during a multi-result scan, their valid results are returned even when another region produces a recognition miss. Native load failure remains the standard deployment/programming error `:nif_not_loaded`; it is not reported as an image error.

## 11. Native safety

- All expensive image and barcode work is registered as dirty CPU work.
- User-controlled input is not processed with `unwrap`, `expect`, `panic!`, unchecked indexing, or unchecked arithmetic.
- Atom creation is limited to atoms declared at compile time; input never creates arbitrary atoms.
- Rust-level validation does not trust that callers entered through `Rxing.decode/2`.
- Rustler panic containment is defense in depth, not the primary error path.
- Resource limits reduce decompression-bomb and excessive-work exposure but cannot make arbitrary native decoding risk-free.
- Dirty scheduling protects normal schedulers; it is not a timeout, cancellation mechanism, concurrency limit, or memory quota.
- `0.1.0` does not attempt to kill a running NIF. Applications that accept untrusted work remain responsible for admission control and overall decode concurrency.

## 12. Testing

### 12.1 Elixir unit tests

Unit tests cover all option defaults and validation branches, format listing, public result conversion, file errors and size checks, `decode_one/2` empty/success behavior, and public error normalization.

StreamData property tests generate bounded arbitrary binaries and option values. They verify that arbitrary non-image input returns a documented tuple without raising or crashing the VM, option normalization is deterministic, duplicate/unknown keys are rejected consistently, and accepted resource values survive the Elixir-to-Rust normalization boundary. Encode/decode round-trip properties remain deferred until encoding exists.

### 12.2 Rust unit tests

Unit tests cover both-direction format mapping, native option validation, checked dimension arithmetic, every limit category, image-format classification, `rxing` error classification, metadata normalization, result deduplication, and bounded multi-scan termination.

### 12.3 Integration fixtures

Committed fixtures make tests deterministic and offline. They include:

- image fixtures for QR Code, Data Matrix, Code 128, and EAN-13 across representative enabled formats;
- multiple QR codes and a mixed-format image;
- rotated and inverted QR codes;
- Unicode QR text and a QR binary payload;
- empty, random, truncated PNG, and truncated JPEG binaries;
- oversized-header fixtures that exercise dimension and pixel limits without allocating the claimed pixel buffer.

Integration tests assert successful text/raw-byte extraction, point shape, metadata shape, format filtering, all no-result cases, every limit error, and absence of native crashes on malformed inputs.

Encode/decode property-based round trips begin with the future encoding milestone, not in `0.1.0`.

## 13. Benchmarks and concurrency verification

The benchmark suite reports measurements rather than enforcing hardware-dependent pass/fail latency thresholds.

It measures:

- private `noop/0` NIF boundary overhead;
- private transport-result to `%Rxing.Result{}` conversion;
- median, p95, and p99 decode latency;
- operations per second;
- BEAM memory and native/dirty CPU scheduler observations where available;
- representative `256x256`, `512x512`, `1920x1080`, and `3840x2160` inputs;
- clean, rotated, inverted, damaged, multiple-code, no-code, QR, Data Matrix, Code 128, and EAN-13 cases;
- concurrency levels `1`, `2`, `4`, `8`, `16`, and `32`;
- progress of an unrelated lightweight BEAM heartbeat while decodes occupy dirty CPU schedulers.

CI verifies the NIF annotation in code and runs a bounded concurrency smoke test. Longer benchmark runs produce a release baseline but do not gate ordinary unit-test jobs.

## 14. CI, packaging, and documentation

CI runs:

- `mix deps.get`;
- `mix compile --warnings-as-errors`;
- `mix format --check-formatted`;
- `mix test`;
- `mix credo --strict`;
- `mix dialyzer --format github`;
- HexDocs generation with warnings treated as failures;
- `cargo fmt --check`;
- `cargo test`;
- `cargo clippy -- -D warnings`.

The primary matrix follows the `hex-skeleton`/`shell_words` shape: every lane compiles with warnings as errors and runs tests, while formatting, Credo, Dialyzer, docs, Rustfmt, and Clippy run once on the designated current lint lane. It contains Elixir `1.15.8`/OTP `26` and Elixir `1.20`/OTP `29` on Linux, plus current-toolchain macOS compilation and integration tests. Architecture-specific source builds cover the declared Linux and macOS targets where CI runners are available. Rust and Cargo caches are keyed by OS, Rust toolchain, `Cargo.lock`, Elixir, OTP, and `mix.lock`.

Dependabot extends the `shell_words` configuration with three weekly ecosystems: GitHub Actions, Mix, and Cargo. Minor and patch updates are grouped per ecosystem and labeled `dependencies`, `security`, and `automated-pr`.

The Hex package metadata follows `shell_words`: `@version`, `@source_url`, one-line description, MIT license, GitHub link, versioned `source_ref`, and README/CHANGELOG/LICENSE ExDoc extras. The package file whitelist contains Elixir sources, the native Rust crate, `Cargo.lock`, `.formatter.exs`, `mix.exs`, README, LICENSE, and CHANGELOG. It excludes planning documents, tests, benchmarks, CI files, local build output, and precompiled native artifacts. Installation documentation states the Rust `1.91` toolchain requirement.

README structure follows the reference package: CI/Hex/HexDocs/license badges, one-sentence value proposition, immediate decode example, installation, binary/file/multi-result usage, options and formats, errors, security and concurrency notes, deployment/toolchain requirements, non-goals, and license. CHANGELOG follows Keep a Changelog and Semantic Versioning, beginning with the `0.1.0` feature set and GitHub release link.

HexDocs covers installation, decoding binaries and files, decoding one or many results, the four guaranteed formats, filtering, options and limits, errors, raw bytes and metadata, dirty CPU behavior, concurrency responsibility, platform/toolchain requirements, and benchmark interpretation.

## 15. Acceptance criteria

`0.1.0` is ready when:

- the four guaranteed formats decode from committed fixtures and obey filtering;
- enabled image formats work without temporary files or input copies at the NIF boundary;
- multi-result decoding stops at `max_results` and `decode_one/2` avoids scanning additional regions after its first result;
- malformed and adversarial fixtures return documented values without crashing the VM;
- every resource limit is enforced before the associated expensive allocation or scan when technically possible;
- the decode NIF is demonstrably registered on dirty CPU schedulers;
- the minimum and current Elixir/OTP lanes pass on Linux and the current lane passes on macOS;
- Rust formatting, unit tests, and Clippy pass without warnings;
- benchmark output establishes boundary, latency, throughput, and concurrency baselines without unsupported speed claims;
- the source-built package and HexDocs can be produced from a clean checkout.
