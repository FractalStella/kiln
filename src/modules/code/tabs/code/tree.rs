use std::path::{Path, PathBuf};

/// How deep the file list goes; a link that leads back up would otherwise never end.
pub const DEPTH: usize = 32;

/// Build and editor folders that are hidden from the list besides what `util::files::not_source` names.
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
            // Hidden folders such as .github are part of the game and stay listed.
            let not_ours = !crate::util::files::hidden(&name) && crate::util::files::not_source(&name);
            if dir && (SKIP.contains(&name.as_str()) || not_ours) {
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

pub fn relative(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/code/tabs/code/tree/tests.rs"]
mod tests;
