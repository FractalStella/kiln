//! Which Kiln this is.
use semver::Version;

/// The version. A build for others gets it from KILN_VERSION, so that no file has to change for a beta.
pub const VERSION: &str = match option_env!("KILN_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

/// The version, to compare it.
pub fn version() -> Version {
    read(VERSION)
}

/// Reads a version. One that cannot be read counts as a beta: it must not touch what a finished Kiln keeps.
pub fn read(version: &str) -> Version {
    let unknown = || Version { pre: semver::Prerelease::new("unknown").unwrap_or_default(), ..Version::new(0, 0, 0) };
    Version::parse(version).unwrap_or_else(|_| unknown())
}

/// Whether it is not a finished version: a beta, or one that was built to work on Kiln.
pub fn is_beta() -> bool {
    !version().pre.is_empty()
}

/// Its name, on the window and in the system.
pub fn name() -> &'static str {
    if is_beta() { "Kiln Beta" } else { "Kiln" }
}
