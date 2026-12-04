//! A stable fingerprint of the data a document was built from.
//!
//! The professional signs a contract whose figures the clinic can still edit
//! afterwards. Hashing the form data when the signature is applied, and again
//! before the document is finalised, is what makes such an edit detectable.
//!
//! Rows written by the PHP app hold hashes of
//! `json_encode(ksort_recursive($data), JSON_UNESCAPED_UNICODE |
//! JSON_UNESCAPED_SLASHES)`, so this reproduces that encoding byte for byte:
//! PHP's key ordering, its list detection, its string escaping and its float
//! formatting.

use std::cmp::Ordering;

use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};

/// The hash of `data`'s canonical form. `null` hashes like an empty payload.
pub fn of(data: &Value) -> String {
    hex::encode(Sha256::digest(canonical(data)))
}

/// Hashes an opaque string exactly as given, such as a stored signature image,
/// where JSON-encoding would change the value actually hashed.
pub fn of_raw(value: &str) -> String {
    hex::encode(Sha256::digest(value))
}

/// The JSON the hash is taken over.
pub fn canonical(data: &Value) -> String {
    let mut json = String::new();

    match data {
        Value::Null => json.push_str("[]"),
        data => encode(data, &mut json),
    }

    json
}

fn encode(value: &Value, json: &mut String) {
    match value {
        Value::Null => json.push_str("null"),
        Value::Bool(value) => json.push_str(if *value { "true" } else { "false" }),
        Value::Number(number) => encode_number(number, json),
        Value::String(string) => encode_string(string, json),
        Value::Array(items) => encode_list(items.iter(), json),
        Value::Object(map) => encode_map(map, json),
    }
}

/// A PHP array keyed `0..n` in order is a list; anything else is an object.
/// JSON object keys that look like integers become integer keys in PHP, so
/// `{"1": "b", "0": "a"}` sorts into the list `["a","b"]`.
fn encode_map(map: &Map<String, Value>, json: &mut String) {
    let mut entries: Vec<(Key, &Value)> = map.iter().map(|(key, value)| (Key::new(key), value)).collect();

    entries.sort_by(|(a, _), (b, _)| a.compare(b));

    let is_list = entries
        .iter()
        .enumerate()
        .all(|(index, (key, _))| key.integer == Some(index as i64));

    if is_list {
        return encode_list(entries.iter().map(|(_, value)| *value), json);
    }

    json.push('{');

    for (index, (key, value)) in entries.iter().enumerate() {
        if index > 0 {
            json.push(',');
        }

        encode_string(key.text, json);
        json.push(':');
        encode(value, json);
    }

    json.push('}');
}

fn encode_list<'a>(items: impl Iterator<Item = &'a Value>, json: &mut String) {
    json.push('[');

    for (index, item) in items.enumerate() {
        if index > 0 {
            json.push(',');
        }

        encode(item, json);
    }

    json.push(']');
}

/// `JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES`: multibyte characters and
/// `/` stay as they are, but U+2028 and U+2029 are still escaped because the
/// flags leave out `JSON_UNESCAPED_LINE_TERMINATORS`.
fn encode_string(string: &str, json: &mut String) {
    json.push('"');

    for character in string.chars() {
        match character {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            '\u{08}' => json.push_str("\\b"),
            '\u{0c}' => json.push_str("\\f"),
            '\n' => json.push_str("\\n"),
            '\r' => json.push_str("\\r"),
            '\t' => json.push_str("\\t"),
            '\u{2028}' => json.push_str("\\u2028"),
            '\u{2029}' => json.push_str("\\u2029"),
            character if character < '\u{20}' => json.push_str(&format!("\\u{:04x}", character as u32)),
            character => json.push(character),
        }
    }

    json.push('"');
}

fn encode_number(number: &Number, json: &mut String) {
    if let Some(integer) = number.as_i64() {
        json.push_str(&integer.to_string());
    } else if let Some(float) = number.as_f64() {
        json.push_str(&php_float(float));
    }
}

