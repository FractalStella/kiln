//! Programs that Kiln downloads. Each version has a folder of its own, `<name>/<version>`, so a new one never touches
//! the one in use.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use kiln_system::programs::{end_with_children, quiet_command};
use walkdir::WalkDir;

use crate::get::{Error, Progress, Result, Source, get};
use crate::place::put_in_place;
use crate::unpack::unpack;

/// The file that marks a folder as Kiln's. Without it, a folder in the place that the user chose is theirs, and never
/// used or deleted.
const MARK: &str = ".kiln-download";
/// How long a program may take to tell its version. The first start is slow while a virus scanner looks at it.
const PATIENCE: Duration = Duration::from_secs(120);
/// How long between two looks at it.
const LOOK: Duration = Duration::from_millis(50);
/// The start of the name of a folder where a download is prepared.
const WORK: &str = ".work-";
/// A folder like that which is older was left by a Kiln that was stopped.
const LEFT_BEHIND: Duration = Duration::from_secs(24 * 3600);

/// One version of a program that Kiln can download.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    pub version: String,
    pub source: Source,
    /// The program, in the archive.
    pub program: String,
    /// Big files in the archive that Kiln never uses.
    pub unused: Vec<String>,
    /// What makes the program tell its version and end, to see that it works on this computer. None when it cannot.
    pub trial: Option<String>,
}

/// A version of a program that is on the disk.
#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub version: String,
    /// The space it takes, in bytes.
    pub size: u64,
}

/// git without its manual pages, for Windows. It holds Windows' own logins and SSH. GPL-2.0, a program of its own.
pub fn git() -> Option<Tool> {
    let version = "2.56.1.2";
    let url = format!("https://github.com/git-for-windows/git/releases/download/v2.56.1.windows.2/MinGit-{version}-64-bit.zip");
    cfg!(windows).then(|| Tool {
        name: "git".into(),
        version: version.into(),
        source: Source { url, sha256: Some("e9a9cad9be796c049d2bf709aadb728d85615011675b8e0c67548bda66f30d28".into()), most: 200 << 20 },
        program: "cmd/git.exe".into(),
        unused: vec![],
        trial: Some("--version".into()),
    })
}

/// ffmpeg, for videos, on Windows. This build can write MP4 with x264, which makes it GPL, a program of its own. Its
/// makers keep only the last build of each month.
pub fn ffmpeg() -> Option<Tool> {
    let folder = "ffmpeg-n9.1-7-gb19b76de55-win64-gpl-9.1";
    let url = format!("https://github.com/BtbN/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45/{folder}.zip");
    cfg!(windows).then(|| Tool {
        name: "ffmpeg".into(),
        version: "9.1-7".into(),
        source: Source { url, sha256: Some("9eed0a1d7afe36f2ecb44c03104a545c62ef87cc017f7d862ea18bffe0204a14".into()), most: 1 << 30 },
        program: format!("{folder}/bin/ffmpeg.exe"),
        unused: vec![format!("{folder}/bin/ffplay.exe")],
        trial: Some("-version".into()),
    })
}

/// butler, which puts games on itch.io.
pub fn butler() -> Tool {
    let version = "15.32.0";
    let (system, program, sha256) = if cfg!(windows) {
        ("windows-amd64", "butler.exe", "5902c488b86bb3518ca00bf4e706d7687f229e3f0f28653cd943348ea9ec8878")
    } else {
        ("linux-amd64", "butler", "2335971394ef6596f95ded0833e85ee28755e13761716ef4c91d6b11f69162f5")
    };
    let url = format!("https://broth.itch.zone/butler/{system}/{version}/archive/default");
    Tool {
        name: "butler".into(),
        version: version.into(),
        source: Source { url, sha256: Some(sha256.into()), most: 200 << 20 },
        program: program.into(),
        unused: vec![],
        trial: Some("-V".into()),
    }
}

/// steamcmd, which puts games on Steam. Valve offers only the newest, without a checksum, and it updates itself: that is
/// what it would do on a trial.
pub fn steamcmd() -> Tool {
    let (file, program) = if cfg!(windows) { ("steamcmd.zip", "steamcmd.exe") } else { ("steamcmd_linux.tar.gz", "steamcmd.sh") };
    Tool {
        name: "steamcmd".into(),
        version: "newest".into(),
        source: Source { url: format!("https://steamcdn-a.akamaihd.net/client/installer/{file}"), sha256: None, most: 60 << 20 },
        program: program.into(),
        unused: vec![],
        trial: None,
    }
}

