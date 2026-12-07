//! The plan's photo with its markers, as the PDF shows it. The PHP app bakes
//! the markers into the image with GD (`FaceMarkingRenderer`); Chromium draws
//! them here as an SVG laid over the untouched photo, in the same pixel space
//! (the photo capped at 900px) and with the same sizes, offsets and DejaVu
//! text, so a plan prints as it did.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::{ImageFormat, ImageReader};
use laravel::storage;
use serde::Serialize;
use serde_json::Value;

use crate::support::face_markers::{self, DEFAULT_COLOR, NOTE_TEXT_COLOR};
use crate::support::storage::PHOTOS;

/// The face drawing a plan without a photo is marked on.
const DEFAULT_BACKGROUND: &[u8] = include_bytes!("../../../../../public/face-draw.webp");

/// Backgrounds saved on the PHP server's own disk before the bucket existed.
const LEGACY_BACKGROUND_PREFIX: &str = "treatment-plans/";

const MAX_RENDER_SIZE: f64 = 900.0;
const REFERENCE_PAD_WIDTH: f64 = 360.0;
const ARROW_HEAD_LENGTH_FACTOR: f64 = 4.0;
const ARROW_HEAD_ANGLE_DEGREES: f64 = 28.0;
const BADGE_COLOR: &str = "#2C2C2C";
const NOTE_PILL_FILL: &str = "#FFF9F4";
const SHADOW: &str = "#2C2C2C";

/// GD's opacity for its `imagecolorallocatealpha` alphas of 72 and 82.
const ANCHOR_SHADOW_OPACITY: f64 = (127.0 - 72.0) / 127.0;
const PILL_SHADOW_OPACITY: f64 = (127.0 - 82.0) / 127.0;
const LEADER_HALO_OPACITY: f64 = (127.0 - 14.0) / 127.0;

/// GD sizes TrueType text in points at 96 dpi.
const PX_PER_PT: f64 = 96.0 / 72.0;

/// How far DejaVu's capitals rise above the baseline, in ems.
const CAP_HEIGHT: f64 = 0.73;

#[derive(Debug, Serialize)]
pub struct Visual {
    pub src: String,
    pub width: f64,
    pub height: f64,
    pub shapes: Vec<Shape>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Shape {
    Image {
        href: String,
    },
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        radius: f64,
        fill: String,
        opacity: f64,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        fill: String,
        opacity: f64,
    },
    Path {
        d: String,
        color: String,
        width: f64,
        opacity: f64,
        round: bool,
    },
    Polygon {
        points: String,
        color: String,
    },
    Ellipse {
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        color: String,
        width: f64,
    },
    Text {
        x: f64,
        y: f64,
        size: f64,
        bold: bool,
        centered: bool,
        color: String,
        content: String,
    },
}

/// The plan's own photo from the bucket, or the face drawing when it has
/// none, it predates the bucket or the bucket cannot hand it over.
pub async fn background(path: Option<&str>) -> Vec<u8> {
    let Some(path) = path.filter(|path| !path.is_empty() && !path.starts_with(LEGACY_BACKGROUND_PREFIX)) else {
        return DEFAULT_BACKGROUND.to_vec();
    };

    let contents = match storage::disk(PHOTOS) {
        Ok(disk) => disk.get(path).await.map(|bytes| bytes.to_vec()),
        Err(error) => Err(error),
    };

    contents.unwrap_or_else(|error| {
        tracing::warn!(%error, path, "could not read a treatment plan background for its PDF");

        DEFAULT_BACKGROUND.to_vec()
    })
}

