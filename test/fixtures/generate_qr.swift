import CoreGraphics
import CoreImage
import Foundation

let basicPayload = Data("rxing-qr-basic".utf8)
let unicodePayload = Data("Zażółć gęślą jaźń".utf8)
let binaryPayload = Data([0x72, 0x78, 0x69, 0x6e, 0x67, 0x00, 0xff, 0xfe, 0x80, 0x42])

guard CommandLine.arguments.count == 2 else {
    FileHandle.standardError.write(Data("usage: swift generate_qr.swift OUTPUT_DIR\n".utf8))
    exit(64)
}

let outputDirectory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
try FileManager.default.createDirectory(
    at: outputDirectory,
    withIntermediateDirectories: true
)

let context = CIContext()
guard let colorSpace = CGColorSpace(name: CGColorSpace.sRGB) else {
    throw CocoaError(.featureUnsupported)
}

func qrCode(_ payload: Data, scale: CGFloat = 10) throws -> CIImage {
    guard let filter = CIFilter(name: "CIQRCodeGenerator") else {
        throw CocoaError(.featureUnsupported)
    }

    filter.setValue(payload, forKey: "inputMessage")
    filter.setValue("M", forKey: "inputCorrectionLevel")

    guard let image = filter.outputImage else {
        throw CocoaError(.fileWriteUnknown)
    }

    return image.transformed(by: CGAffineTransform(scaleX: scale, y: scale))
}

func code128(_ payload: Data) throws -> CIImage {
    guard let filter = CIFilter(name: "CICode128BarcodeGenerator") else {
        throw CocoaError(.featureUnsupported)
    }

    filter.setValue(payload, forKey: "inputMessage")
    filter.setValue(16, forKey: "inputQuietSpace")

    guard let image = filter.outputImage else {
        throw CocoaError(.fileWriteUnknown)
    }

    return image.transformed(by: CGAffineTransform(scaleX: 2, y: 4))
}

func composite(
    width: CGFloat,
    height: CGFloat,
    placements: [(image: CIImage, x: CGFloat, y: CGFloat)]
) -> CIImage {
    var canvas = CIImage(color: CIColor(red: 1, green: 1, blue: 1, alpha: 1))
        .cropped(to: CGRect(x: 0, y: 0, width: width, height: height))

    for placement in placements {
        let translated = placement.image.transformed(
            by: CGAffineTransform(translationX: placement.x, y: placement.y)
        )
        canvas = translated.composited(over: canvas)
    }

    return canvas
}

func write(_ image: CIImage, named name: String) throws {
    let destination = outputDirectory.appendingPathComponent(name)

    try context.writePNGRepresentation(
        of: image,
        to: destination,
        format: .RGBA8,
        colorSpace: colorSpace,
        options: [:]
    )
}

let basicQR = try qrCode(basicPayload)
let unicodeQR = try qrCode(unicodePayload)
let binaryQR = try qrCode(binaryPayload)

try write(basicQR, named: "qr_basic.png")
try write(unicodeQR, named: "qr_unicode.png")
try write(binaryQR, named: "qr_binary.png")

let multipleQR = composite(
    width: 600,
    height: 320,
    placements: [
        (basicQR, 30, 45),
        (unicodeQR, 300, 25),
    ]
)
try write(multipleQR, named: "qr_multiple.png")

let mixedFormats = composite(
    width: 820,
    height: 400,
    placements: [
        (basicQR, 30, 65),
        (try code128(Data("RXING-CODE128".utf8)), 350, 110),
    ]
)
try write(mixedFormats, named: "mixed_formats.png")
