//! Downloads a file.

use std::fmt;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

/// A server that says nothing for this long is not coming back.
const PATIENCE: Duration = Duration::from_secs(60);
/// How long a download can go on after the user stopped it.
const LOOK: Duration = Duration::from_millis(100);
/// After this long without a byte, the time left is not known any more.
const SILENT: Duration = Duration::from_secs(5);
/// The longest time left that is told, in seconds: a day.
const MOST_LEFT: f64 = 24.0 * 3600.0;

/// A file on a server.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub url: String,
    /// The SHA-256 of the file. Without one, only a safe address (https) is used.
    pub sha256: Option<String>,
    /// The most bytes to take, so that a wrong answer never fills the disk.
    pub most: u64,
}

/// How far a job is, for the window that shows it. The window can also stop the job.
#[derive(Debug, Default)]
pub struct Progress {
    got: AtomicU64,
    total: AtomicU64,
    stop: AtomicBool,
    unpacking: AtomicBool,
    speed: Mutex<Speed>,
}

/// How fast a download goes.
#[derive(Debug, Default)]
struct Speed {
    /// When the last measure began, and how much had come by then.
    since: Option<(Instant, u64)>,
    /// Bytes in a second, over about the last ten seconds.
    now: Option<f64>,
}

impl Progress {
    /// From 0 to 1. None while the size is not known.
    pub fn fraction(&self) -> Option<f32> {
        let total = self.total.load(Relaxed);
        (total > 0).then(|| (self.got.load(Relaxed) as f32 / total as f32).min(1.0))
    }

    /// How long the download still takes at its speed of now. None in the first seconds, while the size is not known, and
    /// when nothing arrives.
    pub fn time_left(&self) -> Option<Duration> {
        let (got, total) = (self.got.load(Relaxed), self.total.load(Relaxed));
        let speed = self.speed.lock().unwrap_or_else(PoisonError::into_inner);
        let (since, now) = (speed.since?.0, speed.now?);
        let silent = since.elapsed() > SILENT;
        (total > 0 && !silent && !self.is_unpacking())
            .then(|| Duration::from_secs_f64((total.saturating_sub(got) as f64 / now).min(MOST_LEFT)))
    }

    /// Tells whether the file is here, and is being unpacked and tried.
    pub fn is_unpacking(&self) -> bool {
        self.unpacking.load(Relaxed)
    }

    /// Asks the job to stop. It leaves nothing behind.
    pub fn stop(&self) {
        self.stop.store(true, Relaxed);
    }

    pub(crate) fn check(&self) -> Result<()> {
        if self.stop.load(Relaxed) { Err(Error::Stopped) } else { Ok(()) }
    }

    /// The file is here. What follows cannot be counted.
    pub(crate) fn unpack(&self) {
        self.unpacking.store(true, Relaxed);
    }

    /// Begins to count a file of this size, 0 when the server does not say.
    fn start(&self, total: u64) {
        self.unpacking.store(false, Relaxed);
        self.got.store(0, Relaxed);
        self.total.store(total, Relaxed);
        *self.speed.lock().unwrap_or_else(PoisonError::into_inner) = Speed { since: Some((Instant::now(), 0)), now: None };
    }

    /// Counts what arrived, and measures the speed once in a second. A new measure weighs little, so that the time left
    /// does not jump about.
    fn add(&self, bytes: usize) {
        let got = self.got.fetch_add(bytes as u64, Relaxed) + bytes as u64;
        let mut speed = self.speed.lock().unwrap_or_else(PoisonError::into_inner);
        let Some((since, before)) = speed.since else { return };
        let seconds = since.elapsed().as_secs_f64();
        if seconds >= 1.0 {
            let measured = (got - before) as f64 / seconds;
            // A pause counts for as long as it was.
            let weight = 1.0 - 0.9_f64.powf(seconds);
            speed.now = Some(speed.now.map_or(measured, |now| now + (measured - now) * weight));
            speed.since = Some((Instant::now(), got));
        }
    }
}

/// Why there is no file.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The user stopped it.
    Stopped,
    /// What came is not the file that was asked for.
    Damaged,
    /// Anything else, in words.
    Failed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::Stopped => write!(f, "The download was stopped"),
            Error::Damaged => write!(f, "The download is damaged, so it was not used. Try again"),
            Error::Failed(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        Error::Failed(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Downloads a file to `to`, in a folder that exists. The file appears there only when it is whole and checked.
pub fn get(source: &Source, to: &Path, progress: &Progress) -> Result<()> {
    let lost = |e: ureq::Error| Error::Failed(format!("The download failed ({e})"));
    let request = ureq::get(&source.url).header("User-Agent", "kiln").config();
    let request = request.https_only(source.sha256.is_none()).timeout_connect(Some(PATIENCE)).timeout_recv_response(Some(PATIENCE)).build();
    let answer = request.call().map_err(lost)?;
    let mut body = answer.into_body();
    progress.start(body.content_length().unwrap_or(0));

    // The server is read from a thread of its own, so that Kiln can stop waiting for it.
    let (send, parts) = sync_channel(16);
    let limit = source.most;
    thread::spawn(move || {
        let mut reader = body.with_config().limit(limit).reader();
        loop {
            let mut part = vec![0; 1 << 16];
            let read = reader.read(&mut part).map(|size| {
                part.truncate(size);
                part
            });
            let last = !matches!(&read, Ok(part) if !part.is_empty());
            if send.send(read).is_err() || last {
                return;
            }
        }
    });

    let mut file = NamedTempFile::new_in(to.parent().unwrap_or(Path::new(".")))?;
    let mut digest = Sha256::new();
    let mut heard = Instant::now();
    loop {
        progress.check()?;
        let part = match parts.recv_timeout(LOOK) {
            Ok(part) => part.map_err(|e| Error::Failed(format!("The download stopped halfway ({e})")))?,
            Err(RecvTimeoutError::Timeout) if heard.elapsed() < PATIENCE => continue,
            Err(_) => return Err(Error::Failed("The server stopped answering".into())),
        };
        if part.is_empty() {
            break;
        }
        heard = Instant::now();
        file.write_all(&part)?;
        digest.update(&part);
        progress.add(part.len());
    }
    let sha256 = format!("{:x}", digest.finalize());
    if source.sha256.as_ref().is_some_and(|right| !right.eq_ignore_ascii_case(&sha256)) {
        return Err(Error::Damaged);
    }
    file.persist(to).map_err(|e| Error::from(e.error))?;
    Ok(())
}
