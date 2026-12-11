//! Kiln's game packages: every folder in godot/addons/ with a kiln_plugin.json (the Kit's
//! plugins, the Level entities, Scenes, Dialogue, the 3D player). Installed into a game as
//! addons/<dir>/; each works on its own in Godot (docs/architecture.md, "Kiln's Godot").

/// One package, from its kiln_plugin.json (the table is made by build/packages.rs).
pub struct Package {
    /// Short id used by `requires` and `Module::kit`, e.g. "save", "entities".
    pub id: &'static str,
    /// Folder name, in godot/addons/ and in the game's addons/: "kiln_save".
    pub dir: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Ids of the packages it needs.
    pub requires: &'static [&'static str],
    /// False until the package has been through the rework ("reworked" in kiln_plugin.json); Forge marks it.
    pub reworked: bool,
    /// (autoload name, script file) when it registers an autoload.
    pub autoload: Option<(&'static str, &'static str)>,
    pub manifest: &'static str,
    /// (path inside the package folder, text), manifest excluded.
    pub files: &'static [(&'static str, &'static str)],
}

include!(concat!(env!("OUT_DIR"), "/packages.rs"));

pub fn package(id: &str) -> Option<&'static Package> {
    PACKAGES.iter().find(|p| p.id == id)
}

impl Package {
    /// res:// path of one of its files.
    pub fn res(&self, file: &str) -> String {
        format!("res://addons/{}/{file}", self.dir)
    }

    /// Its files and manifest as (path from the game's root, bytes), each path starting with `prefix`.
    pub fn game_files(&self, prefix: &str) -> Vec<(String, Vec<u8>)> {
        let mut out: Vec<(String, Vec<u8>)> =
            self.files.iter().map(|(n, t)| (format!("{prefix}addons/{}/{n}", self.dir), t.as_bytes().to_vec())).collect();
        out.push((format!("{prefix}addons/{}/kiln_plugin.json", self.dir), self.manifest.as_bytes().to_vec()));
        out
    }
}

/// The package holding a file (e.g. "npc.gd"), and that file's res:// path.
pub fn file_res(file: &str) -> Option<(&'static Package, String)> {
    PACKAGES.iter().find(|p| p.files.iter().any(|(n, _)| *n == file)).map(|p| (p, p.res(file)))
}

/// The package files to write with a game export, as `auto_export` files at the game's root.
pub fn forge_files(id: &str) -> Vec<crate::auto_export::ForgeFile> {
    package(id).map_or_else(Vec::new, |p| p.game_files("").into_iter().map(|(n, b)| crate::auto_export::ForgeFile::new("", n, b)).collect())
}

#[cfg(test)]
#[path = "../../tests/unit/project/packages/tests.rs"]
mod tests;