/// Bytes that are no image the PDF can size print as they are, unmarked, as
/// GD's fallback does.
pub fn render(contents: &[u8], markers: &[Value]) -> Visual {
    let encoded = STANDARD.encode(contents);
    let reader = ImageReader::new(Cursor::new(contents)).with_guessed_format().ok();
    let format = reader.as_ref().and_then(ImageReader::format);
    let dimensions = reader.and_then(|reader| reader.into_dimensions().ok());

    let (Some(format), Some((width, height))) = (format, dimensions) else {
        return Visual {
            src: format!("data:image/jpeg;base64,{encoded}"),
            width: 0.0,
            height: 0.0,
            shapes: Vec::new(),
        };
    };

    let scale = (MAX_RENDER_SIZE / f64::from(width.max(height))).min(1.0);
    let canvas = Canvas {
        width: (f64::from(width) * scale).round().max(1.0),
        height: (f64::from(height) * scale).round().max(1.0),
    };

    Visual {
        src: format!("data:{};base64,{encoded}", mime(format)),
        width: canvas.width,
        height: canvas.height,
        shapes: canvas.draw(&face_markers::normalize(markers)),
    }
}

fn mime(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "image/png",
        ImageFormat::WebP => "image/webp",
        ImageFormat::Gif => "image/gif",
        _ => "image/jpeg",
    }
}

struct Canvas {
    width: f64,
    height: f64,
}

/// A label's lines and the box they need, as `labelBox()` measures them.
struct Label {
    lines: Vec<String>,
    width: f64,
    height: f64,
    padding_x: f64,
    padding_y: f64,
    line_height: f64,
}

impl Canvas {
    /// The legacy raster goes underneath, then every object in the order it
    /// was placed.
    fn draw(&self, markers: &[Value]) -> Vec<Shape> {
        let mut shapes = Vec::new();

        if let Some(image) = markers.iter().find(|marker| marker["type"] == "image") {
            shapes.push(Shape::Image {
                href: text(&image["src"]),
            });
        }

        let mut badges = 0;

        for marker in markers {
            match marker["type"].as_str().unwrap_or_default() {
                "image" => {}
                "line" => self.line(&mut shapes, marker),
                "arrow" => self.arrow(&mut shapes, marker),
                "stroke" => self.stroke(&mut shapes, marker),
                "ellipse" => self.ellipse(&mut shapes, marker),
                "text" => self.note(&mut shapes, marker),
                "badge" => {
                    badges += 1;
                    self.badge(&mut shapes, marker, badges);
                }
                _ => self.service(&mut shapes, marker),
            }
        }

        shapes
    }

    fn line(&self, shapes: &mut Vec<Shape>, marker: &Value) {
        let (x1, y1) = self.point(&marker["x1"], &marker["y1"]);
        let (x2, y2) = self.point(&marker["x2"], &marker["y2"]);

        shapes.push(Shape::Path {
            d: format!("M {x1} {y1} L {x2} {y2}"),
            color: text(&marker["color"]),
            width: self.thickness(marker),
            opacity: 1.0,
            round: false,
        });
    }

    fn arrow(&self, shapes: &mut Vec<Shape>, marker: &Value) {
        let (x1, y1) = self.point(&marker["x1"], &marker["y1"]);
        let (x2, y2) = self.point(&marker["x2"], &marker["y2"]);
        let thickness = self.thickness(marker);
        let angle = (y2 - y1).atan2(x2 - x1);
        let head = ARROW_HEAD_LENGTH_FACTOR * thickness;
        let half = ARROW_HEAD_ANGLE_DEGREES.to_radians();
        let color = text(&marker["color"]);

        shapes.push(Shape::Path {
            d: format!("M {x1} {y1} L {} {}", x2 - head * angle.cos(), y2 - head * angle.sin()),
            color: color.clone(),
            width: thickness,
            opacity: 1.0,
            round: false,
        });
        shapes.push(Shape::Polygon {
            points: format!(
                "{x2},{y2} {},{} {},{}",
                x2 - head * (angle - half).cos(),
                y2 - head * (angle - half).sin(),
                x2 - head * (angle + half).cos(),
                y2 - head * (angle + half).sin(),
            ),
            color,
        });
    }