/// PHP's `serialize_precision = -1` rendering: the shortest round-trip digits,
/// with no `.0` on whole numbers, and exponent notation once the decimal point
/// sits more than 17 places right or 4 places left of the first digit.
fn php_float(float: f64) -> String {
    if float == 0.0 {
        return if float.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }

    // `{:e}` gives the shortest round-trip digits, as `1.2345e17`.
    let scientific = format!("{:e}", float.abs());
    let (mantissa, exponent) = scientific.split_once('e').expect("scientific notation");
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let exponent: i32 = exponent.parse().expect("integer exponent");
    let point = exponent + 1;
    let sign = if float < 0.0 { "-" } else { "" };

    if !(-3..=17).contains(&point) {
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { "0" } else { rest };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };

        return format!("{sign}{first}.{rest}e{exponent_sign}{}", exponent.abs());
    }

    let length = digits.len() as i32;

    if point <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
    } else if point >= length {
        format!("{sign}{digits}{}", "0".repeat((point - length) as usize))
    } else {
        let (whole, fraction) = digits.split_at(point as usize);

        format!("{sign}{whole}.{fraction}")
    }
}

/// An array key as PHP holds it: a decimal integer string becomes an integer.
struct Key<'a> {
    text: &'a str,
    integer: Option<i64>,
    numeric: Option<f64>,
}

impl<'a> Key<'a> {
    fn new(text: &'a str) -> Self {
        let integer = integer_key(text);

        Self {
            text,
            integer,
            numeric: integer.map(|integer| integer as f64).or_else(|| numeric_string(text)),
        }
    }

    /// `ksort`'s `SORT_REGULAR` order in PHP 8: two numeric keys compare as
    /// numbers, anything else compares byte by byte.
    fn compare(&self, other: &Self) -> Ordering {
        if let (Some(a), Some(b)) = (self.integer, other.integer) {
            return a.cmp(&b);
        }

        match (self.numeric, other.numeric) {
            (Some(a), Some(b)) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
            _ => self.text.as_bytes().cmp(other.text.as_bytes()),
        }
    }
}

/// The keys PHP turns into integers: canonical decimals within `i64`, so
/// `"7"` and `"-3"` but not `"07"`, `"-0"` or `" 7"`.
fn integer_key(text: &str) -> Option<i64> {
    let digits = text.strip_prefix('-').unwrap_or(text);

    let canonical = match digits.as_bytes() {
        [b'0'] => !text.starts_with('-'),
        [b'1'..=b'9', rest @ ..] => rest.iter().all(u8::is_ascii_digit),
        _ => false,
    };

    if canonical { text.parse().ok() } else { None }
}

