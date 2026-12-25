use super::dot_ember;
use anyhow::Context as _;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pack {
    Gz,
    Zip,
}

#[derive(Clone, Copy, Debug)]
pub struct Download {
    pub version: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub pack: Pack,
    pub binary: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub key: &'static str,
    pub language: &'static str,
    pub name: &'static str,
    pub exts: &'static [&'static str],
    pub programs: &'static [&'static str],
    pub args: &'static [&'static str],
    pub download: Option<Download>,
    pub install: &'static str,
    /// Checks the whole project: Kiln also shows its mistakes in files that are not open, unused code and hints.
    pub whole_project: bool,
}

const RUST_ANALYZER: Option<Download> = if cfg!(windows) {
    Some(Download {
        version: "2026-11-30",
        url: "https://github.com/rust-lang/rust-analyzer/releases/download/2026-11-30/rust-analyzer-x86_64-pc-windows-msvc.zip",
        sha256: "54c1103bd2e9fa94a9814aebd053f0dd9a80a3b260830e5333ce448cbfc18a61",
        pack: Pack::Zip,
        binary: "rust-analyzer.exe",
    })
} else if cfg!(target_arch = "aarch64") {
    Some(Download {
        version: "2026-11-30",
        url: "https://github.com/rust-lang/rust-analyzer/releases/download/2026-11-30/rust-analyzer-aarch64-unknown-linux-gnu.gz",
        sha256: "963b8bbe50952e433ac93d9158050605b6453953aa8ad729d1b6d2930f644fc7",
        pack: Pack::Gz,
        binary: "rust-analyzer",
    })
} else {
    Some(Download {
        version: "2026-11-30",
        url: "https://github.com/rust-lang/rust-analyzer/releases/download/2026-11-30/rust-analyzer-x86_64-unknown-linux-gnu.gz",
        sha256: "15adb90cfe2abc96b96806de31f644e3230cc47e632c3da9af1912d0f53f1ba7",
        pack: Pack::Gz,
        binary: "rust-analyzer",
    })
};

const CLANGD: Option<Download> = if cfg!(windows) {
    Some(Download {
        version: "23.1.0",
        url: "https://github.com/clangd/clangd/releases/download/23.1.0/clangd-windows-23.1.0.zip",
        sha256: "23412a240756a162e7b98a282f36aa2a23a88db5ce16a0cbc4fef7253768c810",
        pack: Pack::Zip,
        binary: "clangd.exe",
    })
} else if cfg!(target_arch = "x86_64") {
    Some(Download {
        version: "23.1.0",
        url: "https://github.com/clangd/clangd/releases/download/23.1.0/clangd-linux-23.1.0.zip",
        sha256: "e53b1a96196095faedb7642cf64964f7fb9ad4a0c1f00dd2c172a3d9dcbafdfd",
        pack: Pack::Zip,
        binary: "clangd",
    })
} else {
    None
};

pub const SPECS: &[Spec] = &[
    Spec {
        key: dot_ember::EXT,
        language: dot_ember::EXT,
        name: "Ember",
        exts: &[dot_ember::EXT],
        programs: &[],
        args: &[dot_ember::SERVER_FLAG],
        download: None,
        install: "",
        whole_project: true,
    },
    Spec {
        key: "rust",
        language: "rust",
        name: "Rust",
        exts: &["rs"],
        programs: &["rust-analyzer"],
        args: &[],
        download: RUST_ANALYZER,
        install: "",
        whole_project: false,
    },
    Spec {
        key: "cpp",
        language: "cpp",
        name: "C/C++",
        exts: &["c", "h", "cpp", "hpp", "cc", "cxx", "hh"],
        programs: &["clangd"],
        args: &["--background-index"],
        download: CLANGD,
        install: "",
        whole_project: false,
    },
    Spec {
        key: "python",
        language: "python",
        name: "Python",
        exts: &["py"],
        programs: &["basedpyright-langserver", "pyright-langserver", "pylsp"],
        args: &["--stdio"],
        download: None,
        install: "pip install basedpyright",
        whole_project: false,
    },
    Spec {
        key: "typescript",
        language: "typescript",
        name: "TypeScript",
        exts: &["ts", "tsx", "js", "jsx", "mjs"],
        programs: &["typescript-language-server"],
        args: &["--stdio"],
        download: None,
        install: "npm install -g typescript typescript-language-server",
        whole_project: false,
    },
    Spec {
        key: "go",
        language: "go",
        name: "Go",
        exts: &["go"],
        programs: &["gopls"],
        args: &[],
        download: None,
        install: "go install golang.org/x/tools/gopls@latest",
        whole_project: false,
    },
];

pub fn spec_for(path: &Path) -> Option<&'static Spec> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    SPECS.iter().find(|s| s.exts.contains(&ext.as_str()))
}

pub fn language_id(spec: &Spec, path: &Path) -> &'static str {
    match (spec.key, path.extension().and_then(|e| e.to_str()).unwrap_or("")) {
        ("cpp", "c" | "h") => "c",
        ("typescript", "js" | "mjs" | "jsx") => "javascript",
        ("typescript", "tsx") => "typescriptreact",
        _ => spec.language,
    }
}

