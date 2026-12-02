use std::path::{Path, PathBuf};

pub const SKIP: &[&str] = &[".git", ".godot", ".import", "bin", "obj", "target", "node_modules", ".vs", ".idea", ".kiln", "__pycache__"];

#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub dir: bool,
    pub children: Vec<Entry>,
}

pub fn scan(root: &Path, depth: usize) -> Vec<Entry> {
    let Ok(read) = std::fs::read_dir(root) else { return Vec::new() };
    let mut out: Vec<Entry> = read
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let path = e.path();
            let dir = path.is_dir();
            if dir && SKIP.contains(&name.as_str()) {
                return None;
            }
            let children = if dir && depth > 0 { scan(&path, depth - 1) } else { Vec::new() };
            Some(Entry { path, name, dir, children })
        })
        .collect();
    out.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

pub fn files(entries: &[Entry], out: &mut Vec<PathBuf>) {
    for e in entries {
        if e.dir {
            files(&e.children, out);
        } else {
            out.push(e.path.clone());
        }
    }
}

pub fn fuzzy(query: &str, text: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let text_l: Vec<char> = text.to_lowercase().chars().collect();
    let mut score: i32 = 0;
    let mut at: usize = 0;
    let mut last: Option<usize> = None;
    for q in query.to_lowercase().chars().filter(|c| !c.is_whitespace()) {
        let found = (at..text_l.len()).find(|&i| text_l[i] == q)?;
        score += if last.is_some_and(|l| l + 1 == found) { 3 } else { 1 };
        if found == 0 || matches!(text_l.get(found.wrapping_sub(1)), Some('/' | '\\' | '_' | '-' | '.' | ' ')) {
            score += 2;
        }
        last = Some(found);
        at = found + 1;
    }
    Some(score * 100 - text_l.len() as i32)
}

pub fn relative(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/code/tree_tests.rs"]
mod tests;
