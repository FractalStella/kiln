//! Tests of the list of Kiln's versions.

mod common;

use common::serve;
use kiln_downloads::get::Error;
use kiln_updates::list::{Release, newer, read};
use semver::Version;

/// A list as it is on the site.
const LIST: &str = r#"{"versions": [
    {"version": "0.33.0-beta.2", "date": "2026-12-20", "notes": "Two", "files": {}},
    {"version": "0.33.0-beta.10", "date": "2026-12-28", "notes": "Ten", "files": {
        "kiln-linux-x86_64": {"url": "https://example.com/kiln", "sha256": "ab", "size": 12},
        "engine": {"url": "https://example.com/engine", "sha256": "cd", "size": 34, "version": "7f"},
        "scripts": {"url": "https://example.com/scripts", "sha256": "ef", "size": 5}}},
    {"version": "0.32.1", "date": "2026-12-10", "notes": "Fixes", "files": {}, "more": "from a later Kiln"},
    {"version": "0.32.0", "date": "2026-12-01", "notes": "", "files": {}}]}"#;

fn list(text: &str) -> Result<Vec<Release>, Error> {
    read(&serve(text.into()))
}

#[test]
fn the_newest_version_comes_first() {
    let versions = |own: &str, betas: bool| -> Vec<String> {
        let newer = newer(list(LIST).unwrap(), &Version::parse(own).unwrap(), betas);
        newer.iter().map(|release| release.version.to_string()).collect()
    };
    assert_eq!(versions("0.32.0", false), ["0.32.1"]);
    assert_eq!(versions("0.32.0", true), ["0.33.0-beta.10", "0.33.0-beta.2", "0.32.1"]);
    assert_eq!(versions("0.33.0-beta.9", true), ["0.33.0-beta.10"], "ten comes after nine");
    assert_eq!(versions("0.33.0-beta.9", false), [""; 0], "a finished version that is older is not offered");
    assert_eq!(versions("0.33.0", true), [""; 0], "a version comes after its betas");
}

#[test]
fn a_version_tells_where_its_files_are() {
    let release = list(LIST).unwrap().remove(1);
    let source = release.source("kiln-linux-x86_64").unwrap();
    assert_eq!((source.url.as_str(), source.sha256.as_deref(), source.most), ("https://example.com/kiln", Some("ab"), 13));
    let (engine, scripts) = (release.tool("engine", "engine", "kiln-godot"), release.tool("scripts", "scripts", "a.py"));
    assert_eq!(engine.unwrap().version, "7f", "the engine did not change with this Kiln");
    assert_eq!(scripts.unwrap().version, "0.33.0-beta.10");
    assert_eq!(release.source("kiln-mac"), Err(Error::Failed("Kiln 0.33.0-beta.10 has no kiln-mac".into())));
}

#[test]
fn a_list_that_cannot_be_read_is_never_up_to_date() {
    let without_checksum = LIST.replace(r#""sha256": "ab", "#, "");
    for wrong in ["<html>Sign in to the hotel's network</html>", "{}", &without_checksum] {
        assert!(matches!(list(wrong), Err(Error::Failed(why)) if why.starts_with("The list of versions cannot be read")), "{wrong}");
    }
    assert!(matches!(read("http://127.0.0.1:1/"), Err(Error::Failed(why)) if why.starts_with("Could not look")));
}
