import CoreGraphics
import CoreImage
import Foundation

struct Fixture {
    let name: String
    let payload: Data
}

let fixtures = [
    Fixture(name: "qr_basic.png", payload: Data("rxing-qr-basic".utf8)),
    Fixture(name: "qr_unicode.png", payload: Data("Zażółć gęślą jaźń".utf8)),
    Fixture(
        name: "qr_binary.png",
        payload: Data([0x72, 0x78, 0x69, 0x6e, 0x67, 0x00, 0xff, 0xfe, 0x80, 0x42])
    ),
]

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

for fixture in fixtures {
    guard let filter = CIFilter(name: "CIQRCodeGenerator") else {
        throw CocoaError(.featureUnsupported)
    }

    filter.setValue(fixture.payload, forKey: "inputMessage")
    filter.setValue("M", forKey: "inputCorrectionLevel")

    guard let image = filter.outputImage else {
        throw CocoaError(.fileWriteUnknown)
    }

    let scaled = image.transformed(by: CGAffineTransform(scaleX: 10, y: 10))
    let destination = outputDirectory.appendingPathComponent(fixture.name)

    try context.writePNGRepresentation(
        of: scaled,
        to: destination,
        format: .RGBA8,
        colorSpace: colorSpace,
        options: [:]
    )
}
