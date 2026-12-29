//! A project to save into, and the screen the controls are tested on.
#![allow(dead_code, unused_imports)]
#[path = "../../../controls/tests/common/mod.rs"]
mod controls;
pub use controls::*;

use std::fs;
use std::time::{Duration, Instant};

use egui_kittest::Harness;
use kiln_project::project::Project;
use tempfile::TempDir;

pub fn project() -> (TempDir, Project) {
    let at = tempfile::tempdir().unwrap();
    fs::create_dir(at.path().join("Moss")).unwrap();
    let project = Project::create(&at.path().join("Moss"), "Moss").unwrap();
    (at, project)
}

/// Draws until `is_so`, for what another thread does.
pub fn until<S>(harness: &mut Harness<'_, S>, is_so: impl Fn(&S) -> bool) {
    let since = Instant::now();
    while !is_so(harness.state()) {
        assert!(since.elapsed() < Duration::from_secs(20), "it never came");
        std::thread::sleep(Duration::from_millis(2));
        harness.step();
    }
}
