//! QR codes for the audit-trail page, as PNG data URIs.
//!
//! PNG rather than SVG because the image ends up inside the PDF whose bytes
//! are hashed, and a raster renders the same everywhere. The matrix is built
//! module for module the way the PHP app's bacon/bacon-qr-code built it:
//! error correction level M, the whole content in one segment of the
//! narrowest mode that holds it, the smallest version that fits, and the mask
//! bacon's own penalty rules pick. Each module is painted 4 px square inside
//! a 2-module quiet zone.

use std::io::Cursor;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::{ImageFormat, Luma};
use qrcode::bits::Bits;
use qrcode::canvas::{Canvas, MaskPattern};
use qrcode::types::QrResult;
use qrcode::{Color, EcLevel, Version, ec};

const MODULE_SIZE: u32 = 4;
const QUIET_ZONE_MODULES: u32 = 2;

/// In bacon's order, which keeps the first mask with the lowest penalty.
const MASKS: [MaskPattern; 8] = [
    MaskPattern::Checkerboard,
    MaskPattern::HorizontalLines,
    MaskPattern::VerticalLines,
    MaskPattern::DiagonalLines,
    MaskPattern::LargeCheckerboard,
    MaskPattern::Fields,
    MaskPattern::Diamonds,
    MaskPattern::Meadow,
];

const ALPHANUMERIC: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

/// The modules of a QR code, row by row.
pub struct Matrix {
    pub width: usize,
    pub modules: Vec<bool>,
}

impl Matrix {
    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        self.modules[y * self.width + x]
    }
}

/// The PNG as a `data:` URI, or `None` when the content is too long for a QR
/// code.
pub fn data_uri(content: &str) -> Option<String> {
    let png = png(content)?;

    Some(format!("data:image/png;base64,{}", STANDARD.encode(png)))
}

pub fn png(content: &str) -> Option<Vec<u8>> {
    let matrix = matrix(content)?;
    let quiet = QUIET_ZONE_MODULES * MODULE_SIZE;
    let drawn = quiet..quiet + matrix.width as u32 * MODULE_SIZE;
    let side = drawn.end + quiet;

    let image = image::GrayImage::from_fn(side, side, |x, y| {
        let dark = drawn.contains(&x)
            && drawn.contains(&y)
            && matrix.is_dark(
                ((x - quiet) / MODULE_SIZE) as usize,
                ((y - quiet) / MODULE_SIZE) as usize,
            );

        Luma([if dark { 0 } else { 255 }])
    });

    let mut bytes = Cursor::new(Vec::new());

    image.write_to(&mut bytes, ImageFormat::Png).ok()?;

    Some(bytes.into_inner())
}

pub fn matrix(content: &str) -> Option<Matrix> {
    let (version, data) = (1..=40).find_map(|version| {
        let version = Version::Normal(version);
        let mut bits = Bits::new(version);

        push_segment(&mut bits, content.as_bytes()).ok()?;
        bits.push_terminator(EcLevel::M).ok()?;

        Some((version, bits.into_bytes()))
    })?;

    let (data, ec) = ec::construct_codewords(&data, version, EcLevel::M).ok()?;
    let mut canvas = Canvas::new(version, EcLevel::M);

    canvas.draw_all_functional_patterns();
    canvas.draw_data(&data, &ec);

    let width = version.width() as usize;

    MASKS
        .into_iter()
        .map(|mask| {
            let mut masked = canvas.clone();
            masked.apply_mask(mask);

            Matrix {
                width,
                modules: masked
                    .into_colors()
                    .into_iter()
                    .map(|color| color == Color::Dark)
                    .collect(),
            }
        })
        .min_by_key(penalty)
}

/// Bacon's `Encoder::chooseMode`: digits only, then the alphanumeric set,
/// otherwise bytes.
fn push_segment(bits: &mut Bits, content: &[u8]) -> QrResult<()> {
    if content.is_empty() {
        bits.push_byte_data(content)
    } else if content.iter().all(u8::is_ascii_digit) {
        bits.push_numeric_data(content)
    } else if content.iter().all(|byte| ALPHANUMERIC.contains(byte)) {
        bits.push_alphanumeric_data(content)
    } else {
        bits.push_byte_data(content)
    }
}

