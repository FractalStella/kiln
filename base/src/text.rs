//! Text: base64, XML and hex, matching and searching, sizes, plurals and names.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE};

/// The name to show for something its owner has not named yet.
pub fn or_untitled(name: &str) -> &str {
    if name.trim().is_empty() { "Untitled" } else { name }
}

/// Bytes as standard base64, padded.
pub fn b64(data: &[u8]) -> String {
    STANDARD.encode(data)
}

/// Reads base64, or None when it is damaged. It can be standard or URL-safe (glTF data URIs are either), padded or not;
/// line breaks and spaces are ignored.
pub fn unb64(s: &str) -> Option<Vec<u8>> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let pad = |e: &base64::engine::GeneralPurpose| e.decode(clean.trim_end_matches('='));
    STANDARD.decode(&clean).or_else(|_| URL_SAFE.decode(&clean)).or_else(|_| pad(&NO_PAD_STD)).or_else(|_| pad(&NO_PAD_URL)).ok()
}

/// Reads what it can of damaged base64: anything that is not base64 is skipped, and a cut-off end still decodes as far
/// as it goes.
pub fn unb64_lossy(s: &str) -> Vec<u8> {
    let mut kept: String = s.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '-' | '_')).collect();
    // One character alone cannot make a byte.
    if kept.len() % 4 == 1 {
        kept.pop();
    }
    if kept.contains(['-', '_']) { LENIENT_URL.decode(&kept) } else { LENIENT_STD.decode(&kept) }.unwrap_or_default()
}

const LENIENT: base64::engine::GeneralPurposeConfig = base64::engine::GeneralPurposeConfig::new()
    .with_decode_allow_trailing_bits(true)
    .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent);
const LENIENT_STD: base64::engine::GeneralPurpose = base64::engine::GeneralPurpose::new(&base64::alphabet::STANDARD, LENIENT);
const LENIENT_URL: base64::engine::GeneralPurpose = base64::engine::GeneralPurpose::new(&base64::alphabet::URL_SAFE, LENIENT);

const NO_PAD_STD: base64::engine::GeneralPurpose =
    base64::engine::GeneralPurpose::new(&base64::alphabet::STANDARD, base64::engine::general_purpose::NO_PAD);
const NO_PAD_URL: base64::engine::GeneralPurpose =
    base64::engine::GeneralPurpose::new(&base64::alphabet::URL_SAFE, base64::engine::general_purpose::NO_PAD);

/// Makes text safe between XML or HTML tags.
pub fn xml_text(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Makes text safe between tags and inside a double-quoted attribute.
pub fn xml_attr(t: &str) -> String {
    xml_text(t).replace('"', "&quot;")
}

/// Bytes as lower-case hex, two digits each.
pub fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 of some bytes as lower-case hex, for download checks and for telling whether something changed.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex_bytes(&Sha256::digest(bytes))
}

/// The reverse of `hex_bytes`, in either case; None when the text is not hex pairs.
pub fn unhex_bytes(text: &str) -> Option<Vec<u8>> {
    // `from_str_radix` alone would take a sign as a digit ("+f").
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()
}

/// Fuzzy search: every letter of the query must appear in order. Higher is better: letters next to each other,
/// letters starting a word, and letters in the file name (after the last '/') score more; shorter texts win ties.
pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let hay: Vec<char> = text.to_lowercase().chars().collect();
    let name_start = text.rfind('/').map_or(0, |i| text[..i].chars().count() + 1);
    let (mut score, mut at, mut last) = (0i32, 0usize, None::<usize>);
    for q in query.to_lowercase().chars().filter(|c| !c.is_whitespace()) {
        let found = (at..hay.len()).find(|&i| hay[i] == q)?;
        score += if last.is_some_and(|l| l + 1 == found) { 3 } else { 1 };
        if found == 0 || matches!(hay.get(found.wrapping_sub(1)), Some('/' | '\\' | '_' | '-' | '.' | ' ')) {
            score += 2;
        }
        if found >= name_start {
            score += 1;
        }
        last = Some(found);
        at = found + 1;
    }
    Some(score * 100 - hay.len() as i32)
}

/// Wildcards: `*` is any run of characters, `?` any one character. Case-sensitive; the whole text must match.
pub fn wildcard(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if pi < p.len() && (p[pi] == t[ti] || p[pi] == '?') {
            pi += 1;
            ti += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|c| *c == '*')
}

