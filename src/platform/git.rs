//! Every git job in Kiln runs the git program (docs/modules/old/Projects.md). Linux uses the git the user installed;
//! Windows downloads MinGit (Git for Windows' build made for apps to ship) once into Kiln's data folder.
//! Logins come from git itself (SSH keys and agent, credential helpers).
use anyhow::{Context, Result, anyhow, bail};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

// Pinned build, checked before use (docs/dependencies.md). MinGit is GPLv2: assets/licenses/mingit.txt.
pub const MINGIT_VERSION: &str = "2.56.1.2";
const MINGIT_URL: &str = "https://github.com/git-for-windows/git/releases/download/v2.56.1.windows.2/MinGit-2.56.1.2-64-bit.zip";
const MINGIT_SHA256: &str = "e9a9cad9be796c049d2bf709aadb728d85615011675b8e0c67548bda66f30d28";

/// Whether git can be used yet.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Checking,
    Ready(String),
    Missing,
    Downloading(f32),
    Failed(String),
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn set_state(state: State) {
    if let Ok(mut s) = STATE.lock() {
        *s = Some(state);
    }
}

/// The first call starts a background `git --version`; until it answers, the state is `Checking`.
pub fn state() -> State {
    let Ok(mut s) = STATE.lock() else { return State::Checking };
    if let Some(known) = s.clone() {
        return known;
    }
    *s = Some(State::Checking);
    drop(s);
    std::thread::spawn(|| set_state(probe()));
    State::Checking
}

fn probe() -> State {
    match bare().arg("--version").output() {
        Ok(o) if o.status.success() => State::Ready(String::from_utf8_lossy(&o.stdout).trim().to_string()),
        _ => State::Missing,
    }
}

pub fn ready() -> bool {
    matches!(state(), State::Ready(_))
}

pub fn mingit_dir() -> Option<PathBuf> {
    crate::shell::data_dir(false).map(|d| d.join("mingit"))
}

/// The git program: on Windows Kiln's own MinGit once downloaded, else the one on PATH (Git for Windows, or the
/// test machines'), so people who already have git skip the download.
pub fn program() -> PathBuf {
    if cfg!(windows) {
        if let Some(exe) = mingit_dir().map(|d| d.join("cmd").join("git.exe")).filter(|e| e.is_file()) {
            return exe;
        }
    }
    PathBuf::from("git")
}

pub const CAN_DOWNLOAD: bool = cfg!(windows);

pub fn install_hint() -> &'static str {
    if cfg!(windows) {
        "Kiln needs git for this (MinGit, about 50 MB, kept in Kiln's own folder)."
    } else {
        "Kiln needs git for this. Install it, then press Check again."
    }
}

/// Looks for git again, after the user installed it.
pub fn check_again() {
    if let Ok(mut s) = STATE.lock() {
        *s = None;
    }
}

/// The command that installs git on this Linux, from /etc/os-release; None when the distribution is not known.
pub fn install_command() -> Option<&'static str> {
    install_command_for(&std::fs::read_to_string("/etc/os-release").ok()?)
}

pub fn install_command_for(os_release: &str) -> Option<&'static str> {
    let mut ids = Vec::new();
    for line in os_release.lines() {
        if let Some(v) = line.strip_prefix("ID=").or_else(|| line.strip_prefix("ID_LIKE=")) {
            ids.extend(v.trim_matches('"').split_whitespace().map(str::to_ascii_lowercase));
        }
    }
    ids.iter().find_map(|id| match id.as_str() {
        "arch" | "cachyos" | "manjaro" | "endeavouros" => Some("sudo pacman -S git"),
        "debian" | "ubuntu" | "linuxmint" | "pop" => Some("sudo apt install git"),
        "fedora" | "rhel" | "centos" => Some("sudo dnf install git"),
        "opensuse" | "suse" | "opensuse-tumbleweed" | "opensuse-leap" => Some("sudo zypper install git"),
        "alpine" => Some("sudo apk add git"),
        "void" => Some("sudo xbps-install git"),
        _ => None,
    })
}