/// PHP 8's numeric strings: optional surrounding whitespace, a sign, digits
/// with an optional fraction, and an optional exponent.
fn numeric_string(text: &str) -> Option<f64> {
    let trimmed = text.trim_matches([' ', '\t', '\n', '\r', '\u{0b}', '\u{0c}']);
    let unsigned = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(index) => (&unsigned[..index], Some(&unsigned[index + 1..])),
        None => (unsigned, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));

    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let valid_mantissa = digits(whole) && digits(fraction) && !(whole.is_empty() && fraction.is_empty());
    let valid_exponent = exponent.is_none_or(|exponent| {
        let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);

        !exponent.is_empty() && digits(exponent)
    });

    if valid_mantissa && valid_exponent {
        trimmed.parse().ok()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    // Every expected value below was produced by the PHP app's
    // `App\Support\Signatures\ContentHash` on PHP 8.5.

    #[test]
    fn null_and_empty_hash_alike() {
        let empty = "4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

        assert_eq!(canonical(&Value::Null), "[]");
        assert_eq!(of(&Value::Null), empty);
        assert_eq!(of(&json!({})), empty);
        assert_eq!(of(&json!([])), empty);
    }

    #[test]
    fn a_contract_hashes_as_php_hashed_it() {
        let contract = json!({
            "valor_total": "1.200,00",
            "procedimento": "Toxina botulínica",
            "parcelas": [
                { "vencimento": "2026-09-20", "valor": "400,00" },
                { "valor": "800,00", "vencimento": "2026-10-20" },
            ],
            "num_sessoes": "1 aplicação",
            "observacoes": null,
            "aceite": true,
            "quantidade": 3,
            "url": "https://x.com/a/b",
        });

        assert_eq!(
            canonical(&contract),
            r#"{"aceite":true,"num_sessoes":"1 aplicação","observacoes":null,"parcelas":[{"valor":"400,00","vencimento":"2026-09-20"},{"valor":"800,00","vencimento":"2026-10-20"}],"procedimento":"Toxina botulínica","quantidade":3,"url":"https://x.com/a/b","valor_total":"1.200,00"}"#
        );
        assert_eq!(
            of(&contract),
            "84afc17d750d7d7a8e311f3f1fb077f4c16fabfd90799072e76a96ad0c5c81a0"
        );
    }

    #[test]
    fn key_order_does_not_change_the_hash() {
        let one = json!({ "parcelas": [{ "valor": "400,00", "vencimento": "2026-09-20" }], "a": 1 });
        let other = json!({ "a": 1, "parcelas": [{ "vencimento": "2026-09-20", "valor": "400,00" }] });

        assert_eq!(of(&one), of(&other));
        assert_ne!(
            of(&json!({ "valor_total": "1.200,00" })),
            of(&json!({ "valor_total": "1.300,00" }))
        );
    }

    #[test]
    fn keys_sort_the_way_ksort_sorts_them() {
        let data = json!({
            "b": 1, "10": "ten", "9": "nine", "a": 2, "A": 3, "1.5": "f", "": "e",
            "-3": "neg", "07": "zero7", " 8": "sp8",
        });

        assert_eq!(
            canonical(&data),
            r#"{"":"e","-3":"neg","1.5":"f","07":"zero7"," 8":"sp8","9":"nine","10":"ten","A":3,"a":2,"b":1}"#
        );
        assert_eq!(
            of(&data),
            "d7336d60828b9edd03385b4fa85b4cc45649d204b4f2fa6c9e04c246c96d1ffd"
        );
    }

    #[test]
    fn integer_keys_from_zero_encode_as_a_list() {
        assert_eq!(canonical(&json!({ "2": "c", "0": "a", "1": "b" })), r#"["a","b","c"]"#);
        assert_eq!(
            of(&json!({ "2": "c", "0": "a", "1": "b" })),
            "fa1844c2988ad15ab7b49e0ece09684500fad94df916859fb9a43ff85f5bb477"
        );
        assert_eq!(canonical(&json!({ "1": "a", "2": "b" })), r#"{"1":"a","2":"b"}"#);
        assert_eq!(
            of(&json!({ "1": "a", "2": "b" })),
            "a71fc868af5e004c2efbfdf16bb2b679c348f2e25065b30b06df846eb32074a5"
        );
    }

    #[test]
    fn empty_nested_arrays_stay_lists() {
        let data = json!({ "a": [], "b": { "x": {} } });

        assert_eq!(canonical(&data), r#"{"a":[],"b":{"x":[]}}"#);
        assert_eq!(
            of(&data),
            "101d1b305633470414e04d9c528656d2debf3f3cc0d0773b41fb84ab9f1708a5"
        );
    }

    #[test]
    fn strings_escape_as_php_escapes_them() {
        let data = json!({
            "s": "aspas \" barra \\ / nl \n tab \t cr \r bs \u{08} ff \u{0c} ctl \u{01} \u{1f} del \u{7f} ls \u{2028} ps \u{2029} emoji 😀",
        });

        assert_eq!(
            canonical(&data),
            "{\"s\":\"aspas \\\" barra \\\\ / nl \\n tab \\t cr \\r bs \\b ff \\f ctl \\u0001 \\u001f del \u{7f} ls \\u2028 ps \\u2029 emoji 😀\"}"
        );
        assert_eq!(
            of(&data),
            "8252ef0c806d38afa48ad34b2a8f4f9e763eccf1aa0a23803525df17796dd1f3"
        );
    }

    #[test]
    fn floats_print_as_php_prints_them() {
        let data = json!({
            "a": 1.0, "b": 0.1, "c": -2.5, "d": 1e25, "e": 0.00001,
            "f": 123_456_789_012_345_678.0, "g": 1.5e-7, "h": 100.0, "i": 0.0001,
            "j": 1e15, "k": 1e16, "l": 1e17, "m": -0.0, "n": 1.0e20, "o": 12345.678,
        });

        assert_eq!(
            canonical(&data),
            r#"{"a":1,"b":0.1,"c":-2.5,"d":1.0e+25,"e":1.0e-5,"f":1.2345678901234568e+17,"g":1.5e-7,"h":100,"i":0.0001,"j":1000000000000000,"k":10000000000000000,"l":1.0e+17,"m":-0,"n":1.0e+20,"o":12345.678}"#
        );
        assert_eq!(
            of(&data),
            "d6d45ee180e64afb0f37a0609877208d1169ead9f2cf3a6988d169ef272a5a00"
        );
    }

    #[test]
    fn raw_values_hash_without_encoding() {
        assert_eq!(
            of_raw("data:image/png;base64,YXNzaW5hdHVyYQ=="),
            "1d5539dc2b90a61f0e4e3eb3bd2f0fc58edd80bb617ee95ccfa50446d6c17bbf"
        );
        assert_eq!(
            of_raw(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
