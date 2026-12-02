fn main() {
    println!("cargo:rerun-if-changed=assets/kiln.ico");
    println!("cargo:rerun-if-changed=assets/github_client_id.txt");
    println!("cargo:rerun-if-env-changed=KILN_GITHUB_CLIENT_ID");
    if std::env::var("KILN_GITHUB_CLIENT_ID").is_err()
        && let Ok(id) = std::fs::read_to_string("assets/github_client_id.txt")
        && !id.trim().is_empty()
    {
        println!("cargo:rustc-env=KILN_GITHUB_CLIENT_ID={}", id.trim());
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/kiln.ico");
        if let Err(e) = r.compile() {
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
}