/// A git command with no folder: for `init`, `clone` and global settings.
pub fn bare() -> Command {
    let mut c = crate::quiet_command::quiet_command(program());
    // Never wait for a password on a terminal nobody sees; logins come from credential helpers and SSH agents.
    c.env("GIT_TERMINAL_PROMPT", "0")
        // English messages, so the few Kiln reads (push refused, offline) can be recognised.
        .env("LC_ALL", "C")
        // File names are names, never patterns: a file called `*.png` must not stage every picture.
        .env("GIT_LITERAL_PATHSPECS", "1")
        .stdin(Stdio::null());
    // Tests use folders on disk as servers, which git refuses for submodules unless told otherwise.
    if cfg!(test) {
        c.env("GIT_CONFIG_COUNT", "1").env("GIT_CONFIG_KEY_0", "protocol.file.allow").env("GIT_CONFIG_VALUE_0", "always");
    }
    c
}

/// A git command run in `dir`.
pub fn command(dir: &Path) -> Command {
    let mut c = bare();
    // Kiln asks about every folder it lists, so a program named in a folder's own settings is never started for it.
    c.args(["-c", "core.fsmonitor=false"]).arg("-C").arg(dir);
    c
}

/// Turns git's messages into one readable line; network failures say so plainly.
pub fn friendly(message: &str) -> String {
    let message = message.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("hint:")).collect::<Vec<_>>().join(" ");
    let message = message.trim_start_matches("fatal: ").trim_start_matches("error: ").to_string();
    let m = message.to_lowercase();
    let offline = [
        "failed to resolve",
        "could not resolve",
        "failed to connect",
        "network is unreachable",
        "timed out",
        "connection refused",
        "no route to host",
    ];
    if offline.iter().any(|w| m.contains(w)) {
        return format!("Could not reach the server. Check the internet connection, then try again ({message})");
    }
    if m.contains("terminal prompts disabled") || m.contains("could not read username") || m.contains("permission denied (publickey") {
        return format!(
            "The server asked for a login. Set up git's own login on this computer (an SSH key in an SSH agent, or a credential helper), then try again ({message})"
        );
    }
    message
}

fn started(result: std::io::Result<Output>) -> Result<Output> {
    result.map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound { anyhow!("{}", install_hint()) } else { anyhow!("Could not start git: {e}") }
    })
}

/// Runs git and returns everything it printed, whether it succeeded or not.
pub fn output(c: &mut Command) -> Result<Output> {
    started(c.output())
}

/// Runs git, feeding `input` on stdin.
pub fn output_with_input(c: &mut Command, input: &[u8]) -> Result<Output> {
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound { anyhow!("{}", install_hint()) } else { anyhow!("Could not start git: {e}") }
    })?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input).context("could not talk to git")?;
    }
    started(child.wait_with_output())
}

fn checked(o: Output) -> Result<Vec<u8>> {
    if o.status.success() {
        return Ok(o.stdout);
    }
    let said = String::from_utf8_lossy(&o.stderr);
    let said = if said.trim().is_empty() { String::from_utf8_lossy(&o.stdout) } else { said };
    bail!("{}", friendly(&said))
}

/// Runs `git -C dir args` and returns its output; a failure carries git's own message.
pub fn run(dir: &Path, args: &[&str]) -> Result<String> {
    Ok(String::from_utf8_lossy(&run_bytes(dir, args)?).into_owned())
}

pub fn run_bytes(dir: &Path, args: &[&str]) -> Result<Vec<u8>> {
    checked(output(command(dir).args(args))?)
}

/// Runs a prepared command (for example one with a commit identity).
pub fn run_command(c: &mut Command) -> Result<String> {
    Ok(String::from_utf8_lossy(&checked(output(c)?)?).into_owned())
}

pub fn run_with_input(dir: &Path, args: &[&str], input: &[u8]) -> Result<String> {
    run_command_with_input(command(dir).args(args), input)
}

pub fn run_command_with_input(c: &mut Command, input: &[u8]) -> Result<String> {
    Ok(String::from_utf8_lossy(&checked(output_with_input(c, input)?)?).into_owned())
}

/// True when git exits cleanly: for yes/no questions such as `merge-base --is-ancestor`.
pub fn succeeds(dir: &Path, args: &[&str]) -> bool {
    output(command(dir).args(args)).is_ok_and(|o| o.status.success())
}

