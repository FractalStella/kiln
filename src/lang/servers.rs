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
        key: "rust",
        language: "rust",
        name: "Rust",
        exts: &["rs"],
        programs: &["rust-analyzer"],
        args: &[],
        download: RUST_ANALYZER,
        install: "",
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
    std::fs::read_dir(dir).ok()?.flatten().filter(|e| e.path().is_dir()).find_map(|e| search(&e.path(), name, depth - 1))
}

pub fn on_path(name: &str) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let endings: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat", ""] } else { &[""] };
    dirs.iter().flat_map(|d| endings.iter().map(move |e| d.join(format!("{name}{e}")))).find(|p| p.is_file())
}

pub fn find(spec: &Spec) -> Option<PathBuf> {
    if let (Some(d), Some(dl)) = (own_dir(spec), spec.download) {
        if let Some(p) = search(&d, dl.binary, 3) {
            return Some(p);
        }
    }
    spec.programs.iter().find_map(|p| on_path(p))
}

static BUSY: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

pub fn installing(spec: &Spec) -> bool {
    BUSY.lock().is_ok_and(|b| b.contains(&spec.key))
}

pub fn install(spec: &'static Spec) -> Result<PathBuf, String> {
    let dl = spec.download.ok_or("No download for this language")?;
    let dir = own_dir(spec).ok_or("No data folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let archive = dir.join(if dl.pack == Pack::Zip { "download.zip" } else { "download.gz" });
    crate::csharp::install::fetch(dl.url, &archive)?;
    let got = crate::csharp::install::file_digest::<sha2::Sha256>(&archive)?;
    if got != dl.sha256 {
        let _ = std::fs::remove_file(&archive);
        return Err(format!("The {} download did not match its checksum", spec.name));
    }
    let done = match dl.pack {
        Pack::Zip => crate::csharp::install::unpack_zip(&archive, &dir),
        Pack::Gz => (|| {
            let file = std::fs::File::open(&archive).map_err(|e| e.to_string())?;
            let mut bytes = Vec::new();
            flate2::read::GzDecoder::new(file).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(dl.binary), bytes).map_err(|e| e.to_string())
        })(),
    };
    let _ = std::fs::remove_file(&archive);
    done?;
    let bin = search(&dir, dl.binary, 3).ok_or("The download had no program in it")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755));
    }
    Ok(bin)
}

pub fn start_install(spec: &'static Spec, done: impl FnOnce(Result<PathBuf, String>) + Send + 'static) {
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
#[path = "../../tests/unit/lang/servers_tests.rs"]
mod tests;
