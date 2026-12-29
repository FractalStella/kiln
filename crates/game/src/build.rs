//! Builds the game with the engine: what players get.
//!
//! Every preset has its folder in `builds/` of the project. A build is made beside it and takes its place when it is
//! finished, so a build that fails leaves the last one as it was, and no old file ends up in a new one.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Error as IoError};
use std::path::{Path, PathBuf};

use kiln_base::files::{files_in, save_with};
use kiln_base::text::{keep_letters, slug};
use kiln_downloads::place::put_in_place;
use kiln_system::programs::{quiet_command, run};
use zip::write::SimpleFileOptions;

use crate::error::{Error, Result};
use crate::game::{Game, read, slashed};
use crate::text::Text;

/// The file of the engine with the export presets of a game.
pub const PRESETS: &str = "export_presets.cfg";
/// In every folder that Kiln builds into. It never replaces a folder without it, and never sends it to players.
pub const MARK: &str = ".kiln-build";
const MARK_TEXT: &str = "Kiln made this folder, and replaces all of it with each new build. Do not put your own files here.\n";

/// A way to build the game, for one platform.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    /// The engine's name for it, such as `Windows Desktop`.
    pub platform: String,
}

/// What to build.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Release,
    /// With the engine's help for finding mistakes.
    Debug,
    /// Only the files of the game, without the engine, as `.pck`.
    Pack,
    /// The same as a zip.
    PackZip,
}

impl Preset {
    /// The name of its folder in `builds/`.
    pub fn folder_name(&self) -> String {
        slug(&self.name, "-", "build")
    }

    /// The end of the name of what is built.
    fn ending(&self) -> &'static str {
        match self.platform.as_str() {
            "Windows Desktop" => ".exe",
            "Linux" | "Linux/X11" => ".x86_64",
            "macOS" => ".zip",
            "Android" => ".apk",
            _ => "",
        }
    }
}

