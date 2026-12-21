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
    if let Err(e) = write(name, value) {
        crate::modules::notify(crate::modules::Level::Warn, format!("Could not save {what}: {e:#}"));
    }
}

fn write<T: serde::Serialize>(name: &str, value: &T) -> anyhow::Result<()> {
    use anyhow::Context;
    let Some(path) = path(name) else { return Ok(()) };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(value).context("writing JSON")?;
    crate::util::files::save_file(&path, bytes).with_context(|| format!("saving {}", path.display()))
}
