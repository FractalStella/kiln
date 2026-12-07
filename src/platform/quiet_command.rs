// Starts a program without flashing a console window on Windows (CREATE_NO_WINDOW).
use std::{ffi::OsStr, process::Command};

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
