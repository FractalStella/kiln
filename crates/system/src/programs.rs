//! Starts and stops other programs.

use std::ffi::OsStr;
use std::io::{BufReader, Error, Read, Result};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use kiln_base::files::has_ext;

/// How long to wait for another line of a program that has ended.
const LAST_LINE: Duration = Duration::from_millis(100);
/// How long to wait for all of them: a program that it left behind can go on writing.
const ALL_LAST_LINES: Duration = Duration::from_secs(2);

/// Prepares a program that starts without a black window flashing on Windows.
pub fn quiet_command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)] // Only Windows changes it.
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
    }
    command
}

/// Runs a program to its end and passes each line it writes to `log`. A program that says it failed is an error.
pub fn run(command: &mut Command, log: impl FnMut(String)) -> Result<()> {
    let status = run_to_end(command, log)?;
    if status.success() { Ok(()) } else { Err(Error::other(format!("{} stopped with {status}", name_of(command)))) }
}

/// Runs a program to its end, passes each line it writes to `log`, and gives how it ended. The only error is a program
/// that cannot start.
pub fn run_to_end(command: &mut Command, mut log: impl FnMut(String)) -> Result<ExitStatus> {
    // A program that asks for a password stops, instead of waiting for a terminal that nobody sees.
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut program = start(command)?;
    let (sender, lines) = channel();
    pass_lines(program.stdout.take(), sender.clone());
    pass_lines(program.stderr.take(), sender);
    // This waits for the program to end, not for its output: a program that it left behind can hold that open.
    let mut ended: Option<(ExitStatus, Instant)> = None;
    loop {
        match lines.recv_timeout(LAST_LINE) {
            Ok(line) => log(line),
            Err(RecvTimeoutError::Timeout) if ended.is_none() => {}
            Err(_) => break,
        }
        match ended {
            Some((_, at)) if at.elapsed() > ALL_LAST_LINES => break,
            Some(_) => {}
            None => ended = program.try_wait()?.map(|status| (status, Instant::now())),
        }
    }
    match ended {
        Some((status, _)) => Ok(status),
        None => program.wait(),
    }
}

/// Stops a program and every program it started. On Linux this needs a program that was started with `process_group(0)`;
/// of any other, only the program itself stops.
pub fn end_with_children(program: &mut Child) {
    let id = program.id();
    let mut end = if cfg!(windows) { quiet_command("taskkill") } else { quiet_command("kill") };
    if cfg!(windows) {
        end.args(["/T", "/F", "/PID", &id.to_string()]);
    } else {
        end.args(["-KILL", "--", &format!("-{id}")]);
    }
    // These fail when all of them have ended already.
    let _ = end.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let _ = program.kill();
    let _ = program.wait();
}

/// Starts the user's code editor on a file or folder. See `editor_command`.
pub fn open_in_editor(editor: &str, file: &Path, line: usize) -> Result<()> {
    let mut program = start(&mut editor_command(editor, file, line)?)?;
    // On Linux, a program that ended stays in the list of programs until somebody asks how it ended.
    thread::spawn(move || program.wait());
    Ok(())
}

/// Prepares the user's code editor for a file or folder. `editor` is what they typed in the settings, with `{file}` and
/// `{line}` where these go; without `{file}`, the file goes last. A path with spaces stands in quotes, or alone. Lines
/// count from 1.
pub fn editor_command(editor: &str, file: &Path, line: usize) -> Result<Command> {
    let editor = editor.trim();
    let words = if Path::new(editor).is_file() { vec![editor.to_string()] } else { words_of(editor) };
    let Some((program, args)) = words.split_first() else { return Err(Error::other("no editor is chosen")) };
    // Windows only finds `.exe` files by their name alone, and many editors start with a `.cmd` file.
    let program = which::which(program).unwrap_or_else(|_| program.into());
    // Such a file only starts the editor and would show a black window. Any other can be an editor that needs its terminal.
    let mut command = if has_ext(&program, &["cmd", "bat"]) { quiet_command(program) } else { Command::new(program) };
    let path = file.to_string_lossy();
    command.args(args.iter().map(|arg| arg.replace("{line}", &line.to_string()).replace("{file}", &path)));
    if !args.iter().any(|arg| arg.contains("{file}")) {
        command.arg(file);
    }
    Ok(command)
}

/// Starts a program. The error says which one could not start.
fn start(command: &mut Command) -> Result<Child> {
    command.spawn().map_err(|e| Error::new(e.kind(), format!("could not start {}: {e}", name_of(command))))
}

/// The name of a program, for a message.
fn name_of(command: &Command) -> String {
    Path::new(command.get_program()).file_name().unwrap_or(command.get_program()).to_string_lossy().into_owned()
}

/// Sends each line of an output on, from a thread of its own. A line that a program writes over again, as a progress
/// count does, is sent each time. The output can be in any encoding, so it is read as bytes.
fn pass_lines(output: Option<impl Read + Send + 'static>, to: Sender<String>) {
    let Some(output) = output else { return };
    thread::spawn(move || {
        let (mut line, mut last) = (vec![], 0);
        for byte in BufReader::new(output).bytes().map_while(Result::ok) {
            match byte {
                b'\n' if last == b'\r' => {} // Its line was sent already.
                b'\n' | b'\r' => {
                    if to.send(String::from_utf8_lossy(&line).into_owned()).is_err() {
                        return;
                    }
                    line.clear();
                }
                _ => line.push(byte),
            }
            last = byte;
        }
        if !line.is_empty() {
            let _ = to.send(String::from_utf8_lossy(&line).into_owned());
        }
    });
}

/// Cuts a command into words at its spaces, except between quotes. A `\` is nothing special, as Windows paths have them.
pub(crate) fn words_of(command: &str) -> Vec<String> {
    let mut quoted = false;
    let words = command.split(|c: char| {
        quoted ^= c == '"';
        c.is_whitespace() && !quoted
    });
    words.map(|word| word.replace('"', "")).filter(|word| !word.is_empty()).collect()
}
