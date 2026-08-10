# Barcode fixtures

This is an offline, package-independent fixture matrix for the public `Rxing`
API. `generator/` is a standalone Rust crate: it uses the cached crates.io
sources for `rxing` 0.9.2 (with encoder support only in the generator) and
`image` 0.25.8. It does not modify or participate in the shipped
`native/rxing_nif` crate.

Generator environment: Rust 1.96.1 (`rustc 1.96.1`, `cargo 1.96.1`) on macOS.
The checked-in `generator/Cargo.lock` pins its complete offline dependency
graph. Regenerate every binary fixture, without network access, with:

```bash
ASDF_RUST_VERSION=1.96.1 CARGO_TARGET_DIR=/tmp/rxing-fixture-generator-target \
cargo run --offline --manifest-path test/fixtures/generator/Cargo.toml -- test/fixtures
```

`generate_qr.swift` is retained as the original historical generator; it is
not part of the current reproducible command.

| File | Payload / purpose | Dimensions | Encoding | SHA-256 |
| --- | --- | --- | --- | --- |
| `code_128.png` | `RXING-CODE128` (`5258494e472d434f4445313238`) | 800x180 | PNG RGB8 | `044f55bba1ab837d8388ff3c58e82dfcc0fa393baf9eb5f85e720adbaf97495f` |
| `code_128_rotated.png` | 90° clockwise `RXING-CODE128`; requires `try_harder: true` | 180x800 | PNG RGB8 | `07801fe234e77092e3233aab841f2f873b5ee465284c90b169e5ac82ec0f4fd3` |
| `data_matrix.png` | `RXING-DATA-MATRIX` (`5258494e472d444154412d4d4154524958`) | 240x240 | PNG RGB8 | `fa758fcbfadd5e259f334b76dc35d3ba76a1c444624bd59fb1f74a12976020d4` |
| `ean_13.png` | `5901234123457` (`35393031323334313233343537`) | 800x180 | PNG RGB8 | `be7d96955e2af920af98639291e18badc0c7b65e84f41b7a9f61141b9786f7a1` |
| `mixed_formats.png` | QR `rxing-qr-basic`, Code 128 `RXING-CODE128` | 1080x460 | PNG RGB8 | `ba66c99f48ba2722425b317c288bc4557104c5c63bdf717fff0ce84cd2228bb1` |
| `no_code.png` | blank recognition miss | 240x180 | PNG RGB8 | `8849a264b9ed5bc261c8e55d382290edfb433e98d32912f905e0f99341dfacb3` |
| `oversized_height.png` | PNG header claims 1x10001 | 1x10001 declared | PNG RGB8 header mutation | `dc7b8be8e30e2ee4c2c7fa1fc3222c6502c20837956f8ec84281f79a64405e23` |
| `oversized_pixels.png` | PNG header claims 10000x4001 | 10000x4001 declared | PNG RGB8 header mutation | `b4c6d2edcd240b9677cfa24538c7a63f31d24fc301810af7e872628686171671` |
| `oversized_width.png` | PNG header claims 10001x1 | 10001x1 declared | PNG RGB8 header mutation | `98969abe995f7778aa73581116ecd2d94d06f3740784dd5c8db8a4d8f34e28a0` |
| `pixel_limit.jpg` | blank image above default pixel bound | 10000x4001 | JPEG RGB8 | `e2715f901dfac814ad31970c594d8f0b935906e159c14a939cf8f3d7f06ce1a7` |
| `qr_basic.png` | `rxing-qr-basic` (`7278696e672d71722d6261736963`) | 290x290 | PNG RGB8 | `d9971e5d876d0ca9e856f03820a495ba03cd31223952453adf6e4351658c4023` |
| `qr_binary.png` | `7278696e6700fffe8042` | 290x290 | PNG RGB8 | `bc292b2bb08363f648803b5d05e66cf5c9e398cb57e578c4d97ed159fa4a4a96` |
| `qr_bmp.bmp` | `rxing-qr-basic` | 290x290 | BMP RGB8 | `64ddd64c10e81182e9b2fa97d2f30f7ee309b29b6abc83ea99f4e0c33eb25b53` |
| `qr_damaged.png` | `rxing-qr-basic`, deterministic central 10x10-pixel erasure | 290x290 | PNG RGB8 | `d78444fa84430794d1183bf1392aa1fa2a329d628192fecf72cb46220d7125cb` |
| `qr_gif.gif` | `rxing-qr-basic` | 290x290 | GIF RGB8 | `f5f49db5bb70185ab88a9d3a2a7c127cbc7a1db1e3d31a638e64c6dbb020478c` |
| `qr_inverted.png` | inverted `rxing-qr-basic` | 290x290 | PNG RGB8 | `6aea3e12d572ffa04365c50f72ad008983a5828487d7e8696a938e1a6c41cf3f` |
| `qr_jpeg.jpg` | `rxing-qr-basic` | 290x290 | JPEG RGB8 | `a86764a199b23991cc205f002cb578698124057adeaa2e17ffe1a2f229924031` |
| `qr_multiple.png` | `rxing-qr-basic`, `Zażółć gęślą jaźń` | 680x380 | PNG RGB8 | `aa38f78285b44af8c0fd8cb9219a671e34739a0990f721b85c1f8997b53c8dec` |
| `qr_rotated.png` | 90° clockwise `rxing-qr-basic` | 290x290 | PNG RGB8 | `3724ab2a7c32ef031ef7b54fa0a1a2390c2846b719f8729b24fab020ff30bf87` |
| `qr_unicode.png` | `Zażółć gęślą jaźń` (`5a61c5bcc3b3c582c4872067c499c59b6cc485206a61c5bac584`) | 330x330 | PNG RGB8 | `a2f0e1711deb9e5929554006f746dac149598fcc41d55082af04b0ea13ed1447` |
| `qr_webp.webp` | `rxing-qr-basic` | 290x290 | WebP lossless RGB8 | `b7520b7f766137b45465631f3e1749809c6af2583f2a544a578665c3ae60f696` |
| `tall_no_code.png` | blank image for raised height bound | 1x10001 | PNG RGB8 | `21445f34ca9dd57563588082b1f01e5f450c18a5586edcd4cadcafa5b05e47d2` |
| `truncated_jpeg.jpg` | first 16 bytes of `qr_jpeg.jpg` | truncated | JPEG prefix | `2983b0457c99d1cba38cdd10e62c8e68b6c6b7ecb95567002e41ea32514e5ba3` |
| `truncated_png.png` | first half of `qr_basic.png` | truncated | PNG prefix | `a3b5fb4fea056ea862b513200a5aea656b83b6a151d586ba93ebbdb0cb342fd8` |
| `wide_no_code.png` | blank image for raised width bound | 10001x1 | PNG RGB8 | `f42ad3ff6b863b013ee06ad9eecf82c25287ac8663ed932ccaa40999b579f32d` |

## Virtual derived fixture

`input_bytes_over_default.virtual` is a deterministic, uncommitted fixture for
the public default `max_input_bytes` boundary. It is constructed from
`no_code.png` (PNG RGB8, 240x180, SHA-256
`8849a264b9ed5bc261c8e55d382290edfb433e98d32912f905e0f99341dfacb3`)
followed by exactly 20,971,520 zero bytes (`20 * 1024 * 1024`, each `00`).
The resulting 20,972,673-byte PNG-with-trailing-data has SHA-256
`fec77d9555996158d8ddb3601d5c63ada0454b62fb114c1fdaeb46e1e7582578`.
It is intentionally derived in the integration test rather than committed as a
20+ MiB blob; its literal recorded size and hash are asserted before decoding.
