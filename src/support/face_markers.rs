//! What a facial marker is, as the PHP app's `FaceMarkerModel` describes it:
//! the objects a professional places on a face drawing or photo, and the
//! rules that turn a browser-supplied list into the sanitised one every
//! renderer draws. Treatment plans and the PHP app read the same
//! `markers` column, so the shapes, clamps and caps here match it exactly.

use laravel::prelude::*;
use serde_json::{Map, Value, json};

pub const MIN_PHASE: i64 = 1;
pub const MAX_PHASE: i64 = 4;

/// Phase 1's rose, which a marker without a readable colour falls back to.
pub const DEFAULT_COLOR: &str = "#C18080";

/// The ink free-text notes are written in.
pub const NOTE_TEXT_COLOR: &str = "#3F3333";

const MAX_SERVICE_LABEL_LENGTH: usize = 80;
const MAX_TEXT_LENGTH: usize = 120;
const MAX_UNIT_LENGTH: usize = 32;

const LABEL_FLIP_X: f64 = 76.0;
const LABEL_OFFSET_X: f64 = 12.0;
const LABEL_FLIP_Y: f64 = 82.0;
const LABEL_OFFSET_Y: f64 = 10.0;

pub const LINE_WIDTH_THIN: i64 = 2;
pub const LINE_WIDTH_THICK: i64 = 5;

const MAX_STROKE_POINTS: usize = 500;
const MAX_BADGES: usize = 99;
const MAX_MARKERS: usize = 300;

/// The treatment-plan phase palette. A professional reads the phase off the
/// colour in the plan, the PDF and the public view.
pub const PHASE_COLORS: [(i64, &str); 4] = [(1, DEFAULT_COLOR), (2, "#6F9F93"), (3, "#8F79A8"), (4, "#B8875B")];

/// The colours a free-text marker may take: the phase palette and the note ink.
pub fn text_colors() -> Vec<&'static str> {
    PHASE_COLORS
        .iter()
        .map(|(_, color)| *color)
        .chain([NOTE_TEXT_COLOR])
        .collect()
}

/// The procedure pad's free-hand inks, which are deliberately not the phase palette.
pub const INK_COLORS: [&str; 4] = ["#1a1a1a", DEFAULT_COLOR, "#4a90d9", "#27ae60"];

/// The id a procedure's old `face_drawing_data` raster carries once it is
/// wrapped as an `image` object.
pub const LEGACY_IMAGE_ID: &str = "legacy-face-drawing";

/// A procedure's old raster drawing as the single full-frame `image` object
/// the pad mounts underneath everything else.
pub fn legacy_image(src: &str) -> Value {
    json!({ "id": LEGACY_IMAGE_ID, "type": "image", "src": src })
}

/// Turns a raw marker list into the objects a renderer draws: coordinates
/// clamped, colours validated, widths whitelisted, unknown types dropped and
/// the badge and overall caps applied.
pub fn normalize(markers: &[Value]) -> Vec<Value> {
    let mut normalized = Vec::new();
    let mut image_added = false;

    for (index, marker) in markers.iter().enumerate() {
        let Some(marker) = marker.as_object() else {
            continue;
        };

        let Some(kind) = kind_of(marker) else {
            continue;
        };
        let id = id_of(marker, index);

        let object = match kind {
            "arrow" | "line" => line_marker(marker, id, kind),
            "ellipse" => box_marker(marker, id, kind),
            "stroke" => stroke_marker(marker, id),
            "badge" => Some(badge_marker(marker, id)),
            "image" if image_added => None,
            "image" => {
                let image = image_marker(marker, id);
                image_added = image.is_some();
                image
            }
            "service" | "text" => anchored_marker(marker, id, kind),
            _ => None,
        };

        normalized.extend(object);
    }

    apply_caps(normalized)
}

/// The plan's price: every service marker's total, in cents.
pub fn total(normalized: &[Value]) -> i64 {
    normalized
        .iter()
        .filter(|marker| marker["type"] == "service")
        .filter_map(|marker| marker["total"].as_i64())
        .sum()
}

/// Where a service label sits when the professional never dragged it: pushed
/// away from its anchor, and back toward the centre near the right or bottom edge.
pub fn default_label_position(x: f64, y: f64) -> (f64, f64) {
    let label_x = if x > LABEL_FLIP_X {
        x - LABEL_OFFSET_X
    } else {
        x + LABEL_OFFSET_X
    };
    let label_y = if y > LABEL_FLIP_Y {
        y - LABEL_OFFSET_Y
    } else {
        y + LABEL_OFFSET_Y
    };

    (clamp_percentage(label_x), clamp_percentage(label_y))
}

