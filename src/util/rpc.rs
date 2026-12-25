//! The message framing that language servers and debuggers share: a `Content-Length` header, an empty line, then JSON.

use serde_json::Value;
use std::io::{BufRead, Write};

pub fn frame(v: &Value) -> Vec<u8> {
    let body = v.to_string();
    let mut out = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
    out.extend_from_slice(body.as_bytes());
    out
}

pub fn send<W: Write>(w: &mut W, v: &Value) -> std::io::Result<()> {
    w.write_all(&frame(v))?;
    w.flush()
}

/// The next message, or None when the other side is gone or sent something that is not a message.
pub fn read<R: BufRead>(r: &mut R) -> Option<Value> {
    let mut len: usize = 0;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let text = line.trim();
        if text.is_empty() {
            if len > 0 {
                break;
            }
            continue;
        }
        if let Some(v) = text.to_ascii_lowercase().strip_prefix("content-length:") {
            len = v.trim().parse().ok()?;
        }
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}
