//! Downloads a file.

use std::fmt;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel};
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
    /// The size of all files together, when one job gets several. 0 when it gets one.
    expected: AtomicU64,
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

    /// Tells whether the job was asked to stop.
    pub fn is_stopped(&self) -> bool {
        self.stop.load(Relaxed)
    }

    pub(crate) fn check(&self) -> Result<()> {
        if self.is_stopped() { Err(Error::Stopped) } else { Ok(()) }
    }

    /// The file is here. What follows cannot be counted.
    pub(crate) fn unpack(&self) {
        self.unpacking.store(true, Relaxed);
    }

    /// Counts the files that follow as one, so that the bar fills once for all of them. `total` is their size together.
    pub fn expect(&self, total: u64) {
        self.got.store(0, Relaxed);
        self.total.store(total, Relaxed);
        self.expected.store(total, Relaxed);
    }

    /// Begins to count a file of this size, 0 when the server does not say.
    fn start(&self, total: u64) {
        self.unpacking.store(false, Relaxed);
        let mut speed = self.speed.lock().unwrap_or_else(PoisonError::into_inner);
        if self.expected.load(Relaxed) == 0 {
            self.got.store(0, Relaxed);
            self.total.store(total, Relaxed);
            speed.now = None;
        }
        speed.since = Some((Instant::now(), self.got.load(Relaxed)));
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

/// What the thread that listens to the server passes on.
enum Heard {
    /// The answer began. The size is 0 when the server does not say.
    Size(u64),
    Bytes(Vec<u8>),
    End,
}

/// Downloads a file to `to`, in a folder that exists. The file appears there only when it is whole and checked.
pub fn get(source: &Source, to: &Path, progress: &Progress) -> Result<()> {
    progress.start(0);
    // The server is heard from a thread of its own, so that Kiln can stop waiting for it.
    let (send, heard) = sync_channel(16);
    let asked = source.clone();
    thread::spawn(move || {
        if let Err(e) = listen(&asked, &send) {
            let _ = send.send(Err(e));
        }
    });

    let mut file = NamedTempFile::new_in(to.parent().unwrap_or(Path::new(".")))?;
    let mut digest = Sha256::new();
    let mut last = Instant::now();
    loop {
        progress.check()?;
        match heard.recv_timeout(LOOK) {
            Ok(Ok(Heard::Size(total))) => progress.start(total),
            Ok(Ok(Heard::Bytes(bytes))) => {
                file.write_all(&bytes)?;
                digest.update(&bytes);
                progress.add(bytes.len());
            }
            Ok(Ok(Heard::End)) => break,
            Ok(Err(e)) => return Err(e),
            Err(RecvTimeoutError::Timeout) if last.elapsed() < PATIENCE => continue,
            Err(_) => return Err(Error::Failed("The server does not answer".into())),
        }
        last = Instant::now();
    }
    let sha256 = format!("{:x}", digest.finalize());
    if source.sha256.as_ref().is_some_and(|right| !right.eq_ignore_ascii_case(&sha256)) {
        return Err(Error::Damaged);
    }
    // Without this, a computer that goes off soon after could leave a file with holes.
    file.as_file().sync_all()?;
    file.persist(to).map_err(|e| Error::from(e.error))?;
    Ok(())
}

/// Asks the server for the file, and passes on what it sends until nobody wants it any more.
fn listen(source: &Source, send: &SyncSender<Result<Heard>>) -> Result<()> {
    let request = ureq::get(&source.url).header("User-Agent", "kiln").config();
    let request = request.https_only(source.sha256.is_none()).timeout_connect(Some(PATIENCE)).timeout_recv_response(Some(PATIENCE));
    // Only so that this thread ends one day when the server falls silent: `get` gives up long before.
    let request = request.timeout_recv_body(Some(Duration::from_secs(24 * 3600))).build();
    let answer = request.call().map_err(|e| Error::Failed(format!("The download failed ({e})")))?;
    let mut body = answer.into_body();
    if send.send(Ok(Heard::Size(body.content_length().unwrap_or(0)))).is_err() {
        return Ok(());
    }
    let mut reader = body.with_config().limit(source.most).reader();
    loop {
        let mut bytes = vec![0; 1 << 16];
        let size = reader.read(&mut bytes).map_err(|e| Error::Failed(format!("The download stopped halfway ({e})")))?;
        bytes.truncate(size);
        let heard = if size == 0 { Heard::End } else { Heard::Bytes(bytes) };
        if send.send(Ok(heard)).is_err() || size == 0 {
            return Ok(());
        }
    }
}