/// A missing type is a service marker, as in the first plans; anything
/// that is not text is dropped.
fn kind_of(marker: &Map<String, Value>) -> Option<&str> {
    match marker.get("type") {
        None => Some("service"),
        Some(Value::String(kind)) => Some(kind),
        Some(_) => None,
    }
}

fn id_of(marker: &Map<String, Value>, index: usize) -> String {
    let id = marker.get("id").filter(|id| is_truthy(id)).map(php_string);

    id.unwrap_or_else(|| format!("marker_{index}"))
}

fn line_marker(marker: &Map<String, Value>, id: String, kind: &str) -> Option<Value> {
    let [x1, y1, x2, y2] = corners(marker);

    if x1 == x2 && y1 == y2 {
        return None;
    }

    Some(json!({
        "id": id,
        "type": kind,
        "x1": x1,
        "y1": y1,
        "x2": x2,
        "y2": y2,
        "color": color_of(marker),
        "width": width_of(marker),
    }))
}

fn box_marker(marker: &Map<String, Value>, id: String, kind: &str) -> Option<Value> {
    let [x1, y1, x2, y2] = corners(marker);
    let (left, right) = (x1.min(x2), x1.max(x2));
    let (top, bottom) = (y1.min(y2), y1.max(y2));

    if left == right || top == bottom {
        return None;
    }

    Some(json!({
        "id": id,
        "type": kind,
        "x1": left,
        "y1": top,
        "x2": right,
        "y2": bottom,
        "color": color_of(marker),
        "width": width_of(marker),
    }))
}

/// Consecutive duplicates collapse and the path stops at 500 points; fewer
/// than two distinct points is no stroke at all.
fn stroke_marker(marker: &Map<String, Value>, id: String) -> Option<Value> {
    let raw_points = match marker.get("points") {
        None => &Vec::new(),
        Some(Value::Array(points)) => points,
        Some(_) => return None,
    };

    let mut points: Vec<[f64; 2]> = Vec::new();

    for point in raw_points {
        let Some((x, y)) = point_of(point) else {
            continue;
        };
        let point = [clamp_percentage_of(&x), clamp_percentage_of(&y)];

        if points.last() == Some(&point) {
            continue;
        }

        points.push(point);

        if points.len() >= MAX_STROKE_POINTS {
            break;
        }
    }

    if points.len() < 2 {
        return None;
    }

    Some(json!({
        "id": id,
        "type": "stroke",
        "points": points,
        "color": color_of(marker),
        "width": width_of(marker),
    }))
}

/// A badge keeps only its place: its number is its order among the badges.
fn badge_marker(marker: &Map<String, Value>, id: String) -> Value {
    json!({
        "id": id,
        "type": "badge",
        "x": coordinate(marker, "x", 50.0),
        "y": coordinate(marker, "y", 50.0),
    })
}

fn image_marker(marker: &Map<String, Value>, id: String) -> Option<Value> {
    let src = marker.get("src").map(php_string).unwrap_or_default();

    is_inline_raster(&src).then(|| {
        json!({
            "id": id,
            "type": "image",
            "src": src,
        })
    })
}

/// Service and text markers: an anchor, plus a label position when one was dragged.
fn anchored_marker(marker: &Map<String, Value>, id: String, kind: &str) -> Option<Value> {
    let x = coordinate(marker, "x", 50.0);
    let y = coordinate(marker, "y", 50.0);
    let label_x = marker
        .get("label_x")
        .filter(|value| is_numeric(value))
        .map(clamp_percentage_of);
    let label_y = marker
        .get("label_y")
        .filter(|value| is_numeric(value))
        .map(clamp_percentage_of);

    let mut object = Map::new();
    object.insert("id".into(), json!(id));
    object.insert("type".into(), json!(kind));
    object.insert("x".into(), json!(x));
    object.insert("y".into(), json!(y));

    if kind == "text" {
        let text = limited(marker.get("text"), MAX_TEXT_LENGTH);

        if text.is_empty() {
            return None;
        }

        if let Some(label_x) = label_x {
            object.insert("label_x".into(), json!(label_x));
        }
        if let Some(label_y) = label_y {
            object.insert("label_y".into(), json!(label_y));
        }
        object.insert("text".into(), json!(text));
        object.insert("color".into(), json!(color_of(marker)));

        return Some(Value::Object(object));
    }

    let label = limited(marker.get("label"), MAX_SERVICE_LABEL_LENGTH);

    if label.is_empty() {
        return None;
    }

    let (label_x, label_y) = match (label_x, label_y) {
        (Some(label_x), Some(label_y)) => (label_x, label_y),
        _ => default_label_position(x, y),
    };
    let unit = match marker.get("unit") {
        None => "unidade".to_string(),
        unit => limited(unit, MAX_UNIT_LENGTH),
    };
    let quantity = marker.get("quantity").map_or(1.0, php_float).max(0.0);
    let unit_price = marker.get("unit_price").map_or(0, php_int).max(0);
    let phase = marker
        .get("phase")
        .map_or(MIN_PHASE, php_int)
        .clamp(MIN_PHASE, MAX_PHASE);

    object.insert("label_x".into(), json!(label_x));
    object.insert("label_y".into(), json!(label_y));
    object.insert("label".into(), json!(label));
    object.insert("unit".into(), json!(unit));
    object.insert("quantity".into(), json!(quantity));
    object.insert("unit_price".into(), json!(unit_price));
    object.insert("total".into(), json!((quantity * unit_price as f64).round() as i64));
    object.insert("phase".into(), json!(phase));

    Some(Value::Object(object))
}

