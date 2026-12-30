//! Runs the `git` program.

use std::ffi::OsStr;
use std::fmt;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{PoisonError, RwLock};

use kiln_system::programs::{quiet_command, run_to_end};

/// The program that runs. None is the one the user installed.
static PROGRAM: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Uses another git than the installed one from now on: the one Kiln downloads on Windows.
pub fn use_program(program: PathBuf) {
    *PROGRAM.write().unwrap_or_else(PoisonError::into_inner) = Some(program);
}

/// Why git did not do what was asked. Each holds git's own words.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// There is no git on this computer.
    NotInstalled,
    /// The server cannot be reached.
    Offline(String),
    /// The server wants a login, and git has none that works.
    Login(String),
    /// Anything else.
    Failed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::NotInstalled => write!(f, "Kiln needs git for this, and it is not installed"),
            Error::Offline(said) => {
                write!(f, "Could not reach the server. Check the internet connection, then try again ({said})")
            }
            Error::Login(said) => {
                write!(f, "The server asked for a login. Set up git's own login on this computer, then try again ({said})")
            }
            Error::Failed(said) => write!(f, "{said}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// A git command, ready to run: `Git::at(folder, ["log", "-1"]).text()`.
pub struct Git {
    command: Command,
    input: Option<Vec<u8>>,
}

impl Git {
    /// Prepares a command that needs no folder, such as `init` and `clone`.
    pub fn new<S: AsRef<OsStr>>(args: impl IntoIterator<Item = S>) -> Git {
        let program = PROGRAM.read().unwrap_or_else(PoisonError::into_inner).clone();
        let mut command = quiet_command(program.unwrap_or_else(|| "git".into()));
        command
            // Never waits for a password in a terminal that nobody sees.
            .env("GIT_TERMINAL_PROMPT", "0")
            // English, so that Kiln recognises the few messages it reads.
            .env("LC_ALL", "C")
            // A file called `*.png` is that file, not every picture.
            .env("GIT_LITERAL_PATHSPECS", "1")
            // Kiln asks about every folder it lists, so a program named in a folder's own settings never starts.
            .args(["-c", "core.fsmonitor=false"]);
        Git { command, input: None }.args(args)
    }

    /// Prepares a command that runs in a folder.
    pub fn at<S: AsRef<OsStr>>(folder: &Path, args: impl IntoIterator<Item = S>) -> Git {
        Git::new([OsStr::new("-C"), folder.as_os_str()]).args(args)
    }

    /// Adds to the end of the command.
    pub fn args<S: AsRef<OsStr>>(mut self, args: impl IntoIterator<Item = S>) -> Git {
        self.command.args(args);
        self
    }

    /// Sets one of git's environment variables.
    pub fn env(mut self, name: &str, value: impl AsRef<OsStr>) -> Git {
        self.command.env(name, value);
        self
    }

    /// Gives the command something to read.
    pub fn input(mut self, bytes: impl Into<Vec<u8>>) -> Git {
        self.input = Some(bytes.into());
        self
    }

    /// Runs it, and gives all git said and how it ended. The only error is a git that cannot start.
    pub fn output(mut self) -> Result<Output> {
        let stdin = if self.input.is_some() { Stdio::piped() } else { Stdio::null() };
        let mut git = self.command.stdin(stdin).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(not_started)?;
        // From a thread of its own: git can answer before it has read everything, and would wait for Kiln to listen.
        if let (Some(input), Some(mut stdin)) = (self.input, git.stdin.take()) {
            std::thread::spawn(move || stdin.write_all(&input));
        }
        git.wait_with_output().map_err(not_started)
    }

    /// Runs it, and gives what it wrote. When git says it failed, that is the error.
    pub fn bytes(self) -> Result<Vec<u8>> {
        let output = self.output()?;
        if output.status.success() { Ok(output.stdout) } else { Err(why(&output)) }
    }

    /// Runs it, and gives what it wrote as text.
    pub fn text(self) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.bytes()?).into_owned())
    }

    /// Runs it for one line of answer. None when git fails or says nothing.
    pub fn line(self) -> Option<String> {
        self.text().ok().map(|text| text.trim().to_string()).filter(|line| !line.is_empty())
    }

    /// Runs it for a yes or a no: yes when git says it worked.
    pub fn works(self) -> bool {
        self.output().is_ok_and(|output| output.status.success())
    }

    /// Runs a long job and passes on what git says meanwhile. Of a line that counts up, only every 25% is passed on.
    pub fn log(mut self, mut log: impl FnMut(String)) -> Result<()> {
        let (mut said, mut last) = (vec![], None);
        let status = run_to_end(&mut self.command, |line| {
            let line = line.trim().to_string();
            // "Receiving objects:  38% (3/8)"
            let step = line.split_once("% (").and_then(|(start, _)| start.rsplit_once(' '));
            let step = step.filter(|(name, _)| name.trim_end().ends_with(':')).map(|(name, percent)| (name, percent.parse::<u32>()));
            match step {
                Some((name, Ok(percent))) => {
                    let step = Some((name.trim().to_string(), percent / 25));
                    if last != step {
                        last = step;
                        log(line);
                    }
                }
                _ if line.is_empty() => {}
                _ => {
                    said.push(line.clone());
                    log(line);
                }
            }
        })
        .map_err(not_started)?;
        if status.success() {
            return Ok(());
        }
        // The rest is what it did until then.
        let is_why = |line: &&String| ["fatal:", "error:", "remote:"].iter().any(|start| line.starts_with(start));
        let why: Vec<_> = said.iter().filter(is_why).map(String::as_str).collect();
        Err(reason(&if why.is_empty() { said.join("\n") } else { why.join("\n") }))
    }
}

/// The reason that git gives for what it did not do.
pub fn why(output: &Output) -> Error {
    let said = String::from_utf8_lossy(&output.stderr);
    if said.trim().is_empty() { reason(&String::from_utf8_lossy(&output.stdout)) } else { reason(&said) }
}

/// Makes one line of git's message, and recognises the reasons that Kiln can help with.
fn reason(said: &str) -> Error {
    let lines = said.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("hint:"));
    let said = lines.collect::<Vec<_>>().join(" ").trim_start_matches("fatal: ").trim_start_matches("error: ").to_string();
    let lower = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|words| lower.contains(words));
    let offline =
        ["could not resolve", "failed to connect", "network is unreachable", "timed out", "connection refused", "no route to host"];
    if has(&offline) {
        Error::Offline(said)
    } else if has(&["terminal prompts disabled", "could not read username", "authentication failed", "permission denied (publickey"]) {
        Error::Login(said)
    } else {
        Error::Failed(said)
    }
}

/// Why git did not start: it is not installed, or something else.
fn not_started(e: std::io::Error) -> Error {
    if e.kind() == ErrorKind::NotFound { Error::NotInstalled } else { Error::Failed(e.to_string()) }
}