    fn stroke(&self, shapes: &mut Vec<Shape>, marker: &Value) {
        let points = marker["points"].as_array().map(Vec::as_slice).unwrap_or_default();
        let d = points
            .iter()
            .enumerate()
            .map(|(index, point)| {
                let (x, y) = self.point(&point[0], &point[1]);

                format!("{} {x} {y}", if index == 0 { "M" } else { "L" })
            })
            .collect::<Vec<_>>()
            .join(" ");

        shapes.push(Shape::Path {
            d,
            color: text(&marker["color"]),
            width: self.thickness(marker),
            opacity: 1.0,
            round: true,
        });
    }

    fn ellipse(&self, shapes: &mut Vec<Shape>, marker: &Value) {
        let (left, top) = self.point(&marker["x1"], &marker["y1"]);
        let (right, bottom) = self.point(&marker["x2"], &marker["y2"]);

        shapes.push(Shape::Ellipse {
            cx: f64::midpoint(left, right),
            cy: f64::midpoint(top, bottom),
            rx: ((right - left) / 2.0).max(0.5),
            ry: ((bottom - top) / 2.0).max(0.5),
            color: text(&marker["color"]),
            width: self.thickness(marker),
        });
    }

    /// A phase-coloured pill with the service's name, tied to its numbered
    /// anchor by a leader line when the label sits away from it.
    fn service(&self, shapes: &mut Vec<Shape>, marker: &Value) {
        let phase = marker["phase"].as_i64().unwrap_or(1);
        let color = face_markers::PHASE_COLORS
            .iter()
            .find(|(number, _)| *number == phase)
            .map_or(DEFAULT_COLOR, |(_, color)| color)
            .to_owned();
        let (anchor_x, anchor_y) = self.pixel(&marker["x"], &marker["y"]);
        let (label_x, label_y) = self.pixel(&marker["label_x"], &marker["label_y"]);
        let radius = (self.width * 0.018).round().max(12.0);
        let font_size = (self.width * 0.016).round().max(11.0);
        let label = label(&text(&marker["label"]), &BOLD, font_size, (self.width * 0.42).round());
        let pill_width = label.width + label.padding_x * 2.0;
        let pill_height = label.height + label.padding_y * 2.0;
        let (x, y) = self.fit(label_x, label_y, pill_width, pill_height);
        let center_x = x + (pill_width / 2.0).round();
        let center_y = y + (pill_height / 2.0).round();

        if (center_x - anchor_x).hypot(center_y - anchor_y) > radius * 2.2 {
            let d = format!("M {anchor_x} {anchor_y} L {center_x} {center_y}");

            shapes.push(Shape::Path {
                d: d.clone(),
                color: "#FFFFFF".into(),
                width: 6.0,
                opacity: LEADER_HALO_OPACITY,
                round: false,
            });
            shapes.push(Shape::Path {
                d,
                color: color.clone(),
                width: 2.0,
                opacity: 1.0,
                round: false,
            });
        }

        pill(shapes, x, y, pill_width, pill_height, &color, "#FFFFFF");
        lines(
            shapes,
            &label,
            x + label.padding_x,
            y + label.padding_y,
            font_size,
            true,
            "#FFFFFF",
        );

        shapes.push(Shape::Circle {
            cx: anchor_x + 2.0,
            cy: anchor_y + 3.0,
            r: radius + 4.0,
            fill: SHADOW.into(),
            opacity: ANCHOR_SHADOW_OPACITY,
        });
        shapes.push(Shape::Circle {
            cx: anchor_x,
            cy: anchor_y,
            r: radius + 3.0,
            fill: "#FFFFFF".into(),
            opacity: 1.0,
        });
        shapes.push(Shape::Circle {
            cx: anchor_x,
            cy: anchor_y,
            r: radius,
            fill: color,
            opacity: 1.0,
        });
        centered(
            shapes,
            &phase.to_string(),
            anchor_x,
            anchor_y + 1.0,
            (radius * 0.9).round().max(11.0),
        );
    }

