// The app's own pieces: the GitHub app id, the engine patches stamp.

pub fn generate() {
    println!("cargo:rerun-if-changed=assets/github_client_id.txt");
    println!("cargo:rerun-if-env-changed=KILN_GITHUB_CLIENT_ID");
    if std::env::var("KILN_GITHUB_CLIENT_ID").is_err()
        && let Ok(id) = std::fs::read_to_string("assets/github_client_id.txt")
        && !id.trim().is_empty()
    {
        println!("cargo:rustc-env=KILN_GITHUB_CLIENT_ID={}", id.trim());
    }
    engine_patches_id();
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