/// One trimmed line of output, or None when git fails or prints nothing.
pub fn line(dir: &Path, args: &[&str]) -> Option<String> {
    run(dir, args).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Runs git with `--progress`-style output, passing each line it prints to `log`.
pub fn run_logged(mut c: Command, log: &(dyn Fn(String) + Sync)) -> Result<()> {
    let mut child = c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound { anyhow!("{}", install_hint()) } else { anyhow!("Could not start git: {e}") }
    })?;
    let (out, err) = (child.stdout.take().context("no output")?, child.stderr.take().context("no output")?);
    let said = Mutex::new(String::new());
    std::thread::scope(|s| {
        s.spawn(|| {
            for l in BufReader::new(out).lines().map_while(std::result::Result::ok) {
                log(l)
            }
        });
        // Progress lines end in \r while they count up: show every 25% step and the final line.
        let mut reader = BufReader::new(err);
        let mut bytes = vec![];
        let mut shown = std::collections::HashMap::<String, u32>::new();
        let mut byte = [0u8];
        while reader.read(&mut byte).is_ok_and(|n| n == 1) {
            if byte[0] != b'\r' && byte[0] != b'\n' {
                bytes.push(byte[0]);
                continue;
            }
            let text = String::from_utf8_lossy(&bytes).trim().to_string();
            bytes.clear();
            if text.is_empty() {
                continue;
            }
            if let Ok(mut all) = said.lock() {
                all.push_str(&text);
                all.push('\n');
            }
            let percent = text.split_once('%').and_then(|(head, _)| head.rsplit(' ').next()?.parse::<u32>().ok());
            match percent {
                Some(p) => {
                    let step = text.split(':').next().unwrap_or("").to_string();
                    let last = shown.get(&step).copied();
                    if last.is_none_or(|l| p >= l + 25 || (p == 100 && l < 100)) {
                        shown.insert(step, p);
                        log(text);
                    }
                }
                None => log(text),
            }
        }
    });
    let status = child.wait().context("git stopped unexpectedly")?;
    if status.success() {
        return Ok(());
    }
    bail!("{}", friendly(&said.into_inner().unwrap_or_default()))
}

/// The folder holding the repository's data (`.git`), absolute.
pub fn git_dir(dir: &Path) -> Result<PathBuf> {
    Ok(PathBuf::from(run(dir, &["rev-parse", "--absolute-git-dir"])?.trim()))
}

/// The top folder of the repository holding `dir`, or None when it is not in one.
pub fn toplevel(dir: &Path) -> Option<PathBuf> {
    line(dir, &["rev-parse", "--show-toplevel"]).map(PathBuf::from)
}

/// The top folder of the larger repository that keeps `dir`. None where `dir` has a repository of its own or is in none,
/// and where the larger one ignores it.
pub fn larger(dir: &Path) -> Option<PathBuf> {
    larger_than(dir, &crate::workspace::home())
}

/// [`larger`], for a user whose own folder is `home`.
fn larger_than(dir: &Path, home: &Path) -> Option<PathBuf> {
    if is_top(dir) {
        return None;
    }
    // Asked often, so git is only started where a folder above has a repository.
    dir.canonicalize().ok()?.ancestors().skip(1).find(|above| is_top(above))?;
    let top = toplevel(dir)?;
    // `check-ignore` refuses to run with literal names.
    let ignored = output(command(dir).env("GIT_LITERAL_PATHSPECS", "0").args(["check-ignore", "-q", "."])).ok()?.status.success();
    // People keep their settings in a repository that is their whole home folder: a project there is part of it only once
    // it holds some of the project's files.
    let same = |a: &Path, b: &Path| a.canonicalize().is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b));
    let apart = same(&top, home) && run(dir, &["ls-files", "--", "."]).is_ok_and(|files| files.is_empty());
    (!ignored && !apart).then_some(top)
}

/// Whether git keeps the files of `dir`, in a repository of its own or as one folder of a larger one.
pub fn tracked(dir: &Path) -> bool {
    is_top(dir) || larger(dir).is_some()
}

fn is_top(dir: &Path) -> bool {
    dir.join(".git").exists()
}

/// The path of `dir` in its repository, ending in `/`; empty for the top folder. git names files from the top, while
/// Kiln's paths start at the project.
pub fn prefix(dir: &Path) -> Result<String> {
    if is_top(dir) {
        return Ok(String::new());
    }
    Ok(run(dir, &["rev-parse", "--show-prefix"])?.trim_end_matches(['\r', '\n']).to_string())
}

