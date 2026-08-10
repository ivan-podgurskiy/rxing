use image::{DynamicImage, GrayImage, ImageFormat, Luma, imageops};
use rxing::{
    BarcodeFormat, Writer,
    common::BitMatrix,
    datamatrix::DataMatrixWriter,
    oned::{Code128Writer, EAN13Writer},
    qrcode::QRCodeWriter,
};
use std::{env, fs, path::Path};

const BASIC: &str = "rxing-qr-basic";
const UNICODE: &str = "Zażółć gęślą jaźń";
const BINARY: &str = "rxing\u{0000}\u{00ff}\u{00fe}\u{0080}B";
const DATA_MATRIX: &str = "RXING-DATA-MATRIX";
const CODE_128: &str = "RXING-CODE128";
const EAN_13: &str = "5901234123457";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = env::args().nth(1).ok_or("usage: generator OUTPUT_DIR")?;
    let output = Path::new(&output);
    fs::create_dir_all(output)?;

    let basic = render(
        &QRCodeWriter.encode(BASIC, &BarcodeFormat::QR_CODE, 290, 290)?,
        1,
    );
    let unicode = render(
        &QRCodeWriter.encode(UNICODE, &BarcodeFormat::QR_CODE, 330, 330)?,
        1,
    );
    let binary = render(
        &QRCodeWriter.encode(BINARY, &BarcodeFormat::QR_CODE, 290, 290)?,
        1,
    );
    let data_matrix = render(
        &DataMatrixWriter.encode(DATA_MATRIX, &BarcodeFormat::DATA_MATRIX, 240, 240)?,
        1,
    );
    let code_128 = render(
        &Code128Writer.encode(CODE_128, &BarcodeFormat::CODE_128, 800, 180)?,
        1,
    );
    let ean_13 = render(
        &EAN13Writer.encode(EAN_13, &BarcodeFormat::EAN_13, 800, 180)?,
        1,
    );

    write(output, "qr_basic.png", &basic, ImageFormat::Png)?;
    write(output, "qr_unicode.png", &unicode, ImageFormat::Png)?;
    write(output, "qr_binary.png", &binary, ImageFormat::Png)?;
    write(output, "data_matrix.png", &data_matrix, ImageFormat::Png)?;
    write(output, "code_128.png", &code_128, ImageFormat::Png)?;
    write(
        output,
        "code_128_rotated.png",
        &imageops::rotate90(&code_128),
        ImageFormat::Png,
    )?;
    write(output, "ean_13.png", &ean_13, ImageFormat::Png)?;

    write(output, "qr_jpeg.jpg", &basic, ImageFormat::Jpeg)?;
    write(output, "qr_gif.gif", &basic, ImageFormat::Gif)?;
    write(output, "qr_bmp.bmp", &basic, ImageFormat::Bmp)?;
    write(output, "qr_webp.webp", &basic, ImageFormat::WebP)?;
    write(
        output,
        "qr_rotated.png",
        &imageops::rotate90(&basic),
        ImageFormat::Png,
    )?;

    let mut inverted = basic.clone();
    for pixel in inverted.pixels_mut() {
        pixel.0[0] = u8::MAX - pixel.0[0];
    }
    write(output, "qr_inverted.png", &inverted, ImageFormat::Png)?;

    let mut damaged = basic.clone();
    for y in 135..145 {
        for x in 135..145 {
            damaged.put_pixel(x, y, Luma([u8::MAX]));
        }
    }
    write(output, "qr_damaged.png", &damaged, ImageFormat::Png)?;

    let multiple = composite(680, 380, &[(&basic, 25, 45), (&unicode, 330, 25)]);
    write(output, "qr_multiple.png", &multiple, ImageFormat::Png)?;

    let mixed = composite(1_080, 460, &[(&basic, 25, 85), (&code_128, 300, 140)]);
    write(output, "mixed_formats.png", &mixed, ImageFormat::Png)?;

    write(
        output,
        "no_code.png",
        &GrayImage::from_pixel(240, 180, Luma([u8::MAX])),
        ImageFormat::Png,
    )?;

    write(
        output,
        "wide_no_code.png",
        &GrayImage::from_pixel(10_001, 1, Luma([u8::MAX])),
        ImageFormat::Png,
    )?;
    write(
        output,
        "tall_no_code.png",
        &GrayImage::from_pixel(1, 10_001, Luma([u8::MAX])),
        ImageFormat::Png,
    )?;
    write(
        output,
        "pixel_limit.jpg",
        &GrayImage::from_pixel(10_000, 4_001, Luma([u8::MAX])),
        ImageFormat::Jpeg,
    )?;

    let basic_bytes = fs::read(output.join("qr_basic.png"))?;
    fs::write(
        output.join("truncated_png.png"),
        &basic_bytes[..basic_bytes.len() / 2],
    )?;
    let jpeg_bytes = fs::read(output.join("qr_jpeg.jpg"))?;
    fs::write(output.join("truncated_jpeg.jpg"), &jpeg_bytes[..16])?;

    write_png_header(output, "oversized_width.png", 10_001, 1)?;
    write_png_header(output, "oversized_height.png", 1, 10_001)?;
    write_png_header(output, "oversized_pixels.png", 10_000, 4_001)?;

    Ok(())
}

fn render(matrix: &BitMatrix, scale: u32) -> GrayImage {
    let mut image = GrayImage::from_pixel(
        matrix.width() * scale,
        matrix.height() * scale,
        Luma([u8::MAX]),
    );

    for y in 0..matrix.height() {
        for x in 0..matrix.width() {
            if matrix.get(x, y) {
                for scaled_y in (y * scale)..((y + 1) * scale) {
                    for scaled_x in (x * scale)..((x + 1) * scale) {
                        image.put_pixel(scaled_x, scaled_y, Luma([0]));
                    }
                }
            }
        }
    }

    image
}

fn composite(width: u32, height: u32, images: &[(&GrayImage, u32, u32)]) -> GrayImage {
    let mut canvas = GrayImage::from_pixel(width, height, Luma([u8::MAX]));

    for (image, x, y) in images {
        imageops::overlay(&mut canvas, *image, i64::from(*x), i64::from(*y));
    }

    canvas
}

fn write(
    output: &Path,
    name: &str,
    image: &GrayImage,
    format: ImageFormat,
) -> Result<(), image::ImageError> {
    DynamicImage::ImageLuma8(image.clone())
        .to_rgb8()
        .save_with_format(output.join(name), format)
}

fn write_png_header(
    output: &Path,
    name: &str,
    width: u32,
    height: u32,
) -> Result<(), std::io::Error> {
    let mut png = fs::read(output.join("no_code.png"))?;
    png[16..20].copy_from_slice(&width.to_be_bytes());
    png[20..24].copy_from_slice(&height.to_be_bytes());
    let checksum = crc32(&png[12..29]);
    png[29..33].copy_from_slice(&checksum.to_be_bytes());
    fs::write(output.join(name), png)
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}
