// Text encodings: base64, XML escaping, hex.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE};

pub fn b64(data: &[u8]) -> String {
    STANDARD.encode(data)
}

// Strict: standard or URL-safe base64 (glTF data URIs can be either); line breaks and spaces are ignored.
pub fn unb64(s: &str) -> Option<Vec<u8>> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let pad = |e: &base64::engine::GeneralPurpose| e.decode(clean.trim_end_matches('='));
    STANDARD.decode(&clean).or_else(|_| URL_SAFE.decode(&clean)).or_else(|_| pad(&NO_PAD_STD)).or_else(|_| pad(&NO_PAD_URL)).ok()
}

// Lenient: anything that is not base64 is skipped, and a bad input gives an empty result.
pub fn unb64_lossy(s: &str) -> Vec<u8> {
    let kept: String = s.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '-' | '_')).collect();
    unb64(&kept).unwrap_or_default()
}

const NO_PAD_STD: base64::engine::GeneralPurpose =
    base64::engine::GeneralPurpose::new(&base64::alphabet::STANDARD, base64::engine::general_purpose::NO_PAD);
const NO_PAD_URL: base64::engine::GeneralPurpose =
    base64::engine::GeneralPurpose::new(&base64::alphabet::URL_SAFE, base64::engine::general_purpose::NO_PAD);

pub fn xml_text(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn xml_attr(t: &str) -> String {
    xml_text(t).replace('"', "&quot;")
}

pub fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
