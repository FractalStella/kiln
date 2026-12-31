//! `file://` addresses and percent-encoding: what a browser, a language server and a glTF file write for a file.
use std::path::{Component, Path, PathBuf};

/// `%41` becomes `A`; a `%` that starts no hex pair stays. None when the bytes are not UTF-8 text.
pub fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(v) = text.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The path of a file that another one, in `folder`, names. A full path could be anything on this computer or another one,
/// so only what is named from `folder` on is taken.
pub fn beside(folder: &Path, name: &str) -> anyhow::Result<PathBuf> {
    let is_full = Path::new(name).components().any(|c| matches!(c, Component::Prefix(_) | Component::RootDir));
    anyhow::ensure!(!is_full, "{name}: not a file beside the model");
    Ok(folder.join(name))
}

/// The `file://` address of a full path. A Windows path gets its extra slash: `file:///C:/games/a.gd`.
pub fn of_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    let text = if cfg!(windows) { text.replace('\\', "/") } else { text.into_owned() };
    let mut out = String::from(if text.starts_with('/') { "file://" } else { "file:///" });
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~:".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The path behind a `file://` address; None for any other address.
pub fn to_path(uri: &str) -> Option<PathBuf> {
    let mut text = decode(uri.strip_prefix("file://")?)?;
    if cfg!(windows) && text.starts_with('/') && text.as_bytes().get(2) == Some(&b':') {
        text.remove(0);
    }
    Some(PathBuf::from(text))
}

#[cfg(test)]
#[path = "../../tests/unit/util/uri/tests.rs"]
mod tests;