/// What limits a command that ends in paths to the folder with this [`prefix`]; nothing for a whole repository.
pub fn only(prefix: &str) -> &'static [&'static str] {
    if prefix.is_empty() { &[] } else { &["--", "."] }
}

pub fn is_repo(dir: &Path) -> bool {
    dir.is_dir() && succeeds(dir, &["rev-parse", "--git-dir"])
}

pub fn has_commits(dir: &Path) -> bool {
    succeeds(dir, &["rev-parse", "-q", "--verify", "HEAD^{commit}"])
}

/// Starts tracking a folder: with a repository of its own, unless it has one or a larger one keeps it already.
pub fn track(dir: &Path) -> Result<()> {
    if tracked(dir) { Ok(()) } else { init(dir) }
}

pub fn init(dir: &Path) -> Result<()> {
    checked(output(bare().arg("init").arg("-q").arg("--").arg(dir))?).map(|_| ())
}

/// A file as stored in git: `HEAD:path`, `:2:path` (a conflict side), or None when it is not there.
pub fn show(dir: &Path, spec: &str) -> Option<Vec<u8>> {
    let o = output(command(dir).args(["show", spec])).ok()?;
    o.status.success().then_some(o.stdout)
}

/// The `user.name` and `user.email` git is set up with (the repository's own when `dir` is given).
pub fn identity(dir: Option<&Path>) -> Option<(String, String)> {
    let get = |key: &str| {
        let mut c = match dir {
            Some(d) => command(d),
            None => bare(),
        };
        c.arg("config");
        if dir.is_none() {
            c.arg("--global");
        }
        c.args(["--get", key]);
        output(&mut c).ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let name = get("user.name").filter(|n| !n.is_empty())?;
    Some((name, get("user.email").unwrap_or_default()))
}

/// The URL of a remote, or None.
pub fn remote_url(dir: &Path, name: &str) -> Option<String> {
    line(dir, &["remote", "get-url", name])
}

/// The current branch, or None when HEAD is detached.
pub fn branch(dir: &Path) -> Option<String> {
    line(dir, &["symbolic-ref", "--short", "-q", "HEAD"])
}

/// A commit id in full, or None.
pub fn commit_id(dir: &Path, rev: &str) -> Option<String> {
    line(dir, &["rev-parse", "-q", "--verify", &format!("{rev}^{{commit}}")])
}

/// What git says about one changed file. Codes are git's own (`M`, `A`, `D`, `R`, `T`, `?` for new and untracked).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub path: String,
    pub staged: Option<char>,
    pub unstaged: Option<char>,
    pub conflicted: bool,
}

/// The branch line and changed files of `git status`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    /// None before the first commit.
    pub head: Option<String>,
    /// The branch name, or None when detached.
    pub branch: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub changes: Vec<Change>,
}

fn code(c: char) -> Option<char> {
    match c {
        '.' => None,
        'C' => Some('A'),
        other => Some(other),
    }
}

/// Reads `git status --porcelain=v2 -z` (stable for scripts): untracked files listed one by one, ignored files left out.
/// In a larger repository only the files in `dir`, named from there.
pub fn status(dir: &Path) -> Result<Status> {
    let prefix = prefix(dir)?;
    let mut c = command(dir);
    // Only reads: the index is not rewritten, which would also start the folder's hooks.
    c.env("GIT_OPTIONAL_LOCKS", "0").args(["status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all"]).args(only(&prefix));
    let mut status = parse_status(&String::from_utf8_lossy(&checked(output(&mut c)?)?));
    for change in &mut status.changes {
        change.path = inside(&prefix, &change.path);
    }
    Ok(status)
}

/// A path from the top of the repository, as seen from the folder with this [`prefix`].
pub fn inside(prefix: &str, path: &str) -> String {
    path.strip_prefix(prefix).unwrap_or(path).to_string()
}

