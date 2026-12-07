// Text encodings: base64, XML escaping, hex.

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn b64_value(ch: u8) -> Option<u32> {
    Some(match ch {
        b'A'..=b'Z' => ch - b'A',
        b'a'..=b'z' => ch - b'a' + 26,
        b'0'..=b'9' => ch - b'0' + 52,
        b'+' | b'-' => 62,
        b'/' | b'_' => 63,
        _ => return None,
    } as u32)
}

// Decodes base64 (standard or URL-safe); padding and whitespace are skipped. With `strict`, any other character
// makes it fail; without, other characters are skipped.
fn unb64_with(s: &str, strict: bool) -> Option<Vec<u8>> {
    let (mut out, mut acc, mut bits) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for ch in s.bytes() {
        let Some(v) = b64_value(ch) else {
            if strict && !matches!(ch, b'=' | b'\r' | b'\n' | b' ') {
                return None;
            }
            continue;
        };
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

pub fn unb64(s: &str) -> Option<Vec<u8>> {
    unb64_with(s, true)
}

pub fn unb64_lossy(s: &str) -> Vec<u8> {
    unb64_with(s, false).unwrap_or_default()
}

pub fn xml_text(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn xml_attr(t: &str) -> String {
    xml_text(t).replace('"', "&quot;")
}

pub fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