pub fn own_dir(spec: &Spec) -> Option<PathBuf> {
    let base =
        std::env::var_os("KILN_SERVERS_DIR").map(PathBuf::from).or_else(|| crate::shell::data_dir(false).map(|d| d.join("servers")))?;
    Some(base.join(spec.key))
}

fn search(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    if depth == 0 {
        return None;
    }
    let hidden = |e: &std::fs::DirEntry| crate::util::files::hidden(&e.file_name().to_string_lossy());
    std::fs::read_dir(dir).ok()?.flatten().filter(|e| !hidden(e) && e.path().is_dir()).find_map(|e| search(&e.path(), name, depth - 1))
}

pub fn on_path(name: &str) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let endings: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat", ""] } else { &[""] };
    dirs.iter().flat_map(|d| endings.iter().map(move |e| d.join(format!("{name}{e}")))).find(|p| p.is_file())
}

/// How a downloaded server compares with the version Kiln asks for now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Version {
    Current,
    Older,
    /// From before each version had its own folder.
    Unknown,
}

/// The program Kiln downloaded into `dir`. Each version has its own folder; one from before that, or an older version, still
/// works until the new one is there.
fn downloaded(dir: &Path, dl: &Download) -> Option<(PathBuf, Version)> {
    let program = search(&dir.join(dl.version), dl.binary, 3).or_else(|| search(dir, dl.binary, 4))?;
    let folder = program.strip_prefix(dir).ok()?.parent()?.iter().next();
    let version = match folder.map(|f| f.to_string_lossy()) {
        None => Version::Unknown,
        // An archive can have a folder of its own that names the version ("clangd_23.1.0").
        Some(folder) if folder.contains(dl.version) => Version::Current,
        Some(_) => Version::Older,
    };
    Some((program, version))
}

fn own_copy(spec: &Spec) -> Option<(PathBuf, Version)> {
    own_dir(spec).zip(spec.download).and_then(|(dir, dl)| downloaded(&dir, &dl))
}

pub fn find(spec: &Spec) -> Option<PathBuf> {
    // Kiln itself is this one.
    if spec.key == dot_ember::EXT {
        return crate::update::own_exe();
    }
    own_copy(spec).map(|(program, _)| program).or_else(|| spec.programs.iter().find_map(|p| on_path(p)))
}

/// The version of the copy that Kiln downloaded, if there is one.
pub fn version(spec: &Spec) -> Option<Version> {
    own_copy(spec).map(|(_, version)| version)
}

static BUSY: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

pub fn installing(spec: &Spec) -> bool {
    BUSY.lock().is_ok_and(|b| b.contains(&spec.key))
}

pub fn install(spec: &'static Spec) -> anyhow::Result<PathBuf> {
    let dl = spec.download.context("No download for this language")?;
    let dir = own_dir(spec).context("No data folder")?;
    std::fs::create_dir_all(&dir)?;
    // Unpacked in a hidden folder and moved to its place when it is whole, so half a download is never found.
    let fresh = tempfile::Builder::new().prefix(".new-").tempdir_in(&dir)?;
    let archive = fresh.path().join(if dl.pack == Pack::Zip { "download.zip" } else { "download.gz" });
    crate::csharp::install::fetch(dl.url, &archive)?;
    let got = crate::csharp::install::file_digest::<sha2::Sha256>(&archive)?;
    if got != dl.sha256 {
        return Err(anyhow::anyhow!("The {} download did not match its checksum", spec.name));
    }
    match dl.pack {
        Pack::Zip => crate::csharp::install::unpack_zip(&archive, fresh.path())?,
        Pack::Gz => {
            let mut bytes = Vec::new();
            flate2::read::GzDecoder::new(std::fs::File::open(&archive)?).read_to_end(&mut bytes)?;
            crate::util::files::save_file(fresh.path().join(dl.binary), bytes)?;
        }
    }
    std::fs::remove_file(&archive)?;
    let bin = search(fresh.path(), dl.binary, 3).context("The download had no program in it")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755));
    }
    put_in_place(fresh, &dir, dl.version)?;
    downloaded(&dir, &dl).map(|(program, _)| program).context("The download had no program in it")
}

/// Moves the unpacked version to its folder in `dir` and removes the others. An old one that is still running stays (Windows
/// keeps its file) and goes with the next update.
fn put_in_place(fresh: tempfile::TempDir, dir: &Path, version: &str) -> std::io::Result<()> {
    let home = dir.join(version);
    if home.exists() {
        std::fs::remove_dir_all(&home)?;
    }
    std::fs::rename(fresh.path(), &home)?;
    for old in std::fs::read_dir(dir)?.flatten().map(|e| e.path()).filter(|p| *p != home) {
        let _ = if old.is_dir() { std::fs::remove_dir_all(&old) } else { std::fs::remove_file(&old) };
    }
    Ok(())
}

pub fn start_install(spec: &'static Spec, done: impl FnOnce(anyhow::Result<PathBuf>) + Send + 'static) {
    if let Ok(mut b) = BUSY.lock() {
        if b.contains(&spec.key) {
            return;
        }
        b.push(spec.key);
    }
    std::thread::spawn(move || {
        let r = install(spec);
        if let Ok(mut b) = BUSY.lock() {
            b.retain(|k| *k != spec.key);
        }
        done(r);
    });
}

#[cfg(test)]
#[path = "../../tests/unit/lang/servers/tests.rs"]
mod tests;