/// At most 99 badges, then at most 300 objects overall, so a long list
/// never keeps a hundredth badge because it sat early.
fn apply_caps(normalized: Vec<Value>) -> Vec<Value> {
    let mut badges = 0;

    normalized
        .into_iter()
        .filter(|marker| {
            if marker["type"] != "badge" {
                return true;
            }

            badges += 1;
            badges <= MAX_BADGES
        })
        .take(MAX_MARKERS)
        .collect()
}

/// Only an inline base64 PNG, JPEG or WebP: never a URL the renderer would fetch.
fn is_inline_raster(src: &str) -> bool {
    let Some(rest) = src.strip_prefix("data:image/") else {
        return false;
    };
    let Some((format, data)) = rest.split_once(";base64,") else {
        return false;
    };

    matches!(format, "png" | "jpeg" | "webp")
        && !data.is_empty()
        && data
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
}

fn corners(marker: &Map<String, Value>) -> [f64; 4] {
    ["x1", "y1", "x2", "y2"].map(|key| coordinate(marker, key, 0.0))
}

fn coordinate(marker: &Map<String, Value>, key: &str, default: f64) -> f64 {
    marker.get(key).map_or(clamp_percentage(default), clamp_percentage_of)
}

fn point_of(point: &Value) -> Option<(Value, Value)> {
    match point {
        Value::Array(values) if values.len() >= 2 => Some((values[0].clone(), values[1].clone())),
        Value::Object(values) if values.len() >= 2 => Some((
            values.get("0").cloned().unwrap_or(json!(0)),
            values.get("1").cloned().unwrap_or(json!(0)),
        )),
        _ => None,
    }
}

fn color_of(marker: &Map<String, Value>) -> String {
    let color = marker
        .get("color")
        .map_or_else(|| DEFAULT_COLOR.to_string(), php_string);

    valid_hex_color(&color)
}

/// Upper-case hex, or the default rose for anything else.
pub fn valid_hex_color(color: &str) -> String {
    let is_hex = color.len() == 7 && color.starts_with('#') && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit());

    if is_hex {
        color.to_uppercase()
    } else {
        DEFAULT_COLOR.to_string()
    }
}

/// Only an exact 5 stays thick; everything else is the thin line.
fn width_of(marker: &Map<String, Value>) -> i64 {
    match marker.get("width").map(php_int) {
        Some(LINE_WIDTH_THICK) => LINE_WIDTH_THICK,
        _ => LINE_WIDTH_THIN,
    }
}

fn clamp_percentage(value: f64) -> f64 {
    value.clamp(0.0, 100.0)
}

fn clamp_percentage_of(value: &Value) -> f64 {
    clamp_percentage(php_float(value))
}

/// Whitespace squeezed, then cut to `length` characters.
fn limited(value: Option<&Value>, length: usize) -> String {
    let text = value.map(php_string).unwrap_or_default().squish();

    text.take(length).trim_end().to_string()
}

/// PHP's `(float)` cast: numbers as they are, the numeric start of a string, otherwise 0.
fn php_float(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or(0.0),
        Value::Bool(flag) => f64::from(u8::from(*flag)),
        Value::String(text) => leading_number(text),
        Value::Array(values) => f64::from(u8::from(!values.is_empty())),
        Value::Object(values) => f64::from(u8::from(!values.is_empty())),
        Value::Null => 0.0,
    }
}

/// PHP's `(int)` cast, which truncates toward zero.
fn php_int(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number.as_i64().unwrap_or_else(|| number.as_f64().unwrap_or(0.0) as i64),
        other => php_float(other) as i64,
    }
}

