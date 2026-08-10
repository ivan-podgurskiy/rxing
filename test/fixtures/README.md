# QR fixtures

These fixtures are generated outside the package build with Apple's Core Image
`CIQRCodeGenerator`. The generator uses error-correction level `M`, applies an
integer 10x scale, and writes 8-bit RGBA PNG files.

Generator environment: Apple Swift 6.3.3 on macOS 26.6.

```bash
SWIFT_MODULECACHE_PATH=/tmp/rxing-swift-module-cache \
CLANG_MODULE_CACHE_PATH=/tmp/rxing-swift-module-cache \
swift test/fixtures/generate_qr.swift test/fixtures
```

| File | Payload (hex) | Dimensions | Format | SHA-256 |
| --- | --- | --- | --- | --- |
| `qr_basic.png` | `7278696e672d71722d6261736963` | 230x230 | PNG RGBA8 | `081a9feed45e5998c2bf49c4c8f08e504ce8741514ccd3ca43877bd393360a75` |
| `qr_unicode.png` | `5a61c5bcc3b3c582c4872067c499c59b6cc485206a61c5bac584` | 270x270 | PNG RGBA8 | `98be5430eda75486aa8dae99342425c422083b2750d3ad722feae64126cfe99c` |
| `qr_binary.png` | `7278696e6700fffe8042` | 230x230 | PNG RGBA8 | `7ec5117446638524c7610590559811374fecd10d2d8fa03e0547638cde18a9c6` |
