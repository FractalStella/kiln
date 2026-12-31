//! Paint's small app-wide files (the tool order, Quick access): JSON in Kiln's data folder, read and written one way.

// Test runs get no data folder, so they never read or change the user's files.
fn path(name: &str) -> Option<std::path::PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join(name))
}

/// What file `name` holds, or the default when it is missing or cannot be read.
pub fn load<T: serde::de::DeserializeOwned + Default>(name: &str) -> T {
    path(name).and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Writes `value` to file `name`; a failure is shown as a warning that names `what` ("the tool order").
pub fn save<T: serde::Serialize>(name: &str, value: &T, what: &str) {
    let Some(path) = path(name) else { return };
    let told = format!("Could not save {what}");
    let warn = move |e: &dyn std::fmt::Display| crate::modules::notify(crate::modules::Level::Warn, format!("{told}: {e}"));
    match serde_json::to_vec_pretty(value) {
        Ok(bytes) => crate::ui::background::write(path, bytes, move |e| warn(&e)),
        Err(e) => warn(&e),
    }
}
