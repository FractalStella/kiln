//! A picture named by text: a web link, a `file://` or plain path, a `data:image/` link, or an `<img src>` in HTML.
//! Pasted into Ref, or dropped on Kiln's window from a browser (`platform::drops`, QA-0135).

#[derive(Debug, PartialEq)]
pub enum Link {
    Web(String),
    File(std::path::PathBuf),
    Data(String),
}

pub fn picture_link(text: &str) -> Option<Link> {
    let mut t = text.trim();
    if t.contains("<img")
        && let Some(at) = t.find("<img")
        && let Some(src) = t[at..].split_once("src=\"").and_then(|x| x.1.split_once('"'))
    {
        t = src.0;
    }
    let first = t.lines().find(|l| !l.trim().is_empty() && !l.starts_with('#'))?.trim();
    // Explorer's "Copy as path" puts the path in quotes.
    let first = first.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(first);
    if first.starts_with("data:image/") {
        return first.split_once("base64,").map(|x| Link::Data(x.1.to_string()));
    }
    if first.starts_with("http://") || first.starts_with("https://") {
        return (!first.contains(char::is_whitespace)).then(|| Link::Web(first.replace("&amp;", "&")));
    }
    let path = if first.starts_with("file://") { super::uri::to_path(first)? } else { std::path::PathBuf::from(first) };
    (path.is_absolute() && path.is_file()).then_some(Link::File(path))
}

/// The bytes behind a web link, at most 40 MB, within a minute.
pub fn fetch(url: &str) -> anyhow::Result<Vec<u8>> {
    ureq::get(url)
        .config()
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .build()
        .header("User-Agent", "Mozilla/5.0 Kiln")
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(40 << 20).read_to_vec())
        .map_err(|e| anyhow::anyhow!("Could not fetch that link: {e}"))
}

#[cfg(test)]
#[path = "../../tests/unit/util/picture_link/tests.rs"]
mod tests;
