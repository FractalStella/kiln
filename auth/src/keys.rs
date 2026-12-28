//! Keeps keys in the password store of the computer: Credential Manager on Windows, GNOME Keyring or KWallet on Linux.

use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use keyring::{Entry, Error, Result};

/// The key of itch.io, which puts games online there.
pub const ITCH: &str = "itch";

/// The name all of Kiln's keys are under in the store.
const SERVICE: &str = "kiln";
/// How long the store may take to answer. A locked one can wait for the user, and Kiln must not freeze.
const PATIENCE: Duration = Duration::from_secs(5);
/// How long to leave a store alone that did not answer.
const TRY_AGAIN: Duration = Duration::from_secs(120);

/// Where a key went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kept {
    /// In the password store of the computer.
    Saved,
    /// Nowhere: no store took it, so Kiln knows it only until it closes.
    UntilKilnCloses,
}

/// What Kiln remembers of a key, so that it does not ask the store each time.
enum Known {
    Key(String),
    None,
    /// The store did not answer, at this moment.
    Unreadable(Instant),
}

/// Saves a key.
pub fn save(name: &str, key: &str) -> Kept {
    known().insert(name.to_string(), Known::Key(key.to_string()));
    let key = key.to_string();
    // Read back, as a store can take a key without keeping it.
    match ask(name, move |entry| entry.set_password(&key).and_then(|()| Ok(entry.get_password()? == key))) {
        Some(Ok(true)) => Kept::Saved,
        _ => Kept::UntilKilnCloses,
    }
}

/// Reads a key. None when there is none, or when the store does not answer. The first time can take a few seconds, asking
/// again is quick.
pub fn read(name: &str) -> Option<String> {
    match known().get(name) {
        Some(Known::Key(key)) => return Some(key.clone()),
        Some(Known::None) => return None,
        Some(Known::Unreadable(at)) if at.elapsed() < TRY_AGAIN => return None,
        _ => {}
    }
    let found = match ask(name, Entry::get_password) {
        Some(Ok(key)) => Known::Key(key),
        Some(Err(Error::NoEntry)) => Known::None,
        _ => Known::Unreadable(Instant::now()),
    };
    let mut known = known();
    // The user can have signed in or out while the store was thinking: that is newer than its answer.
    if !matches!(known.get(name), Some(Known::Key(_) | Known::None)) {
        known.insert(name.to_string(), found);
    }
    if let Some(Known::Key(key)) = known.get(name) { Some(key.clone()) } else { None }
}

/// Takes a key out of the store. False when the store kept it, or did not answer: Kiln then forgets the key only until it
/// closes.
pub fn forget(name: &str) -> bool {
    known().insert(name.to_string(), Known::None);
    // A computer without a store has kept nothing.
    matches!(ask(name, Entry::delete_credential), Some(Ok(()) | Err(Error::NoEntry | Error::NoDefaultStore)))
}

/// What Kiln remembers of every key, by name.
fn known() -> MutexGuard<'static, HashMap<String, Known>> {
    static KNOWN: LazyLock<Mutex<HashMap<String, Known>>> = LazyLock::new(Mutex::default);
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Asks the store something about a key. None when it does not answer in time.
fn ask<T: Send + 'static>(name: &str, question: impl FnOnce(&Entry) -> Result<T> + Send + 'static) -> Option<Result<T>> {
    type Question = Box<dyn FnOnce() + Send>;
    // One thread asks everything, in order: a save that the store finishes late must not come after a newer `forget`.
    static QUESTIONS: LazyLock<Sender<Question>> = LazyLock::new(|| {
        let (sender, questions) = channel::<Question>();
        thread::spawn(move || questions.into_iter().for_each(|question| question()));
        sender
    });
    let (sender, answer) = channel();
    let name = name.to_string();
    let question = move || {
        // Nobody waits any more for an answer that comes too late.
        let _ = sender.send(Entry::new(SERVICE, &name).and_then(|entry| question(&entry)));
    };
    QUESTIONS.send(Box::new(question)).ok()?;
    answer.recv_timeout(PATIENCE).ok()
}
