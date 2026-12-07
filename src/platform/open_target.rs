pub fn open_target(target: &str) -> std::io::Result<()> {
    let mut command = if cfg!(windows) {
        if std::path::Path::new(target).exists() {
            crate::quiet_command::quiet_command("explorer")
        } else {
            let mut c = crate::quiet_command::quiet_command("rundll32");
            c.arg("url.dll,FileProtocolHandler");
            c
        }
    } else {
        crate::quiet_command::quiet_command("xdg-open")
    };
    command.arg(target).spawn().map(|_| ())
}
