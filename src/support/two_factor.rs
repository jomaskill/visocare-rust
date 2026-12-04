//! TOTP two-factor authentication, stored the way Laravel Fortify stores it.
//!
//! The PHP app writes `users.two_factor_secret` and
//! `users.two_factor_recovery_codes` with `Crypt::encrypt`, which serializes
//! the value with PHP's `serialize()` before encrypting it. Production rows
//! therefore decrypt to `s:16:"…";`, and anything written here must keep that
//! shape so the Livewire app can still read it while both run side by side.

use hmac::{Hmac, KeyInit, Mac};
use laravel::cache;
use laravel::crypt;
use laravel::prelude::*;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use qrcode::QrCode;
use qrcode::render::svg;
use sha1::Sha1;

use crate::models::User;

const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Google2FA's defaults, which Fortify uses unchanged: a 16-character secret,
/// six digits, 30-second periods and one period of drift either way.
const SECRET_LENGTH: usize = 16;
const DIGITS: usize = 6;
const PERIOD: i64 = 30;
const WINDOW: i64 = 1;

const RECOVERY_CODE_COUNT: usize = 8;

/// How long a password confirmation unlocks two-factor management, as
/// Laravel's `auth.password_timeout` default.
const PASSWORD_TIMEOUT_SECONDS: i64 = 10_800;

pub const PASSWORD_CONFIRMED_AT: &str = "auth.password_confirmed_at";

/// PHP's `rawurlencode`, which leaves only letters, digits and `-_.~` alone.
const RAW_URL_ENCODE: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'~');

/// Fortify only challenges a login once the setup was confirmed with a code.
pub fn is_enabled(user: &User) -> bool {
    user.two_factor_secret.is_some() && user.two_factor_confirmed_at.is_some()
}

pub fn password_recently_confirmed(session: &Session) -> bool {
    let confirmed_at: i64 = session.get(PASSWORD_CONFIRMED_AT).unwrap_or(0);

    now_seconds() - confirmed_at <= PASSWORD_TIMEOUT_SECONDS
}

pub fn confirm_password(session: &Session) {
    session.put(PASSWORD_CONFIRMED_AT, now_seconds());
}

pub fn generate_secret() -> String {
    let mut bytes = [0u8; SECRET_LENGTH];
    getrandom::fill(&mut bytes).expect("the operating system provides random bytes");

    bytes
        .iter()
        .map(|byte| char::from(BASE32_ALPHABET[usize::from(byte % 32)]))
        .collect()
}

/// Fortify's `Str::random(10).'-'.Str::random(10)`, eight times over.
pub fn generate_recovery_codes() -> Vec<String> {
    (0..RECOVERY_CODE_COUNT).map(|_| generate_recovery_code()).collect()
}

fn generate_recovery_code() -> String {
    format!("{}-{}", laravel::str::random(10), laravel::str::random(10))
}

pub fn encrypt_secret(secret: &str) -> laravel::Result<String> {
    crypt::encrypt_string(&php_serialize(secret))
}

pub fn encrypt_recovery_codes(codes: &[String]) -> laravel::Result<String> {
    crypt::encrypt_string(&php_serialize(&serde_json::to_string(codes)?))
}

pub fn secret(user: &User) -> laravel::Result<Option<String>> {
    user.two_factor_secret.as_deref().map(decrypt_serialized).transpose()
}

pub fn recovery_codes(user: &User) -> laravel::Result<Vec<String>> {
    match user.two_factor_recovery_codes.as_deref() {
        Some(encrypted) => Ok(serde_json::from_str(&decrypt_serialized(encrypted)?)?),
        None => Ok(Vec::new()),
    }
}

/// The code that was used, if `candidate` is one of the user's recovery codes.
pub fn matching_recovery_code(user: &User, candidate: &str) -> laravel::Result<Option<String>> {
    Ok(recovery_codes(user)?
        .into_iter()
        .find(|code| constant_time_eq(code.as_bytes(), candidate.as_bytes())))
}

/// Swaps a used recovery code for a fresh one, as Fortify's `replaceRecoveryCode` does.
pub fn replace_recovery_code(user: &User, used: &str) -> laravel::Result<String> {
    let codes: Vec<String> = recovery_codes(user)?
        .into_iter()
        .map(|code| if code == used { generate_recovery_code() } else { code })
        .collect();

    encrypt_recovery_codes(&codes)
}