/// PHP's `(string)` cast for the scalars a browser sends.
fn php_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => match number.as_f64() {
            Some(float) if !number.is_i64() && !number.is_u64() && float.fract() == 0.0 => format!("{float:.0}"),
            _ => number.to_string(),
        },
        Value::Bool(true) => "1".to_string(),
        Value::Bool(false) | Value::Null => String::new(),
        Value::Array(_) | Value::Object(_) => "Array".to_string(),
    }
}

fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(values) => !values.is_empty(),
        Value::Object(values) => !values.is_empty(),
    }
}

/// PHP's `is_numeric`: a number, or a string that is one, surrounding whitespace allowed.
fn is_numeric(value: &Value) -> bool {
    match value {
        Value::Number(_) => true,
        Value::String(text) => {
            let text = text.trim();

            !text.is_empty()
                && text
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'e' | b'E' | b'+' | b'-'))
                && text.parse::<f64>().is_ok()
        }
        _ => false,
    }
}

/// The longest numeric start of a string, as PHP reads `"12abc"` as 12.
fn leading_number(text: &str) -> f64 {
    let bytes = text.trim_start().as_bytes();
    let digits_from = |mut position: usize| {
        while bytes.get(position).is_some_and(u8::is_ascii_digit) {
            position += 1;
        }
        position
    };

    let mut end = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let whole_end = digits_from(end);
    let mut has_digits = whole_end > end;
    end = whole_end;

    if bytes.get(end) == Some(&b'.') {
        let fraction_end = digits_from(end + 1);
        has_digits |= fraction_end > end + 1;
        end = fraction_end;
    }

    if !has_digits {
        return 0.0;
    }

    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent_end = digits_from(end + 1 + sign);

        if exponent_end > end + 1 + sign {
            end = exponent_end;
        }
    }

    std::str::from_utf8(&bytes[..end])
        .ok()
        .and_then(|number| number.parse().ok())
        .unwrap_or(0.0)
}

/// A service's quantity as Brazilians write it: `1,5`.
pub fn quantity_label(service: &Value) -> String {
    quantity(service).to_string().replace('.', ",")
}

/// The unit agreeing with its quantity: `1 unidade`, `10 unidades`, `2 ml`.
/// Units are free text, so anything but a single known word shape stays as typed.
pub fn unit_label(service: &Value) -> String {
    let unit = service["unit"].as_str().unwrap_or_default();

    if quantity(service) < 2.0 || unit.chars().count() <= 2 || !unit.chars().all(char::is_alphabetic) {
        return unit.to_owned();
    }

    if ["são", "ção", "ião"].iter().any(|ending| unit.ends_with(ending)) {
        return unit.replace("ão", "ões");
    }

    if unit.ends_with(['a', 'e', 'o']) {
        return format!("{unit}s");
    }

    unit.to_owned()
}