    /// A cream note with a dot of its colour, centred on where it was placed.
    fn note(&self, shapes: &mut Vec<Shape>, marker: &Value) {
        let color = text(&marker["color"]);
        let (center_x, center_y) = self.pixel(&marker["x"], &marker["y"]);
        let font_size = (self.width * 0.016).round().max(11.0);
        let label = label(&text(&marker["text"]), &REGULAR, font_size, (self.width * 0.38).round());
        let note_width = label.width + label.padding_x * 2.0 + 6.0;
        let note_height = label.height + label.padding_y * 2.0;
        let (x, y) = self.fit(center_x, center_y, note_width, note_height);

        pill(shapes, x, y, note_width, note_height, NOTE_PILL_FILL, &color);
        shapes.push(Shape::Circle {
            cx: x + 9.0,
            cy: y + 9.0,
            r: 3.5,
            fill: color,
            opacity: 1.0,
        });
        lines(
            shapes,
            &label,
            x + label.padding_x + 6.0,
            y + label.padding_y,
            font_size,
            false,
            NOTE_TEXT_COLOR,
        );
    }

    /// A dark numbered square, never a phase colour, so a step is not read
    /// as a phase.
    fn badge(&self, shapes: &mut Vec<Shape>, marker: &Value, number: usize) {
        let (center_x, center_y) = self.pixel(&marker["x"], &marker["y"]);
        let side = 2.0 * (self.width * 0.0135).round().max(9.0);
        let half = (side / 2.0).round();
        let radius = (side * 0.1875).round();

        shapes.push(Shape::Rect {
            x: center_x - half + 2.0,
            y: center_y - half + 3.0,
            width: side,
            height: side,
            radius,
            fill: SHADOW.into(),
            opacity: ANCHOR_SHADOW_OPACITY,
        });
        shapes.push(Shape::Rect {
            x: center_x - half,
            y: center_y - half,
            width: side,
            height: side,
            radius,
            fill: BADGE_COLOR.into(),
            opacity: 1.0,
        });
        centered(
            shapes,
            &number.to_string(),
            center_x,
            center_y + 1.0,
            (side * 0.42).round().max(8.0),
        );
    }

    /// `overlayThickness()` draws on a canvas twice the size.
    fn thickness(&self, marker: &Value) -> f64 {
        let width = marker["width"].as_f64().unwrap_or(2.0);

        (2.0 * width * self.width / REFERENCE_PAD_WIDTH).round().max(1.0) / 2.0
    }

    fn point(&self, x: &Value, y: &Value) -> (f64, f64) {
        (
            self.width * x.as_f64().unwrap_or_default() / 100.0,
            self.height * y.as_f64().unwrap_or_default() / 100.0,
        )
    }

    fn pixel(&self, x: &Value, y: &Value) -> (f64, f64) {
        let (x, y) = self.point(x, y);

        (x.round(), y.round())
    }

    /// The box's top-left corner, centred on the point and kept inside the image.
    fn fit(&self, center_x: f64, center_y: f64, width: f64, height: f64) -> (f64, f64) {
        (
            (center_x - (width / 2.0).round()).min(self.width - width).max(0.0),
            (center_y - (height / 2.0).round()).min(self.height - height).max(0.0),
        )
    }
}

fn pill(shapes: &mut Vec<Shape>, x: f64, y: f64, width: f64, height: f64, fill: &str, border: &str) {
    let radius = (height / 2.0).floor().clamp(6.0, 12.0);

    shapes.push(Shape::Rect {
        x: x + 2.0,
        y: y + 3.0,
        width,
        height,
        radius,
        fill: SHADOW.into(),
        opacity: PILL_SHADOW_OPACITY,
    });
    shapes.push(Shape::Rect {
        x,
        y,
        width,
        height,
        radius,
        fill: border.into(),
        opacity: 1.0,
    });
    shapes.push(Shape::Rect {
        x: x + 2.0,
        y: y + 2.0,
        width: width - 4.0,
        height: height - 4.0,
        radius: (radius - 2.0).max(4.0),
        fill: fill.into(),
        opacity: 1.0,
    });
}