/// A byte count for people: "512 bytes", "3.4 KB", "33.2 MB", "1.5 GB".
pub fn size_text(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut size = bytes as f64 / 1024.0;
    let mut units = ["KB", "MB", "GB"].into_iter();
    let mut unit = units.next().unwrap_or_default();
    // Compared as it is shown: a byte under 1 MB is "1.0 MB", not "1024.0 KB".
    while (size * 10.0).round() >= 10240.0 {
        let Some(bigger) = units.next() else { break };
        size /= 1024.0;
        unit = bigger;
    }
    format!("{size:.1} {unit}")
}

/// The letters of `name` that `keep` takes, each run of others as one `gap`, none at the ends.
pub fn keep_letters(name: &str, gap: &str, keep: impl Fn(char) -> bool) -> String {
    name.split(|c: char| !keep(c)).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(gap)
}

/// `name` as a part of a file name that code refers to: small ASCII letters and digits, each run of anything else one
/// `gap`, none at the ends; `empty` when nothing is left.
pub fn slug(name: &str, gap: &str, empty: &str) -> String {
    let slug = keep_letters(name, gap, |c| c.is_ascii_alphanumeric()).to_ascii_lowercase();
    if slug.is_empty() { empty.into() } else { slug }
}

/// A title as the name of a file that people read: letters of any language, digits, spaces, `-` and `_` stay, anything
/// else becomes `_`; `empty` when nothing is left.
pub fn file_name(title: &str, empty: &str) -> String {
    let name = title.replace(|c: char| !c.is_alphanumeric() && !" -_".contains(c), "_");
    let name = name.trim();
    if name.is_empty() { empty.into() } else { name.into() }
}

/// What to do about a failed download or web request, from the raw error. The raw text belongs under "Details".
pub fn network_advice(raw: &str) -> &'static str {
    let raw = raw.to_ascii_lowercase();
    if raw.contains("certificate") || raw.contains("unknownissuer") {
        "The secure connection was refused. Check the computer's clock, proxy or antivirus, then try again."
    } else if ["proxy", "dns", "connect", "timed out", "timeout", "resolve", "network"].iter().any(|k| raw.contains(k)) {
        "Check the internet connection, then try again."
    } else {
        "Try again in a while."
    }
}

/// Right plurals: write "{n} layer(s)" or "{n} mesh(es)" and this keeps the ending unless the number before it is 1.
pub fn pl(mut text: String) -> String {
    for ending in ["es", "s"] {
        let mark = format!("({ending})");
        if !text.contains(&mark) {
            continue;
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(i) = rest.find(&mark) {
            let (head, tail) = rest.split_at(i);
            out.push_str(head);
            rest = &tail[mark.len()..];
            if !head.ends_with(|c: char| c.is_alphabetic()) {
                out.push_str(&mark);
                continue;
            }
            let number = out.split_whitespace().rev().take(4).find(|w| w.chars().any(|c| c.is_ascii_digit()));
            if number.is_none_or(|w| w.trim_matches(|c: char| !c.is_ascii_digit() && c != '.') != "1") {
                out.push_str(ending);
            }
        }
        out.push_str(rest);
        text = out;
    }
    text
}

/// A number as people read it: a value that rounds to zero has no minus sign ("-0.00" is "0.00").
pub fn no_minus_zero(number: String) -> String {
    match number.strip_prefix(['-', '−']) {
        Some(rest) if rest.chars().all(|c| matches!(c, '0' | '.' | ',')) => rest.to_string(),
        _ => number,
    }
}

/// The first of `name(from)`, `name(from + 1)`... that is not taken.
pub fn free_name(from: usize, name: impl Fn(usize) -> String, taken: impl Fn(&str) -> bool) -> String {
    (from..).map(name).find(|n| !taken(n)).unwrap_or_default()
}

/// `base`, or when it is taken the first free one of `base` + `gap` + 2, 3...
pub fn numbered_name(base: &str, gap: &str, taken: impl Fn(&str) -> bool) -> String {
    free_name(1, |n| if n == 1 { base.to_string() } else { format!("{base}{gap}{n}") }, taken)
}

/// The names in a list typed with commas between them.
pub fn names(typed: &str) -> Vec<String> {
    typed.split(',').map(str::trim).filter(|name| !name.is_empty()).map(String::from).collect()
}
