// The app's own pieces: window and Windows icons, home card pictures, the GitHub app id, the engine patches stamp.
use std::path::PathBuf;

pub fn generate() {
    println!("cargo:rerun-if-changed=assets/icons/kiln.svg");
    println!("cargo:rerun-if-env-changed=KILN_VERSION");
    println!("cargo:rerun-if-changed=assets/github_client_id.txt");
    println!("cargo:rerun-if-env-changed=KILN_GITHUB_CLIENT_ID");
    if std::env::var("KILN_GITHUB_CLIENT_ID").is_err()
        && let Ok(id) = std::fs::read_to_string("assets/github_client_id.txt")
        && !id.trim().is_empty()
    {
        println!("cargo:rustc-env=KILN_GITHUB_CLIENT_ID={}", id.trim());
    }
    let icon = app_icons();
    module_pictures();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon(icon.to_str().unwrap());
        if let Err(e) = r.compile() {
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
    engine_patches_id();
}

fn app_icons() -> PathBuf {
    use resvg::{tiny_skia, usvg};
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("icons");
    std::fs::create_dir_all(&out).unwrap();
    let mut data = std::fs::read("assets/icons/kiln.svg").expect("assets/icons/kiln.svg");
    // Test builds (alpha, beta) get a blue logo, so "Kiln Beta" is told apart from Kiln at a glance.
    let version = std::env::var("KILN_VERSION").unwrap_or_else(|_| std::env::var("CARGO_PKG_VERSION").unwrap_or_default());
    if version.contains('-') {
        data = blue(&String::from_utf8_lossy(&data)).into_bytes();
    }
    let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).expect("kiln.svg does not parse");
    let size = tree.size();
    let mut pngs: Vec<(u32, Vec<u8>)> = vec![];
    for n in [16u32, 24, 32, 48, 64, 128, 256] {
        let mut px = tiny_skia::Pixmap::new(n, n).unwrap();
        resvg::render(&tree, tiny_skia::Transform::from_scale(n as f32 / size.width(), n as f32 / size.height()), &mut px.as_mut());
        pngs.push((n, px.encode_png().unwrap()));
    }
    std::fs::write(out.join("kiln-256.png"), &pngs.last().unwrap().1).unwrap();
    let mut ico: Vec<u8> = vec![0, 0, 1, 0];
    ico.extend((pngs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pngs.len() as u32;
    for (n, png) in &pngs {
        let side = if *n >= 256 { 0 } else { *n as u8 };
        ico.extend([side, side, 0, 0]);
        ico.extend(1u16.to_le_bytes());
        ico.extend(32u16.to_le_bytes());
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in &pngs {
        ico.extend(png);
    }
    let path = out.join("kiln.ico");
    std::fs::write(&path, ico).unwrap();
    path
}

/// Swaps red and blue in every #rrggbb colour: the orange flame turns blue, light and dark stay light and dark.
fn blue(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(i) = rest.find('#') {
        out.push_str(&rest[..i]);
        let hex = &rest[i + 1..];
        if hex.len() >= 6 && hex[..6].chars().all(|c| c.is_ascii_hexdigit()) && !hex[6..].starts_with(|c: char| c.is_ascii_hexdigit()) {
            out.push('#');
            out.push_str(&hex[4..6]);
            out.push_str(&hex[2..4]);
            out.push_str(&hex[..2]);
            rest = &hex[6..];
        } else {
            out.push('#');
            rest = hex;
        }
    }
    out.push_str(rest);
    out
}

fn module_pictures() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/modules");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    files.sort();
    let mut arms = String::new();
    for f in files {
        let ext = f.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        if !["png", "jpg", "jpeg", "webp"].contains(&ext.as_str()) {
            continue;
        }
        let id = f.file_stem().unwrap().to_string_lossy();
        arms += &format!("        {id:?} => Some(include_bytes!({:?})),\n", f.display().to_string());
    }
    let code = format!("fn picture_of(id: &str) -> Option<&'static [u8]> {{\n    match id {{\n{arms}        _ => None,\n    }}\n}}\n");
    std::fs::write(PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("module_pictures.rs"), code).unwrap();
}

// The id ignores README.md, so a docs edit does not make every installed engine out of date. tools/build_engine.sh
// computes the same id.
fn engine_patches_id() {
    println!("cargo:rerun-if-changed=godot/patches");
    // The id comes from the committed tree, so a commit must re-run this too, or Kiln keeps an old id and refuses
    // an engine built from the new commit.
    println!("cargo:rerun-if-changed=.git/HEAD");
    if let Ok(head) = std::fs::read_to_string(".git/HEAD")
        && let Some(branch) = head.trim().strip_prefix("ref: ")
    {
        println!("cargo:rerun-if-changed=.git/{branch}");
    }
    let listing: String = std::process::Command::new("git")
        .args(["ls-tree", "-r", "HEAD", "godot/patches"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter(|line| !line.ends_with("/README.md"))
                .map(|line| format!("{line}\n"))
                .collect()
        })
        .unwrap_or_default();
    let id: String = if listing.is_empty() { String::new() } else { git_hash_object(&listing) };
    println!("cargo:rustc-env=KILN_ENGINE_PATCHES={id}");
}

fn git_hash_object(text: &str) -> String {
    use std::io::Write as _;
    let Ok(mut child) = std::process::Command::new("git")
        .args(["hash-object", "--stdin"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
    else {
        return String::new();
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(text.as_bytes());
    }
    child
        .wait_with_output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}