pub fn parse_status(raw: &str) -> Status {
    let mut out = Status::default();
    let mut fields = raw.split('\0');
    while let Some(entry) = fields.next() {
        if let Some(head) = entry.strip_prefix("# branch.oid ") {
            out.head = (head != "(initial)").then(|| head.to_string());
        } else if let Some(name) = entry.strip_prefix("# branch.head ") {
            out.branch = (name != "(detached)").then(|| name.to_string());
        } else if let Some(ab) = entry.strip_prefix("# branch.ab ") {
            let mut n = ab.split(' ').map(|x| x.trim_start_matches(['+', '-']).parse::<usize>().unwrap_or(0));
            out.ahead = n.next().unwrap_or(0);
            out.behind = n.next().unwrap_or(0);
        } else if let Some(path) = entry.strip_prefix("? ") {
            out.changes.push(Change { path: path.to_string(), unstaged: Some('?'), ..Default::default() });
        } else if entry.starts_with("1 ") || entry.starts_with("2 ") || entry.starts_with("u ") {
            // Fixed fields before the path: 8 for changed, 9 for renamed (then the old path), 10 for unmerged.
            let before = match &entry[..1] {
                "1" => 8,
                "2" => 9,
                _ => 10,
            };
            let parts: Vec<&str> = entry.splitn(before + 1, ' ').collect();
            let (Some(xy), Some(path)) = (parts.get(1), parts.get(before)) else { continue };
            let mut xy = xy.chars();
            let (x, y) = (xy.next().unwrap_or('.'), xy.next().unwrap_or('.'));
            if entry.starts_with("2 ") {
                fields.next();
            }
            let conflicted = entry.starts_with("u ");
            out.changes.push(Change {
                path: path.to_string(),
                staged: if conflicted { None } else { code(x) },
                unstaged: if conflicted { None } else { code(y) },
                conflicted,
            });
        }
    }
    out
}

/// What [`merge_file`] writes where both sides changed the same lines.
pub enum OnClash<'a> {
    /// Conflict markers that name mine, the common version and theirs.
    Mark([&'a str; 3]),
    KeepMine,
}

/// git's own 3-way text merge (`git merge-file`): the merged text, and whether it has no conflict markers.
pub fn merge_file(base: &[u8], mine: &[u8], theirs: &[u8], clash: OnClash) -> anyhow::Result<(Vec<u8>, bool)> {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("kiln-merge-file-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let paths = [dir.join("mine"), dir.join("base"), dir.join("theirs")];
    let done = (|| {
        for (path, bytes) in paths.iter().zip([mine, base, theirs]) {
            std::fs::write(path, bytes)?;
        }
        let mut c = bare();
        c.args(["merge-file", "-p"]);
        match clash {
            OnClash::Mark(names) => c.args(names.iter().flat_map(|name| ["-L", *name])),
            OnClash::KeepMine => c.arg("--ours"),
        };
        c.args(&paths);
        let out = output(&mut c)?;
        // The exit code is the number of conflicts; negative (shown as 255 and up) means git failed.
        match out.status.code() {
            Some(0) => Ok((out.stdout, true)),
            Some(n) if (1..128).contains(&n) => Ok((out.stdout, false)),
            _ => Err(anyhow::anyhow!("git merge-file failed: {}", String::from_utf8_lossy(&out.stderr).trim())),
        }
    })();
    let _ = std::fs::remove_dir_all(&dir);
    done
}

/// The files in `dir` with a merge conflict.
pub fn conflicts(dir: &Path) -> Vec<String> {
    let raw = run(dir, &["diff", "--name-only", "--relative", "--diff-filter=U", "-z"]).unwrap_or_default();
    let mut files: Vec<String> = raw.split('\0').filter(|f| !f.is_empty()).map(String::from).collect();
    files.dedup();
    files
}

/// Whether a merge, revert, cherry-pick or rebase is waiting to be finished.
pub fn busy(dir: &Path) -> bool {
    let Ok(g) = git_dir(dir) else { return false };
    ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply", "BISECT_LOG"].iter().any(|f| g.join(f).exists())
}

/// Forgets a finished or abandoned merge, revert or cherry-pick (the files stay as they are), like libgit2's cleanup.
pub fn clear_busy(dir: &Path) -> Result<()> {
    let g = git_dir(dir)?;
    for f in ["MERGE_HEAD", "MERGE_MSG", "MERGE_MODE", "AUTO_MERGE", "CHERRY_PICK_HEAD", "REVERT_HEAD"] {
        let _ = std::fs::remove_file(g.join(f));
    }
    let _ = std::fs::remove_dir_all(g.join("sequencer"));
    Ok(())
}

/// One commit, as `log` prints it with [`LOG_FORMAT`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub when: i64,
    pub subject: String,
}

/// Fields split by unit separators so any text in a subject survives.
pub const LOG_FORMAT: &str = "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1e";

pub fn parse_log(raw: &str) -> Vec<Commit> {
    raw.split('\x1e')
        .filter_map(|record| {
            let mut f = record.trim_start_matches('\n').split('\x1f');
            let id = f.next()?.to_string();
            if id.is_empty() {
                return None;
            }
            Some(Commit {
                id,
                parents: f.next()?.split(' ').filter(|p| !p.is_empty()).map(String::from).collect(),
                author: f.next()?.to_string(),
                email: f.next()?.to_string(),
                when: f.next()?.parse().unwrap_or(0),
                subject: f.next().unwrap_or("").to_string(),
            })
        })
        .collect()
}

/// `git log` with extra arguments (revisions, limits, paths after `--`).
pub fn log(dir: &Path, args: &[&str]) -> Vec<Commit> {
    let mut all = vec!["log", LOG_FORMAT];
    all.extend_from_slice(args);
    run(dir, &all).map(|raw| parse_log(&raw)).unwrap_or_default()
}

/// Who last changed each line of a file as it is on disk; `id` is None for lines not committed yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlameLine {
    pub id: Option<String>,
    pub author: String,
    pub email: String,
    pub when: i64,
    pub summary: String,
}

