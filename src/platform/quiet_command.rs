//! Starting and ending other programs.
use std::{ffi::OsStr, process::Command};

/// Ends a program and every program it started. On Linux it must lead a process group of its own (`process_group(0)`
/// before it starts); one that has ended by itself still has its group ended.
pub fn end_with_children(child: &mut std::process::Child) {
    let mut end = if cfg!(windows) {
        let mut c = quiet_command("taskkill");
        c.args(["/T", "/F", "/PID", &child.id().to_string()]);
        c
    } else {
        let mut c = quiet_command("kill");
        c.args(["-KILL", "--", &format!("-{}", child.id())]);
        c
    };
    // Fails when all of them have ended already.
    let _ = end.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    let _ = child.kill();
    let _ = child.wait();
}

/// Starts a program without flashing a console window on Windows (CREATE_NO_WINDOW).
pub fn quiet_command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut command: Command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}
