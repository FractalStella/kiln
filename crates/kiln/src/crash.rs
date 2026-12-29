//! The report that Kiln writes when something in it breaks.
use crate::version::{VERSION, name};
use kiln_base::time::unix_now;
use std::backtrace::Backtrace;
use std::fs;
use std::path::{Path, PathBuf};

/// The folder for the reports, in `state/`.
pub const FOLDER: &str = "crashes";
/// Older reports are deleted.
const KEPT: usize = 20;

/// Writes a report each time something breaks, also when the rest of Kiln goes on. It stays on this computer. `state` is
/// None when there is no place for it; then only the terminal says it.
pub fn write_reports(state: Option<PathBuf>) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |why| {
        if let Some(state) = &state {
            let words = format!("{} {VERSION} on {}\n{why}\n\n{}", name(), std::env::consts::OS, Backtrace::force_capture());
            // Nothing more can be done when that fails.
            let _ = write(&state.join(FOLDER), &words);
        }
        before(why);
    }));
}

/// Writes one report in `folder`, and deletes the oldest ones.
pub fn write(folder: &Path, words: &str) -> std::io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let start = format!("crash-{}-", unix_now());
    let mut names: Vec<String> = fs::read_dir(folder)?.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    // Several can come in one second. Each is after the last one, so that the names are in the order of their time.
    let number = |name: &String| name.strip_prefix(&start)?.strip_suffix(".txt")?.parse::<u32>().ok();
    let next = names.iter().filter_map(number).max().map_or(0, |last| last + 1);
    names.push(format!("{start}{next:03}.txt"));
    let file = folder.join(&names[names.len() - 1]);
    fs::write(&file, words)?;
    names.sort();
    for old in &names[..names.len().saturating_sub(KEPT)] {
        let _ = fs::remove_file(folder.join(old));
    }
    Ok(file)
}