fn quantity(service: &Value) -> f64 {
    service["quantity"].as_f64().unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        LEGACY_IMAGE_ID, default_label_position, legacy_image, normalize, quantity_label, total, unit_label,
        valid_hex_color,
    };

    #[test]
    fn a_legacy_raster_is_wrapped_as_the_one_image_object() {
        let src = "data:image/png;base64,iVBORw0KGgo=";

        assert_eq!(
            normalize(&[legacy_image(src)]),
            vec![json!({ "id": LEGACY_IMAGE_ID, "type": "image", "src": src })]
        );
    }

    #[test]
    fn a_service_marker_is_priced_and_gets_a_label_position() {
        let markers = normalize(&[json!({
            "id": "pin_1", "x": 45.0, "y": 30.0, "label": "  Botox   frontal ", "unit": "unidade",
            "quantity": 20, "unit_price": 2800, "phase": 9,
        })]);

        assert_eq!(
            markers,
            vec![json!({
                "id": "pin_1", "type": "service", "x": 45.0, "y": 30.0, "label_x": 57.0, "label_y": 40.0,
                "label": "Botox frontal", "unit": "unidade", "quantity": 20.0, "unit_price": 2800,
                "total": 56000, "phase": 4,
            })]
        );
        assert_eq!(total(&markers), 56000);
    }

    #[test]
    fn quantities_read_as_brazilian_portuguese() {
        for (quantity, unit, expected) in [
            (1.0, "unidade", "1 unidade"),
            (1.5, "unidade", "1,5 unidade"),
            (10.0, "unidade", "10 unidades"),
            (10.0, "unidades", "10 unidades"),
            (1.5, "ml", "1,5 ml"),
            (20.0, "U", "20 U"),
            (3.0, "sessão", "3 sessões"),
            (2.0, "região", "2 regiões"),
            (2.0, "ampola de 2 ml", "2 ampola de 2 ml"),
        ] {
            let service = json!({ "quantity": quantity, "unit": unit });

            assert_eq!(
                format!("{} {}", quantity_label(&service), unit_label(&service)),
                expected
            );
        }
    }

    #[test]
    fn labels_near_the_edges_flip_back_toward_the_centre() {
        assert_eq!(default_label_position(80.0, 90.0), (68.0, 80.0));
        assert_eq!(default_label_position(95.0, 5.0), (83.0, 15.0));
    }

    #[test]
    fn coordinates_are_clamped_and_strings_read_as_numbers() {
        let markers = normalize(&[json!({
            "type": "service", "x": -5, "y": "140", "label": "Fio", "quantity": "2.5", "unit_price": "1000.9",
        })]);

        assert_eq!(markers[0]["x"], json!(0.0));
        assert_eq!(markers[0]["y"], json!(100.0));
        assert_eq!(markers[0]["unit"], json!("unidade"));
        assert_eq!(markers[0]["total"], json!(2500));
        assert_eq!(markers[0]["id"], json!("marker_0"));
    }

    #[test]
    fn empty_markers_and_unknown_types_are_dropped() {
        let markers = normalize(&[
            json!({ "type": "service", "label": "   " }),
            json!({ "type": "text", "text": "" }),
            json!({ "type": "laser" }),
            json!("not an object"),
            json!({ "type": "line", "x1": 10, "y1": 10, "x2": 10, "y2": 10 }),
            json!({ "type": "ellipse", "x1": 10, "y1": 10, "x2": 30, "y2": 10 }),
            json!({ "type": "stroke", "points": [[1, 1], [1, 1]] }),
        ]);

        assert!(markers.is_empty());
    }

    #[test]
    fn drawings_keep_their_geometry_and_style() {
        let markers = normalize(&[
            json!({ "id": "a", "type": "arrow", "x1": 10, "y1": 20, "x2": 30, "y2": 40, "color": "#6f9f93", "width": 5 }),
            json!({ "id": "e", "type": "ellipse", "x1": 60, "y1": 70, "x2": 40, "y2": 50, "color": "red", "width": 3 }),
            json!({ "id": "s", "type": "stroke", "points": [[1, 1], [1, 1], [2, 3], [4, 5]] }),
            json!({ "id": "t", "type": "text", "x": 60, "y": 40, "text": "Avaliar simetria", "color": "#8F79A8" }),
        ]);

        assert_eq!(
            markers[0],
            json!({ "id": "a", "type": "arrow", "x1": 10.0, "y1": 20.0, "x2": 30.0, "y2": 40.0, "color": "#6F9F93", "width": 5 })
        );
        assert_eq!(
            markers[1],
            json!({ "id": "e", "type": "ellipse", "x1": 40.0, "y1": 50.0, "x2": 60.0, "y2": 70.0, "color": "#C18080", "width": 2 })
        );
        assert_eq!(markers[2]["points"], json!([[1.0, 1.0], [2.0, 3.0], [4.0, 5.0]]));
        assert_eq!(
            markers[3],
            json!({ "id": "t", "type": "text", "x": 60.0, "y": 40.0, "text": "Avaliar simetria", "color": "#8F79A8" })
        );
    }

    #[test]
    fn badges_and_the_whole_list_are_capped() {
        let badges: Vec<_> = (0..120).map(|_| json!({ "type": "badge", "x": 5, "y": 5 })).collect();
        let texts: Vec<_> = (0..250).map(|_| json!({ "type": "text", "text": "Nota" })).collect();

        let markers = normalize(&[badges, texts].concat());

        assert_eq!(markers.iter().filter(|marker| marker["type"] == "badge").count(), 99);
        assert_eq!(markers.len(), 300);
    }

    #[test]
    fn only_the_first_inline_image_is_kept() {
        let src = "data:image/png;base64,iVBORw0KGgo=";
        let markers = normalize(&[
            json!({ "type": "image", "src": "https://example.com/x.png" }),
            json!({ "type": "image", "src": src }),
            json!({ "type": "image", "src": src }),
        ]);

        assert_eq!(markers, vec![json!({ "id": "marker_1", "type": "image", "src": src })]);
    }

    #[test]
    fn colours_are_upper_case_hex_or_the_default_rose() {
        assert_eq!(valid_hex_color("#8f79a8"), "#8F79A8");
        assert_eq!(valid_hex_color("#8f79a"), "#C18080");
        assert_eq!(valid_hex_color("blue"), "#C18080");
    }
}
