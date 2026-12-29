//! Which Kiln this is.
use semver::Version;

/// The version. A build for others gets it from KILN_VERSION, so that no file has to change for a beta.
pub const VERSION: &str = match option_env!("KILN_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

/// The version, to compare it.
pub fn version() -> Version {
    Version::parse(VERSION).unwrap_or(Version::new(0, 0, 0))
}

/// Whether it is not a finished version: a beta, or one that was built to work on Kiln.
pub fn is_beta() -> bool {
    !version().pre.is_empty()
}

/// Its name, on the window and in the system.
pub fn name() -> &'static str {
    if is_beta() { "Kiln Beta" } else { "Kiln" }
}
