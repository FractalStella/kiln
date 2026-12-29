//! The engine's ids of files, such as `uid://b7k...`: a scene can point at another file by its id.

use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use kiln_base::files::has_ext;

/// The engine's text for the number of a file.
pub fn id_text(number: u64) -> String {
    const DIGITS: &[u8] = b"abcdefghijklmnopqrstuvwxy012345678";
    let mut left = number & (u64::MAX >> 1);
    let mut text = vec![];
    loop {
        text.push(DIGITS[(left % DIGITS.len() as u64) as usize] as char);
        left /= DIGITS.len() as u64;
        if left == 0 {
            return format!("uid://{}", text.into_iter().rev().collect::<String>());
        }
    }
}

/// Tells whether a file has its id in its own first line. For the others the engine writes it in a file beside them.
pub fn has_own_id(file: &Path) -> bool {
    has_ext(file, &["tscn", "tres"])
}

/// The id in the first line of a scene or resource. Reads only that line.
pub fn id_of_file(file: &Path) -> Option<String> {
    let mut first = String::new();
    BufReader::new(File::open(file).ok()?).read_line(&mut first).ok()?;
    own_id(first.as_bytes()).map(str::to_string)
}

/// The id in the first line of the bytes of a scene or resource.
pub(crate) fn own_id(bytes: &[u8]) -> Option<&str> {
    let line = first_line(bytes)?;
    let from = line.find(" uid=\"")? + 6;
    line[from..].split_once('"').map(|(id, _)| id)
}

/// The first id in a text, such as an `.import` file.
pub(crate) fn id_in(text: &str) -> Option<&str> {
    let id = &text[text.find("uid://")?..];
    Some(&id[..id.find(|c: char| c == '"' || c.is_whitespace()).unwrap_or(id.len())])
}

/// The bytes of a scene or resource without the id in the first line, to compare what is in two of them.
pub(crate) fn without_id(bytes: &[u8]) -> Vec<u8> {
    let Some(written) = own_id(bytes).map(|id| format!(" uid=\"{id}\"")) else { return bytes.into() };
    let at = first_line(bytes).and_then(|line| line.find(&written)).unwrap_or_default();
    [&bytes[..at], &bytes[at + written.len()..]].concat()
}

/// The bytes of a scene or resource with this id in the first line. Anything else stays as it is.
pub(crate) fn with_id(bytes: &[u8], id: &str) -> Vec<u8> {
    let plain = without_id(bytes);
    let Some(close) = first_line(&plain).and_then(|line| line.rfind(']')) else { return plain };
    [&plain[..close], format!(" uid=\"{id}\"").as_bytes(), &plain[close..]].concat()
}

/// The first line of a scene or resource. None for the bytes of anything else.
fn first_line(bytes: &[u8]) -> Option<&str> {
    let line = bytes.split(|b| *b == b'\n').next()?;
    std::str::from_utf8(line).ok().filter(|line| line.starts_with("[gd_"))
}

/// The file that has this id in the engine's own list, which it writes when it imports. Only the engine can read a scene
/// that is saved as bytes, so for those the list is the only way.
pub(crate) fn listed_by_engine(game: &Path, id: &str) -> Option<PathBuf> {
    let bytes = fs::read(game.join(".godot/uid_cache.bin")).ok()?;
    let mut rest = bytes.get(4..)?;
    let mut found = None;
    // The number, the length of the path, then the path. New places are added at the end, so the last one counts.
    while let Some((number, after)) = rest.split_first_chunk::<8>()
        && let Some((length, after)) = after.split_first_chunk::<4>()
        && let Some((path, after)) = after.split_at_checked(u32::from_le_bytes(*length) as usize)
    {
        rest = after;
        if id_text(u64::from_le_bytes(*number)) == id {
            found = std::str::from_utf8(path).ok().and_then(|path| path.strip_prefix("res://")).map(|path| game.join(path));
        }
    }
    found.filter(|file| file.is_file())
}