pub fn blame(dir: &Path, file: &str) -> Result<Vec<BlameLine>> {
    Ok(parse_blame(&run(dir, &["blame", "--line-porcelain", "--", file])?))
}

pub fn parse_blame(raw: &str) -> Vec<BlameLine> {
    let mut out = vec![];
    let mut current = BlameLine::default();
    let mut header = true;
    for l in raw.lines() {
        if l.starts_with('\t') {
            out.push(std::mem::take(&mut current));
            header = true;
            continue;
        }
        if header {
            let id = l.split(' ').next().unwrap_or("");
            current.id = (!id.chars().all(|c| c == '0')).then(|| id.to_string());
            header = false;
        } else if let Some(v) = l.strip_prefix("author ") {
            current.author = v.to_string();
        } else if let Some(v) = l.strip_prefix("author-mail ") {
            current.email = v.trim_start_matches('<').trim_end_matches('>').to_string();
        } else if let Some(v) = l.strip_prefix("author-time ") {
            current.when = v.parse().unwrap_or(0);
        } else if let Some(v) = l.strip_prefix("summary ") {
            current.summary = v.to_string();
        }
    }
    out
}

/// Downloads MinGit (Windows only), checks it and unpacks it into Kiln's data folder, in the background.
pub fn download(ctx: &egui::Context) {
    if matches!(state(), State::Downloading(_) | State::Ready(_)) {
        return;
    }
    set_state(State::Downloading(0.0));
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let next = match fetch_mingit(&ctx) {
            Ok(()) => probe(),
            Err(e) => State::Failed(format!("{e:#}")),
        };
        set_state(next);
        ctx.request_repaint();
    });
}

fn fetch_mingit(ctx: &egui::Context) -> Result<()> {
    let dir = mingit_dir().context("Kiln has no data folder")?;
    let mut resp = ureq::get(MINGIT_URL).header("User-Agent", "kiln").call().context("The download failed")?;
    let total = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let mut body = resp.body_mut().with_config().limit(1 << 30).reader();
    let (mut data, mut buf) = (Vec::new(), vec![0u8; 1 << 16]);
    loop {
        let n = body.read(&mut buf).context("The download failed")?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        if total > 0 {
            let p = (data.len() as u64 * 1000 / total).min(1000) as u32;
            set_state(State::Downloading(p as f32 / 1000.0));
            ctx.request_repaint();
        }
    }
    let got: String = crate::util::text::sha256_hex(&data);
    if got != MINGIT_SHA256 {
        bail!("The download is damaged (its checksum does not match). Try again.");
    }
    let part = dir.with_extension("part");
    let _ = std::fs::remove_dir_all(&part);
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data)).context("The download is not a zip file")?;
    zip.extract(&part).context("Could not unpack git")?;
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&part, &dir).context("Could not install git")?;
    Ok(())
}

#[cfg(test)]
#[path = "../../tests/unit/platform/git/tests.rs"]
mod tests;
