//! Starting and ending other programs.
use anyhow::Context as _;
use std::{
    ffi::OsStr,
    io::{BufRead, BufReader},
    process::{Command, ExitStatus, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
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

/// How long to wait for another line of a program that has ended.
const LAST_LINES: Duration = Duration::from_millis(100);
/// And for all of them: one that it left behind can go on writing.
const ALL_LAST_LINES: Duration = Duration::from_secs(2);

/// Runs a program to its end, with each line it writes in `log`. One that says it failed is an error too.
pub fn run(cmd: &mut Command, log: &dyn Fn(String)) -> anyhow::Result<()> {
    let status = run_to_end(cmd, log)?;
    if status.success() { Ok(()) } else { Err(anyhow::anyhow!("Stopped with {status}")) }
}

/// As `run`, but an error only says that the program could not run. How it ended is in the answer.
pub fn run_to_end(cmd: &mut Command, log: &dyn Fn(String)) -> anyhow::Result<ExitStatus> {
    let mut child = cmd
        // A program that asks for a password stops, instead of waiting for a terminal nobody sees.
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|x| anyhow::anyhow!("Could not start {}: {x}", cmd.get_program().to_string_lossy()))?;
    let (to, lines) = mpsc::channel();
    pass_lines(child.stdout.take().context("no output")?, to.clone());
    pass_lines(child.stderr.take().context("no output")?, to);
    // Until the program ends, not its output: a program that it left behind can hold that open.
    let mut ended: Option<(ExitStatus, Instant)> = None;
    loop {
        match lines.recv_timeout(LAST_LINES) {
            Ok(line) => log(line),
            Err(mpsc::RecvTimeoutError::Timeout) if ended.is_some() => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        match ended {
            Some((_, at)) if at.elapsed() > ALL_LAST_LINES => break,
            Some(_) => {}
            None => ended = child.try_wait()?.map(|status| (status, Instant::now())),
        }
    }
    match ended {
        Some((status, _)) => Ok(status),
        None => Ok(child.wait()?),
    }
}

/// Sends each line on. A file name in it can be written in any encoding, so it is read as bytes.
fn pass_lines(from: impl std::io::Read + Send + 'static, to: mpsc::Sender<String>) {
    std::thread::spawn(move || {
        for line in BufReader::new(from).split(b'\n').map_while(Result::ok) {
            if to.send(String::from_utf8_lossy(&line).trim_end_matches('\r').to_string()).is_err() {
                break;
            }
        }
    });
}

#[cfg(test)]
#[path = "../../tests/unit/platform/quiet_command/tests.rs"]
mod tests;
