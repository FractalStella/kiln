//! Starting and ending other programs.
use anyhow::Context as _;
use std::{
    ffi::OsStr,
    io::{BufRead, BufReader},
    process::{Command, Stdio},
};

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

/// Runs a program to its end, with each line it writes in `log`.
pub fn run(cmd: &mut Command, log: &(dyn Fn(String) + Sync)) -> anyhow::Result<()> {
    let mut ch = cmd
        // A program that asks for a password stops, instead of waiting for a terminal nobody sees.
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|x| anyhow::anyhow!("Could not start {}: {x}", cmd.get_program().to_string_lossy()))?;
    let (so, se) = (ch.stdout.take().context("no output")?, ch.stderr.take().context("no output")?);
    std::thread::scope(|s| {
        s.spawn(|| {
            for l in BufReader::new(se).lines().map_while(Result::ok) {
                log(l)
            }
        });
        for l in BufReader::new(so).lines().map_while(Result::ok) {
            log(l)
        }
    });
    let st = ch.wait()?;
    if st.success() { Ok(()) } else { Err(anyhow::anyhow!("Stopped with {st}")) }
}