impl Game<'_> {
    /// The export presets of the game.
    pub fn presets(&self) -> Result<Vec<Preset>> {
        let text: Text = read(&self.folder.join(PRESETS))?;
        let is_preset = |name: &str| name.strip_prefix("preset.").is_some_and(|number| number.bytes().all(|b| b.is_ascii_digit()));
        let presets = text.sections.iter().filter(|section| is_preset(&section.name));
        let read = |section: &crate::text::Section| {
            let value = |name| section.get(name).and_then(|value| value.text());
            Some(Preset { name: value("name")?, platform: value("platform").unwrap_or_default() })
        };
        Ok(presets.filter_map(read).collect())
    }

    /// Builds the game and gives the folder it is in. `engine` is the program. `finish` can still change what is in the
    /// folder before it takes the place of the last build. Each line that the engine writes goes to `log`.
    ///
    /// It does not check that the scripts can go to that platform: that belongs to their languages.
    pub fn build(
        &self,
        preset: &Preset,
        kind: Kind,
        engine: &Path,
        finish: impl FnOnce(&Path) -> Result<()>,
        mut log: impl FnMut(String),
    ) -> Result<PathBuf> {
        let target = self.place_for_build(preset);
        let builds = self.builds();
        fs::create_dir_all(&builds).map_err(Error::about(&builds))?;
        // Neither the engine nor git looks into it.
        for (name, text) in [(".gdignore", ""), (".gitignore", "*\n")] {
            let file = builds.join(name);
            if !file.exists() {
                fs::write(&file, text).map_err(Error::about(&file))?;
            }
        }
        // On the same disk, so that it can be moved. It is deleted when anything below fails.
        let new = tempfile::Builder::new().prefix(".new-").tempdir_in(&builds).map_err(Error::about(&builds))?;
        let folder = new.path().join(preset.folder_name());
        fs::create_dir(&folder).map_err(Error::about(&folder))?;
        fs::write(folder.join(MARK), MARK_TEXT).map_err(Error::about(&folder))?;
        let (option, name) = self.what_to_ask(preset, kind);
        let made = folder.join(name);
        log(format!("Building {}", preset.name));
        // The engine takes a path that is not whole as one in the game.
        let made = std::path::absolute(&made).map_err(Error::about(&made))?;
        let mut command = quiet_command(engine);
        command.args(["--headless", "--path"]).arg(&self.folder).args([option, &preset.name]).arg(&made);
        run(&mut command, &mut log)?;
        if !made.is_file() {
            return Err(Error::Failed("The engine finished but made no file. Check that the export templates are installed".into()));
        }
        finish(&folder)?;
        // The last build waits in Kiln's own folder, which is deleted at the end: a name beside it could be the user's.
        let last = new.path().join("last build");
        let refused = |why| Error::Failed(format!("{} cannot be replaced ({why}). Is the game still running?", target.display()));
        if target.exists() {
            put_in_place(&target, &last).map_err(refused)?;
        }
        if let Err(why) = put_in_place(&folder, &target) {
            if last.exists() && put_in_place(&last, &target).is_err() {
                // It stays where it is, instead of being deleted.
                let _ = new.keep();
            }
            return Err(refused(why));
        }
        Ok(target)
    }

    /// The folder of the last build with this preset. None when there is none.
    pub fn last_build(&self, preset: &Preset) -> Option<PathBuf> {
        Some(self.place_for_build(preset)).filter(|folder| folder.join(MARK).is_file())
    }

    /// The folder with all the builds.
    fn builds(&self) -> PathBuf {
        self.project.folder.join("builds")
    }

    /// The folder for a preset. When there is one with that name that Kiln did not make, it gets another name.
    fn place_for_build(&self, preset: &Preset) -> PathBuf {
        let name = preset.folder_name();
        let is_free = |folder: &PathBuf| {
            folder.join(MARK).is_file() || !folder.exists() || fs::read_dir(folder).is_ok_and(|mut files| files.next().is_none())
        };
        let names = [name.clone(), format!("{name}-kiln")].into_iter().chain((2..).map(|n| format!("{name}-kiln-{n}")));
        let mut folders = names.map(|name| self.builds().join(name));
        folders.find(is_free).expect("the names never end")
    }

    /// What the engine is asked to do, and the name of the file it makes.
    fn what_to_ask(&self, preset: &Preset, kind: Kind) -> (&'static str, String) {
        let is_plain = |c: char| c.is_alphanumeric() || "._-".contains(c);
        let named = keep_letters(&self.name(), "_", is_plain);
        let name = if named.trim_matches(['_', '.']).is_empty() { "game".into() } else { named };
        let program = if preset.platform == "Web" { "index.html".into() } else { format!("{name}{}", preset.ending()) };
        match kind {
            Kind::Release => ("--export-release", program),
            Kind::Debug => ("--export-debug", program),
            Kind::Pack => ("--export-pack", format!("{name}.pck")),
            Kind::PackZip => ("--export-pack", format!("{name}.zip")),
        }
    }
}

/// Puts a build in a zip to share. When it fails, there is no zip, and an older one stays. Each file goes to `log`.
pub fn zip_build(build: &Path, zip: &Path, mut log: impl FnMut(String)) -> Result<()> {
    let is_mark = |file: &Path| file.parent() == Some(build) && file.file_name() == Some(OsStr::new(MARK));
    let files = files_in(build, |_| false, |file| !is_mark(file) && file != zip);
    let fill = |out: &mut File| {
        let mut writer = zip::ZipWriter::new(out);
        for file in &files {
            let name = slashed(file.strip_prefix(build).map_err(IoError::other)?);
            let mut from = File::open(file)?;
            let about = from.metadata()?;
            let options = SimpleFileOptions::default().large_file(about.len() > u64::from(u32::MAX));
            // Without its permissions a game for Linux does not start after unpacking.
            #[cfg(unix)]
            let options = options.unix_permissions(std::os::unix::fs::PermissionsExt::mode(&about.permissions()));
            writer.start_file(&*name, options)?;
            io::copy(&mut from, &mut writer)?;
            log(name);
        }
        writer.finish()?;
        Ok(())
    };
    save_with(zip, fill).map_err(Error::about(zip))
}