/// Checks a TOTP code, refusing one that was already accepted in its window,
/// as Fortify's provider does with `verifyKeyNewer`.
pub async fn verify(user: &User, secret: &str, code: &str) -> laravel::Result<bool> {
    let code = code.trim();

    if code.len() != DIGITS || !code.bytes().all(|byte| byte.is_ascii_digit()) {
        return Ok(false);
    }

    let Some(key) = base32_decode(secret) else {
        return Ok(false);
    };

    let cache_key = format!("two-factor-codes:{}:{code}", user.id);
    let last_used: Option<i64> = cache::get(&cache_key).await?;

    let current = now_seconds() / PERIOD;
    let first = match last_used {
        Some(last_used) => (current - WINDOW).max(last_used + 1),
        None => current - WINDOW,
    };

    let Some(counter) =
        (first..=current + WINDOW).find(|&counter| constant_time_eq(totp(&key, counter).as_bytes(), code.as_bytes()))
    else {
        return Ok(false);
    };

    cache::put(&cache_key, counter, (WINDOW * 60).seconds()).await?;

    Ok(true)
}

/// The code an authenticator app shows for `secret` at the given unix time.
pub fn code_at(secret: &str, unix_seconds: i64) -> Option<String> {
    Some(totp(&base32_decode(secret)?, unix_seconds / PERIOD))
}

pub fn current_code(secret: &str) -> Option<String> {
    code_at(secret, now_seconds())
}

/// Google2FA's `getQRCodeUrl`, the `otpauth://` URL authenticator apps scan.
pub fn qr_code_url(issuer: &str, holder: &str, secret: &str) -> String {
    let issuer = utf8_percent_encode(issuer, RAW_URL_ENCODE).to_string();
    let holder = utf8_percent_encode(holder, RAW_URL_ENCODE);

    format!(
        "otpauth://totp/{issuer}:{holder}?secret={secret}&issuer={issuer}&algorithm=SHA1&digits={DIGITS}&period={PERIOD}"
    )
}

/// The QR code as an inline SVG, in the colours Fortify draws it with.
pub fn qr_code_svg(url: &str) -> laravel::Result<String> {
    let code = QrCode::new(url.as_bytes())?;

    let image = code
        .render::<svg::Color>()
        .min_dimensions(192, 192)
        .quiet_zone(false)
        .dark_color(svg::Color("#2d3748"))
        .light_color(svg::Color("#ffffff"))
        .build();

    Ok(image
        .find("<svg")
        .map_or(image.clone(), |start| image[start..].to_owned()))
}

fn totp(key: &[u8], counter: i64) -> String {
    let mut mac = Hmac::<Sha1>::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(&counter.to_be_bytes());
    let hash = mac.finalize().into_bytes();

    let offset = usize::from(hash[hash.len() - 1] & 0x0f);
    let binary = u32::from_be_bytes([
        hash[offset] & 0x7f,
        hash[offset + 1],
        hash[offset + 2],
        hash[offset + 3],
    ]);

    format!("{:0width$}", binary % 10u32.pow(DIGITS as u32), width = DIGITS)
}

fn base32_decode(secret: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(secret.len() * 5 / 8);
    let mut buffer: u32 = 0;
    let mut bits = 0;

    for character in secret.trim_end_matches('=').bytes() {
        let value = BASE32_ALPHABET
            .iter()
            .position(|&letter| letter == character.to_ascii_uppercase())?;

        buffer = (buffer << 5) | value as u32;
        bits += 5;

        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }

    (!bytes.is_empty()).then_some(bytes)
}

fn decrypt_serialized(encrypted: &str) -> laravel::Result<String> {
    let serialized = crypt::decrypt_string(encrypted)?;

    php_unserialize(&serialized)
        .ok_or_else(|| laravel::Error::msg("a two-factor column holds a value that isn't a serialized PHP string"))
}

/// PHP's `serialize()` of a string: `s:<byte length>:"<value>";`.
fn php_serialize(value: &str) -> String {
    format!("s:{}:\"{value}\";", value.len())
}

fn php_unserialize(serialized: &str) -> Option<String> {
    let rest = serialized.strip_prefix("s:")?;
    let (length, rest) = rest.split_once(':')?;
    let length: usize = length.parse().ok()?;
    let rest = rest.strip_prefix('"')?;

    let value = rest.get(..length)?;

    (rest.get(length..)? == "\";").then(|| value.to_owned())
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0, |difference, (a, b)| difference | (a ^ b))
            == 0
}

fn now_seconds() -> i64 {
    laravel::now().timestamp().as_second()
}

#[cfg(test)]
mod tests {
    use laravel::crypt::{Cipher, Encrypter};

    use super::*;

