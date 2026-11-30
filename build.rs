fn main() {
    println!("cargo:rerun-if-changed=assets/kiln.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/kiln.ico");
        if let Err(e) = r.compile() {
            println!("cargo:warning=could not embed the Windows icon: {e}");
        }
    }
}