/// Bacon's `MaskUtil` rules, which differ from the specification's in the
/// details and so pick a different mask than other encoders would.
fn penalty(matrix: &Matrix) -> u32 {
    let width = matrix.width;
    let at = |x: isize, y: isize| -> Option<bool> {
        (x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < width)
            .then(|| matrix.is_dark(x as usize, y as usize))
    };
    let dark = |x: usize, y: usize| matrix.is_dark(x, y);
    let mut penalty = 0;

    // Runs of five or more modules of one color, across and down.
    for horizontal in [true, false] {
        for i in 0..width {
            let mut run = 0;
            let mut previous = None;

            for j in 0..width {
                let bit = if horizontal { dark(j, i) } else { dark(i, j) };

                if previous == Some(bit) {
                    run += 1;
                } else {
                    if run >= 5 {
                        penalty += 3 + (run - 5);
                    }

                    run = 1;
                    previous = Some(bit);
                }
            }

            if run >= 5 {
                penalty += 3 + (run - 5);
            }
        }
    }

    // 2x2 blocks of one color.
    for y in 0..width - 1 {
        for x in 0..width - 1 {
            let value = dark(x, y);

            if value == dark(x + 1, y) && value == dark(x, y + 1) && value == dark(x + 1, y + 1) {
                penalty += 3;
            }
        }
    }

    // A finder-like 1011101 run with four light modules on either side.
    const FINDER: [bool; 7] = [true, false, true, true, true, false, true];

    for y in 0..width as isize {
        for x in 0..width as isize {
            for (dx, dy) in [(1, 0), (0, 1)] {
                let step = |offset: isize| at(x + dx * offset, y + dy * offset);

                let finder = (0..7).all(|offset| step(offset) == Some(FINDER[offset as usize]));
                let light_after = (7..=10).all(|offset| step(offset) == Some(false));
                let light_before = (1..=4).all(|offset| step(-offset) == Some(false));

                if finder && (light_after || light_before) {
                    penalty += 40;
                }
            }
        }
    }

    // How far the dark share strays from half, in 5% steps.
    let dark_count = matrix.modules.iter().filter(|module| **module).count();
    let ratio = dark_count as f64 / (width * width) as f64;

    penalty + ((ratio - 0.5).abs() * 20.0).floor() as u32 * 10
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What bacon/bacon-qr-code's `Encoder::encode(.., ErrorCorrectionLevel::M(),
    /// 'ISO-8859-1')` produced for the same URL in the PHP app.
    const PHP_MATRIX: &str = "\
#######.##....#...#..##...#######
#.....#.#........#.####...#.....#
#.###.#.#####....##.##.##.#.###.#
#.###.#..#.........#....#.#.###.#
#.###.#.#.#.####.##.##.#..#.###.#
#.....#..#.##.....#.#.###.#.....#
#######.#.#.#.#.#.#.#.#.#.#######
............##....###.##.........
#..#######....####.#....##..#.###
##.#.#......#.##...###.#....###..
.###..#..####.#####..#.#..#.###.#
..##....##..#.#.##..#.#...##..#.#
..#.#.#.#.#.###.###.###.###....##
.#.#.#..#.####..#..#.........#...
...#####.#..#...###...#...####...
##.#.#.....#####..##..#..#.####.#
#...#####...#.#...###.#########..
..####..#....###..#####..##.#.###
.###..##.##.#.###..#...#.###.##.#
##.###.##..##..#.##..#.##...###.#
####.##..###.###....##..##.###.#.
####.#..##..##..###.#.#..#.##.#..
#.....#..#.##..##....###.##.#.###
#..##..#...#..#.##.....#..#.#.#.#
###.###..#...#.#...##.#########..
........#.#...###......##...#.##.
#######.#.....##..#######.#.#.#..
#.....#.#.##.#.....##..##...####.
#.###.#.###...##.##.##.######...#
#.###.#.#...###..#..##..##.#.##.#
#.###.#...#.##..#...#..#.#.###.##
#.....#..#...####.#....#..#######
#######.####.##.##......##.##.#..";

    #[test]
    fn the_matrix_matches_the_php_apps() {
        let matrix = matrix("https://visocare.com.br/verificar/ABCD2345EFGH").expect("fits");
        let rows: Vec<String> = (0..matrix.width)
            .map(|y| {
                (0..matrix.width)
                    .map(|x| if matrix.is_dark(x, y) { '#' } else { '.' })
                    .collect()
            })
            .collect();

        assert_eq!(rows.join("\n"), PHP_MATRIX);
    }

    #[test]
    fn the_png_is_four_pixels_a_module_with_a_quiet_zone() {
        let png = png("https://visocare.com.br/verificar/ABCD2345EFGH").expect("fits");
        let image = image::load_from_memory(&png).expect("a png").to_luma8();

        // 33 modules plus 2 on each side, 4 px each.
        assert_eq!(image.dimensions(), (148, 148));
        assert_eq!(image.get_pixel(0, 0), &Luma([255]));
        assert_eq!(image.get_pixel(8, 8), &Luma([0]));
        assert_eq!(image.get_pixel(11, 11), &Luma([0]));
    }

    #[test]
    fn the_data_uri_carries_a_png() {
        let uri = data_uri("https://visocare.com.br/verificar/ABCD2345EFGH").expect("fits");

        assert!(uri.starts_with("data:image/png;base64,iVBORw0KGgo"));
    }

    #[test]
    fn content_too_long_for_a_qr_code_has_none() {
        assert!(data_uri(&"x".repeat(4000)).is_none());
    }
}