    // RFC 6238, appendix B: the SHA-1 seed "12345678901234567890", whose
    // eight-digit codes end in these six digits.
    const RFC_SECRET: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    #[test]
    fn codes_match_the_rfc_test_vectors() {
        assert_eq!(code_at(RFC_SECRET, 59).as_deref(), Some("287082"));
        assert_eq!(code_at(RFC_SECRET, 1_111_111_109).as_deref(), Some("081804"));
        assert_eq!(code_at(RFC_SECRET, 1_234_567_890).as_deref(), Some("005924"));
        assert_eq!(code_at(RFC_SECRET, 2_000_000_000).as_deref(), Some("279037"));
    }

    #[test]
    fn strings_round_trip_through_php_serialization() {
        assert_eq!(php_serialize("JBSWY3DPEHPK3PXP"), r#"s:16:"JBSWY3DPEHPK3PXP";"#);
        assert_eq!(
            php_unserialize(r#"s:16:"JBSWY3DPEHPK3PXP";"#).as_deref(),
            Some("JBSWY3DPEHPK3PXP")
        );
        assert_eq!(php_unserialize(r#"s:9:"["a","b"]";"#).as_deref(), Some(r#"["a","b"]"#));
        assert_eq!(php_unserialize("JBSWY3DPEHPK3PXP"), None);
        assert_eq!(php_unserialize(r#"s:3:"ab";"#), None);
    }

    /// Written by the PHP app's own `Illuminate\Encryption\Encrypter::encrypt`
    /// under a 32-byte key of `k`s, as Fortify stores the two columns.
    #[test]
    fn values_encrypted_by_laravel_php_decrypt_here() {
        let encrypter = Encrypter::new("k".repeat(32), Cipher::Aes256Cbc).unwrap();

        let secret = "eyJpdiI6Inp2a3lqZTNjUG41c3NtMjB1dXYrWnc9PSIsInZhbHVlIjoiMWQ5ODVvcXg5V2Z1YzBJZXl2U2FpYmc0RWoySVlaZ1FyVmdlSTlESDJObz0iLCJtYWMiOiI5OWYwNWJlMmNiOWFjYzEwNjA4YTMyM2I5MjdmZGY3ZmJlOWU1YzRhMmRiZWVmNWE0MmZkMWQzNGYxZWIwNzM2IiwidGFnIjoiIn0=";
        let codes = "eyJpdiI6IitMS2t1ZlNCZlJXbHhnemMrMDQzVkE9PSIsInZhbHVlIjoiNXJYNFJzTWxMUFNwaktxYTFnY3dwb0RIdlUxcGs3Zjl5UXVyUUtqT2ZuUUhiY1JyL3ZJT1ZpTnpMV1REL2xEajVuZ3RxMnl5Yjh1YllRSDF0cE5zSlE9PSIsIm1hYyI6IjIwN2MzNThhNGZmMzAxZDFkMWFmMDM1ZjhiZjU4ODlmNzNhMDE0MDRhOGI5OTJhNGJjYTI0MGJiOGFjZmI2YjYiLCJ0YWciOiIifQ==";

        let secret = php_unserialize(&encrypter.decrypt_string(secret).unwrap());
        let codes = php_unserialize(&encrypter.decrypt_string(codes).unwrap());

        assert_eq!(secret.as_deref(), Some("JBSWY3DPEHPK3PXP"));
        assert_eq!(
            codes.as_deref(),
            Some(r#"["abcdefghij-klmnopqrst","ABCDEFGHIJ-KLMNOPQRST"]"#)
        );
    }

    #[test]
    fn secrets_are_sixteen_base32_characters() {
        let secret = generate_secret();

        assert_eq!(secret.len(), 16);
        assert!(secret.bytes().all(|byte| BASE32_ALPHABET.contains(&byte)));
        assert_eq!(base32_decode(&secret).map(|key| key.len()), Some(10));
    }

    #[test]
    fn the_qr_code_url_matches_google2fa() {
        assert_eq!(
            qr_code_url("VisoCare", "dra@exemplo.com", "JBSWY3DPEHPK3PXP"),
            "otpauth://totp/VisoCare:dra%40exemplo.com?secret=JBSWY3DPEHPK3PXP&issuer=VisoCare&algorithm=SHA1&digits=6&period=30"
        );
    }

    /// Google2FA's `oathTotp` gives these for the same secret and periods.
    #[test]
    fn codes_match_google2fa() {
        assert_eq!(code_at("JBSWY3DPEHPK3PXP", 0).as_deref(), Some("282760"));
        assert_eq!(code_at("JBSWY3DPEHPK3PXP", 1_234_567_890).as_deref(), Some("742275"));
    }
}