/// The Blender that Kiln offers.
pub const BLENDER: &str = "5.2.5";

/// The Blender that Kiln offers, whose checksum is known here.
pub fn blender() -> Tool {
    let sha256 = if cfg!(windows) {
        "1fad54a676c3bb08fdcb5a2ae1eaaf02f8c492af02bd5ca292bcdbb28b6bb29a"
    } else {
        "6a93f1316ea794dec3027129fbc05f48b368184be25a8f993dd0301a6020a204"
    };
    blender_with(BLENDER, sha256.into())
}

/// Another version of Blender, such as "5.1.0", that a project asks for. Its checksum comes from Blender's own site.
pub fn blender_version(version: &str) -> Result<Tool> {
    // It comes from a project's file, and becomes a part of an address and of a path.
    let numbers: Vec<&str> = version.split('.').collect();
    if numbers.len() != 3 || !numbers.iter().all(|n| !n.is_empty() && n.len() < 4 && n.bytes().all(|b| b.is_ascii_digit())) {
        return Err(Error::Failed(format!("“{version}” is not a version of Blender")));
    }
    if version == BLENDER {
        return Ok(blender());
    }
    let mut tool = blender_with(version, String::new());
    let (folder, file) = tool.source.url.rsplit_once('/').unwrap_or_default();
    let work = tempfile::tempdir()?;
    let list = work.path().join("list");
    let source = Source { url: format!("{folder}/blender-{version}.sha256"), sha256: None, most: 1 << 20 };
    get(&source, &list, &Progress::default())?;
    let sha256 = checksum(&fs::read_to_string(&list)?, file);
    tool.source.sha256 = Some(sha256.ok_or_else(|| Error::Failed(format!("Blender {version} is not made for this computer")))?);
    Ok(tool)
}

/// Finds the checksum of a file in a list with lines like "6a93f1…  blender-5.2.5-linux-x64.tar.xz".
pub fn checksum(list: &str, file: &str) -> Option<String> {
    let mut lines = list.lines().filter_map(|line| line.split_once(char::is_whitespace));
    lines.find(|(_, name)| name.trim().trim_start_matches('*') == file).map(|(sha256, _)| sha256.to_string())
}

/// Describes a version of Blender.
fn blender_with(version: &str, sha256: String) -> Tool {
    let (system, ending, program) = if cfg!(windows) { ("windows-x64", "zip", "blender.exe") } else { ("linux-x64", "tar.xz", "blender") };
    let line = version.rsplit_once('.').map_or(version, |(line, _)| line);
    let folder = format!("blender-{version}-{system}");
    Tool {
        name: "blender".into(),
        version: version.into(),
        source: Source {
            url: format!("https://download.blender.org/release/Blender{line}/{folder}.{ending}"),
            sha256: Some(sha256),
            most: 2 << 30,
        },
        program: format!("{folder}/{program}"),
        unused: vec![],
        trial: Some("--version".into()),
    }
}

impl Tool {
    /// The program, when this version is on the disk. `tools` is the folder for all tools, or the one that the user chose
    /// for this one.
    pub fn installed(&self, tools: &Path) -> Option<PathBuf> {
        let folder = self.folder(tools);
        Some(folder.join(&self.program)).filter(|program| folder.join(MARK).is_file() && program.is_file())
    }

    /// Downloads this version, unless it is there, tries it, and gives the program. Other versions stay as they are, and
    /// one that does not work leaves nothing behind.
    pub fn install(&self, tools: &Path, progress: &Progress) -> Result<PathBuf> {
        if let Some(program) = self.installed(tools) {
            return Ok(program);
        }
        let home = tools.join(&self.name);
        fs::create_dir_all(&home)?;
        sweep(&home);
        let work = tempfile::Builder::new().prefix(WORK).tempdir_in(&home)?;
        let (archive, new) = (work.path().join("archive"), work.path().join("new"));
        get(&self.source, &archive, progress)?;
        progress.unpack();
        unpack(&archive, &new, progress)?;
        for file in &self.unused {
            let _ = fs::remove_file(new.join(file));
        }
        let program = new.join(&self.program);
        if !program.is_file() {
            return Err(Error::Failed(format!("{} is not in its download", self.name)));
        }
        if let Some(argument) = &self.trial
            && !works(&program, argument, progress)?
        {
            return Err(Error::Failed(format!("{} {} does not start on this computer, so it was not kept", self.name, self.version)));
        }
        fs::write(new.join(MARK), "Kiln downloaded this folder, and may delete it.\n")?;
        // Another Kiln can have been faster.
        if self.installed(tools).is_none() {
            let folder = self.folder(tools);
            if folder.exists() && !folder.join(MARK).is_file() {
                return Err(Error::Failed(format!("{} is not Kiln's folder, so it was left alone", folder.display())));
            }
            put_in_place(&new, &folder)?;
        }
        Ok(self.folder(tools).join(&self.program))
    }

