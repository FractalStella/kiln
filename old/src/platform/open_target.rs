//! Opening a terminal in a folder. It goes to Git, the only one that uses it.
use std::path::Path;

// An outside terminal on purpose: Kiln's own terminal (ui::code::terminal) lives inside the Code module's IDE, and the
// Git tracker only needs a shell in the project folder for the git commands it has no button for.
pub fn open_shell(dir: &Path) -> anyhow::Result<()> {
    use std::process::Command;
    #[cfg(windows)]
    {
        let r = Command::new("wt")
            .arg("-d")
            .arg(dir)
            .spawn()
            .or_else(|_| Command::new("cmd").args(["/C", "start", "cmd"]).current_dir(dir).spawn());
        return r.map(|_| ()).map_err(|e| anyhow::anyhow!("Could not open a terminal in {}: {e}", dir.display()));
    }
    #[cfg(not(windows))]
    {
        for t in ["x-terminal-emulator", "gnome-terminal", "konsole", "xfce4-terminal", "kitty", "alacritty", "xterm"] {
            if Command::new(t).current_dir(dir).spawn().is_ok() {
                return Ok(());
            }
        }
        Err(anyhow::anyhow!("Could not open a terminal in {}: no terminal program found", dir.display()))
    }
}
