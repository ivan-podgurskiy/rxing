# Barcode fixtures

These fixtures are generated outside the package build with Apple's Core Image
`CIQRCodeGenerator` and `CICode128BarcodeGenerator`. QR codes use
error-correction level `M` and an integer 10x scale. Code 128 uses a 16-pixel
quiet zone and integer 2x/4x scaling. The generator writes 8-bit RGBA PNG files.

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
| `qr_multiple.png` | `7278696e672d71722d6261736963`, `5a61c5bcc3b3c582c4872067c499c59b6cc485206a61c5bac584` | 600x320 | PNG RGBA8 | `8b9b0c151c20ad6a1b2fe5f6a03261226fc0ce34a316eb68f5235ca7bf1f1056` |
| `mixed_formats.png` | QR `7278696e672d71722d6261736963`, Code 128 `5258494e472d434f4445313238` | 820x400 | PNG RGBA8 | `9e0500135beaa5d570ae3dd9278cbd3425278053478c6cac535ae99cf825a35c` |
