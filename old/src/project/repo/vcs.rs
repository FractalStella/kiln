//! What is left of Kiln's git jobs; the rest is in `crates/git/`, `crates/merge/` and `crates/sharing/`. The names of the two
//! versions go with the interface, the templates with the screen that makes a project.
use anyhow::{Context, Result};
use std::path::Path;

/// What one of the two versions of a clashing file is called.
pub struct Version {
    pub button: &'static str,
    /// In git's conflict markers.
    mark: &'static str,
    /// In the name of its copy in the rescue folder.
    copy: &'static str,
}

/// The names of git's "ours" and "theirs". Where stored changes clash, "ours" is the newer commit and "theirs" the
/// stored work, so there "mine" would name the wrong one.
pub fn versions(merging: bool) -> [Version; 2] {
    if merging {
        [Version { button: "Keep mine", mark: "yours", copy: "mine" }, Version { button: "Use theirs", mark: "theirs", copy: "theirs" }]
    } else {
        [
            Version { button: "Keep the newer version", mark: "newer", copy: "newer" },
            Version { button: "Use the stored version", mark: "stored", copy: "stored" },
        ]
    }
}

pub const GITIGNORES: &[(&str, &str)] = &[
    ("Godot", ".godot/\n*.translation\n.import/\nexport.cfg\nexport_presets.cfg\n.mono/\ndata_*/\nbuilds/\n"),
    ("Rust", "/target\n**/*.rs.bk\n"),
    ("Python", "__pycache__/\n*.py[cod]\n.venv/\nvenv/\n.env\ndist/\n*.egg-info/\n"),
    ("Node", "node_modules/\ndist/\n.env\n*.log\n"),
    ("Unity", "[Ll]ibrary/\n[Tt]emp/\n[Oo]bj/\n[Bb]uild/\n[Ll]ogs/\n.vs/\n*.csproj\n*.sln\n"),
    ("Web", "node_modules/\ndist/\n.cache/\n.env\n"),
];
pub const LICENSES: &[(&str, &str)] = &[
    (
        "MIT",
        "MIT License\n\nCopyright (c) {year} {name}\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.\n",
    ),
    (
        "CC0-1.0",
        "CC0 1.0 Universal\n\nCopyright (c) {year} {name} dedicates this work to the public domain worldwide, to the extent permitted by law. See https://creativecommons.org/publicdomain/zero/1.0/legalcode for the full text.\n",
    ),
    (
        "Proprietary",
        "Copyright (c) {year} {name}. All rights reserved.\n\nNo part of this project may be copied, modified or distributed without written permission from the copyright holder.\n",
    ),
];
pub fn add_ignore_and_license(p: &Path, ignore: Option<&str>, license: Option<&str>, owner: &str) -> Result<()> {
    if let Some(i) = ignore {
        let t = GITIGNORES.iter().find(|g| g.0 == i).context("Unknown .gitignore template")?.1;
        let f = p.join(".gitignore");
        let old = match std::fs::read_to_string(&f) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            read => read.context("Nothing was changed: .gitignore could not be read")?,
        };
        let mut out = old.clone();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        for l in t.lines() {
            if !old.lines().any(|x| x == l) {
                out.push_str(l);
                out.push('\n');
            }
        }
        crate::util::files::save_file(f, out)?;
    }
    if let Some(l) = license {
        let t = LICENSES.iter().find(|g| g.0 == l).context("Unknown licence")?.1;
        let year = 1970 + std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 31_556_952;
        crate::util::files::save_file(p.join("LICENSE"), t.replace("{year}", &year.to_string()).replace("{name}", owner))?;
    }
    Ok(())
}