/// Each line's capitals start at the top of its row, as GD places them.
fn lines(shapes: &mut Vec<Shape>, label: &Label, x: f64, y: f64, font_size: f64, bold: bool, color: &str) {
    let size = font_size * PX_PER_PT;

    for (index, line) in label.lines.iter().enumerate() {
        shapes.push(Shape::Text {
            x,
            y: y + index as f64 * label.line_height + size * CAP_HEIGHT,
            size,
            bold,
            centered: false,
            color: color.into(),
            content: line.clone(),
        });
    }
}

fn centered(shapes: &mut Vec<Shape>, content: &str, center_x: f64, center_y: f64, font_size: f64) {
    let size = font_size * PX_PER_PT;

    shapes.push(Shape::Text {
        x: center_x,
        y: center_y + size * CAP_HEIGHT / 2.0,
        size,
        bold: true,
        centered: true,
        color: "#FFFFFF".into(),
        content: content.into(),
    });
}

fn label(content: &str, font: &Font, font_size: f64, max_width: f64) -> Label {
    let lines = wrap(content, font, font_size, max_width.max(80.0));
    let width = lines.iter().map(|line| font.width(line, font_size)).fold(0.0, f64::max);
    let line_height = (font_size * 1.35).round().max(14.0);

    Label {
        height: lines.len() as f64 * line_height,
        lines,
        width,
        padding_x: (font_size * 0.65).round().max(8.0),
        padding_y: (font_size * 0.45).round().max(6.0),
        line_height,
    }
}

/// Word by word, a word that would overflow the line starting the next one.
fn wrap(content: &str, font: &Font, font_size: f64, max_width: f64) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();

    for word in content.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };

        if !line.is_empty() && font.width(&candidate, font_size) > max_width {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        } else {
            line = candidate;
        }
    }

    if !line.is_empty() {
        lines.push(line);
    }

    if lines.is_empty() {
        lines.push(String::new());
    }

    lines
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

static REGULAR: LazyLock<Font> =
    LazyLock::new(|| Font::parse(include_bytes!("../../../../../resources/fonts/DejaVuSans.ttf")));
static BOLD: LazyLock<Font> =
    LazyLock::new(|| Font::parse(include_bytes!("../../../../../resources/fonts/DejaVuSans-Bold.ttf")));

/// The advance widths of a TrueType font's BMP characters, enough to
/// measure a label the way `imagettfbbox()` does.
struct Font {
    units_per_em: f64,
    advances: HashMap<char, u16>,
    fallback: u16,
}

impl Font {
    fn width(&self, content: &str, font_size: f64) -> f64 {
        let units: f64 = content
            .chars()
            .map(|character| f64::from(*self.advances.get(&character).unwrap_or(&self.fallback)))
            .sum();

        (units * font_size * PX_PER_PT / self.units_per_em).round()
    }

    fn parse(ttf: &[u8]) -> Self {
        let table = |tag: &[u8; 4]| -> &[u8] {
            let count = usize::from(u16_at(ttf, 4));

            (0..count)
                .map(|index| 12 + index * 16)
                .find(|record| &ttf[*record..*record + 4] == tag)
                .map(|record| &ttf[u32_at(ttf, record + 8) as usize..])
                .unwrap_or_default()
        };

        let head = table(b"head");
        let hhea = table(b"hhea");
        let hmtx = table(b"hmtx");
        let metrics = usize::from(u16_at(hhea, 34));
        let advance = |glyph: u16| u16_at(hmtx, usize::from(glyph).min(metrics - 1) * 4);

        let advances = glyphs(table(b"cmap"))
            .into_iter()
            .map(|(character, glyph)| (character, advance(glyph)))
            .collect();

        Self {
            units_per_em: f64::from(u16_at(head, 18)),
            advances,
            fallback: advance(0),
        }
    }
}

