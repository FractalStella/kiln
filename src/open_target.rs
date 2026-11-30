pub fn open_target(target: &str) -> std::io::Result<()> {
    let mut command = if cfg!(windows) {
        if std::path::Path::new(target).exists() {
            crate::engine_command::engine_command("explorer")
        } else {
            let mut c = crate::engine_command::engine_command("rundll32");
            c.arg("url.dll,FileProtocolHandler");
            c
        }
    } else if cfg!(target_os = "macos") {
        crate::engine_command::engine_command("open")
    } else {
        crate::engine_command::engine_command("xdg-open")
    };
    command.arg(target).spawn().map(|_| ())
}