    /// Deletes the other versions, once this one is here. `keep` are those that the user or a project keeps. One that is
    /// running stays until the next time.
    pub fn delete_others(&self, tools: &Path, keep: &[String]) {
        if self.installed(tools).is_none() {
            return;
        }
        for other in installed(tools, &self.name) {
            if other.version != self.version && !keep.contains(&other.version) {
                let _ = delete(tools, &self.name, &other.version);
            }
        }
    }

    fn folder(&self, tools: &Path) -> PathBuf {
        tools.join(&self.name).join(&self.version)
    }
}

/// Lists the versions of a program that Kiln downloaded, for a window that shows them. It counts their files, which takes
/// a moment.
pub fn installed(tools: &Path, name: &str) -> Vec<Installed> {
    let Ok(folders) = fs::read_dir(tools.join(name)) else { return vec![] };
    let folders = folders.flatten().filter(|folder| folder.path().join(MARK).is_file());
    let mut found: Vec<Installed> = folders
        .filter_map(|folder| {
            let version = folder.file_name().into_string().ok().filter(|name| !name.starts_with('.'))?;
            let files = WalkDir::new(folder.path()).into_iter().flatten().filter(|file| file.file_type().is_file());
            Some(Installed { version, size: files.filter_map(|file| file.metadata().ok()).map(|file| file.len()).sum() })
        })
        .collect();
    found.sort_by(|a, b| a.version.cmp(&b.version));
    found
}

/// Deletes a version of a program that Kiln downloaded. All of it goes, or on an error none: Windows lets nobody delete
/// one that is running.
pub fn delete(tools: &Path, name: &str, version: &str) -> Result<()> {
    let home = tools.join(name);
    if !installed(tools, name).iter().any(|found| found.version == version) {
        return Err(Error::Failed(format!("{name} {version} is not a download of Kiln's")));
    }
    // What is left of it when something still holds a file goes with the next `sweep`.
    let work = tempfile::Builder::new().prefix(WORK).tempdir_in(&home)?;
    fs::rename(home.join(version), work.path().join("old"))?;
    Ok(())
}

/// Starts a program to see that it works here.
fn works(program: &Path, argument: &str, progress: &Progress) -> Result<bool> {
    let mut command = quiet_command(program);
    command.arg(argument).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let start = Instant::now();
    let mut running = loop {
        match command.spawn() {
            Ok(running) => break running,
            // Linux: a program that Kiln starts at this moment can hold on to the new file for an instant.
            Err(e) if e.kind() == ErrorKind::ExecutableFileBusy && start.elapsed() < PATIENCE => thread::sleep(LOOK),
            Err(_) => return Ok(false),
        }
    };
    loop {
        if let Some(status) = running.try_wait()? {
            return Ok(status.success());
        }
        if progress.check().is_err() || start.elapsed() > PATIENCE {
            end_with_children(&mut running);
            let _ = running.wait();
            return progress.check().map(|()| false);
        }
        thread::sleep(LOOK);
    }
}

/// Deletes what a Kiln that was stopped left behind.
fn sweep(home: &Path) {
    for folder in fs::read_dir(home).into_iter().flatten().flatten() {
        let ours = folder.file_name().to_string_lossy().starts_with(WORK);
        let made = folder.metadata().and_then(|folder| folder.modified()).unwrap_or(SystemTime::now());
        if ours && made.elapsed().is_ok_and(|age| age > LEFT_BEHIND) {
            let _ = fs::remove_dir_all(folder.path());
        }
    }
}