/// The Windows Unicode BMP subtable (format 4): which glyph each character draws.
fn glyphs(cmap: &[u8]) -> Vec<(char, u16)> {
    let count = usize::from(u16_at(cmap, 2));
    let Some(offset) = (0..count).map(|index| 4 + index * 8).find_map(|record| {
        (u16_at(cmap, record) == 3 && u16_at(cmap, record + 2) == 1).then(|| u32_at(cmap, record + 4) as usize)
    }) else {
        return Vec::new();
    };

    let subtable = &cmap[offset..];
    let segments = usize::from(u16_at(subtable, 6) / 2);
    let ends = 14;
    let starts = ends + segments * 2 + 2;
    let deltas = starts + segments * 2;
    let range_offsets = deltas + segments * 2;
    let mut glyphs = Vec::new();

    for segment in 0..segments {
        let end = u16_at(subtable, ends + segment * 2);
        let start = u16_at(subtable, starts + segment * 2);
        let delta = u16_at(subtable, deltas + segment * 2);
        let range_offset_at = range_offsets + segment * 2;
        let range_offset = usize::from(u16_at(subtable, range_offset_at));

        for code in start..=end {
            if code == 0xFFFF {
                break;
            }

            let glyph = if range_offset == 0 {
                code.wrapping_add(delta)
            } else {
                let at = range_offset_at + range_offset + usize::from(code - start) * 2;

                match u16_at(subtable, at) {
                    0 => 0,
                    glyph => glyph.wrapping_add(delta),
                }
            };

            if let Some(character) = char::from_u32(u32::from(code)) {
                glyphs.push((character, glyph));
            }
        }
    }

    glyphs
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    bytes
        .get(at..at + 2)
        .map_or(0, |pair| u16::from_be_bytes([pair[0], pair[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 4)
        .map_or(0, |quad| u32::from_be_bytes([quad[0], quad[1], quad[2], quad[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dejavu_is_measured_from_its_own_metrics() {
        assert_eq!(BOLD.units_per_em, 2048.0);
        assert!(BOLD.width("Toxina", 11.0) > REGULAR.width("Toxina", 11.0));
        assert_eq!(REGULAR.width("", 11.0), 0.0);
        assert!(REGULAR.width("ção", 11.0) > 0.0);
    }

    #[test]
    fn a_long_label_wraps_at_the_width_it_is_given() {
        let lines = wrap("Preenchimento labial com ácido hialurônico", &BOLD, 11.0, 120.0);

        assert!(lines.len() > 1);
        assert!(
            lines
                .iter()
                .all(|line| BOLD.width(line, 11.0) <= 120.0 || !line.contains(' '))
        );
        assert_eq!(lines.join(" "), "Preenchimento labial com ácido hialurônico");
    }

    #[test]
    fn the_face_drawing_is_capped_at_the_render_size() {
        let visual = render(DEFAULT_BACKGROUND, &[]);

        assert!(visual.src.starts_with("data:image/webp;base64,"));
        assert!(visual.width > 0.0 && visual.height > 0.0);
        assert!(visual.width.max(visual.height) <= 900.0);
        assert!(visual.shapes.is_empty());
    }

    #[test]
    fn bytes_that_are_no_image_print_unmarked() {
        let visual = render(b"not an image", &[json!({ "label": "Botox", "x": 50, "y": 50 })]);

        assert!(visual.src.starts_with("data:image/jpeg;base64,"));
        assert!(visual.shapes.is_empty());
    }

    #[test]
    fn a_service_draws_its_pill_label_and_numbered_anchor() {
        let canvas = Canvas {
            width: 600.0,
            height: 800.0,
        };
        let markers = face_markers::normalize(&[json!({
            "id": "p1", "x": 50, "y": 50, "label_x": 50, "label_y": 50, "label": "Botox", "phase": 2,
        })]);
        let shapes = canvas.draw(&markers);

        assert!(
            shapes
                .iter()
                .any(|shape| matches!(shape, Shape::Text { content, .. } if content == "Botox"))
        );
        assert!(
            shapes
                .iter()
                .any(|shape| matches!(shape, Shape::Text { content, centered: true, .. } if content == "2"))
        );
        assert!(
            shapes
                .iter()
                .any(|shape| matches!(shape, Shape::Circle { fill, r, .. } if fill == "#6F9F93" && *r == 12.0))
        );
        assert!(
            !shapes
                .iter()
                .any(|shape| matches!(shape, Shape::Path { width, .. } if *width == 6.0)),
            "no leader line when the label sits on its anchor"
        );
    }

    #[test]
    fn a_label_dragged_away_gets_a_leader_line_and_stays_inside_the_image() {
        let canvas = Canvas {
            width: 600.0,
            height: 800.0,
        };
        let markers = face_markers::normalize(&[json!({
            "id": "p1", "x": 20, "y": 20, "label_x": 100, "label_y": 100, "label": "Preenchimento", "phase": 1,
        })]);
        let shapes = canvas.draw(&markers);

        assert!(
            shapes
                .iter()
                .any(|shape| matches!(shape, Shape::Path { width, .. } if *width == 6.0))
        );
        assert!(shapes.iter().all(|shape| match shape {
            Shape::Rect {
                x,
                y,
                width,
                height,
                opacity,
                ..
            } if *opacity == 1.0 => {
                *x >= 0.0 && *y >= 0.0 && x + width <= 600.0 && y + height <= 800.0
            }
            _ => true,
        }));
    }

    #[test]
    fn drawings_badges_and_notes_are_drawn_in_order() {
        let canvas = Canvas {
            width: 360.0,
            height: 480.0,
        };
        let markers = face_markers::normalize(&[
            json!({ "id": "l", "type": "line", "x1": 0, "y1": 0, "x2": 50, "y2": 50, "width": 5 }),
            json!({ "id": "a", "type": "arrow", "x1": 10, "y1": 10, "x2": 60, "y2": 10 }),
            json!({ "id": "e", "type": "ellipse", "x1": 10, "y1": 10, "x2": 30, "y2": 40 }),
            json!({ "id": "s", "type": "stroke", "points": [[1, 1], [2, 2], [3, 5]] }),
            json!({ "id": "b1", "type": "badge", "x": 40, "y": 40 }),
            json!({ "id": "b2", "type": "badge", "x": 60, "y": 60 }),
            json!({ "id": "t", "type": "text", "x": 30, "y": 70, "text": "Avaliar", "color": "#6F9F93" }),
        ]);
        let shapes = canvas.draw(&markers);

        assert_eq!(
            shapes[0],
            Shape::Path {
                d: "M 0 0 L 180 240".into(),
                color: DEFAULT_COLOR.into(),
                width: 5.0,
                opacity: 1.0,
                round: false,
            }
        );
        assert!(matches!(&shapes[2], Shape::Polygon { .. }));
        assert!(matches!(&shapes[3], Shape::Ellipse { rx, ry, .. } if *rx == 36.0 && *ry == 72.0));
        assert!(matches!(&shapes[4], Shape::Path { round: true, .. }));
        assert!(
            shapes
                .iter()
                .any(|shape| matches!(shape, Shape::Text { content, .. } if content == "2"))
        );
        assert!(shapes.iter().any(
            |shape| matches!(shape, Shape::Text { content, color, bold: false, .. } if content == "Avaliar" && color == NOTE_TEXT_COLOR)
        ));
    }

    #[test]
    fn a_migrated_drawing_goes_underneath() {
        let canvas = Canvas {
            width: 360.0,
            height: 480.0,
        };
        let src = "data:image/png;base64,iVBORw0KGgo=";
        let markers = face_markers::normalize(&[
            json!({ "id": "p1", "x": 50, "y": 50, "label": "Botox" }),
            json!({ "id": "img", "type": "image", "src": src }),
        ]);

        assert_eq!(canvas.draw(&markers)[0], Shape::Image { href: src.into() });
    }
}
