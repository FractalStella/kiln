//! What is dropped on Kiln's windows, where the interface does not hear all of it.
//!
//! - **Wayland**: it hears nothing.
//! - **Windows**: it hears only of files. A picture from a web browser comes as its pixels or as a link.
//! - **X11**: it hears of files, and this adds nothing.
//!
//! This only reads. `kiln_saving::brought` makes files of pixels and links.
use crate::window::{Host, Screen};
use percent_encoding::percent_decode_str;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use url::Url;

#[cfg(target_os = "linux")]
mod wayland;
#[cfg(windows)]
mod windows;

/// The most bytes that a drop can have. A bigger one is refused, not cut.
const MOST: usize = 64 << 20;

/// What was dropped.
#[derive(Clone, Debug, PartialEq)]
pub enum Dropped {
    Files(Vec<PathBuf>),
    /// The bytes of a picture file, with the name it had. That can be empty.
    Picture {
        bytes: Vec<u8>,
        name: String,
    },
    /// A link, or a piece of a web page.
    Text(String),
}

/// What happens over a window.
#[derive(Clone, Debug, PartialEq)]
pub enum Drag {
    /// Something that Kiln takes came over it.
    Over,
    /// It left, or was dropped.
    Gone,
    Dropped(Dropped),
    /// Something was dropped that could not be read.
    Unreadable,
}

/// Reads the drops. Drop it before the windows close.
pub struct Drops {
    drags: Receiver<(usize, Drag)>,
    #[cfg(windows)]
    targets: windows::Targets,
    /// The windows it knows.
    #[cfg(target_os = "linux")]
    known: Vec<usize>,
    #[cfg(target_os = "linux")]
    reading: crate::wayland::Reading<wayland::Reader>,
}

impl Drops {
    /// Begins to read. None where the interface hears of the drops by itself.
    pub fn start(screen: Screen, host: Arc<dyn Host>) -> Option<Drops> {
        let (to, drags) = channel();
        #[cfg(target_os = "linux")]
        return Some(Drops { drags, known: vec![], reading: wayland::start(screen, to, host)? });
        #[cfg(windows)]
        return matches!(screen, Screen::Windows).then(|| Drops { drags, targets: windows::Targets::new(to, host) });
    }

    /// Takes the drops of the windows that are new in this list of all open ones. Call it in every frame, on the thread of
    /// the windows.
    pub fn watch(&mut self, windows: &[usize]) {
        #[cfg(windows)]
        self.targets.watch(windows);
        #[cfg(target_os = "linux")]
        if self.known != windows {
            if windows.iter().any(|window| !self.known.contains(window)) {
                self.reading.call();
            }
            self.known = windows.to_vec();
        }
    }

    /// What happened since the last call, and over which window.
    pub fn drags(&self) -> impl Iterator<Item = (usize, Drag)> {
        self.drags.try_iter()
    }
}

/// The files on this computer in a list of addresses (`text/uri-list`), as file managers give it. Empty when one of them is
/// something else: the list of a browser names web pages.
pub fn files_in(list: &str) -> Vec<PathBuf> {
    let addresses = list.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#'));
    let file = |address: &str| Url::parse(address).ok().filter(|url| url.scheme() == "file")?.to_file_path().ok();
    let files: Option<Vec<PathBuf>> = addresses.map(file).collect();
    files.unwrap_or_default()
}

/// The name of the file that a link leads to. Empty when it has none.
pub fn name_in(link: &str) -> String {
    let link = Url::parse(link.lines().next().unwrap_or_default().trim());
    let name = link.ok().and_then(|url| url.path_segments()?.rfind(|part| !part.is_empty()).map(str::to_owned));
    percent_decode_str(&name.unwrap_or_default()).decode_utf8_lossy().into_owned()
}

/// Text in UTF-16, up to its first zero: how Windows and Firefox send it.
pub fn utf16(bytes: &[u8]) -> String {
    let letters: Vec<u16> = bytes.as_chunks().0.iter().map(|two| u16::from_le_bytes(*two)).take_while(|letter| *letter != 0).collect();
    String::from_utf16_lossy(&letters)
}

/// The name of the first file in what Windows calls a `FileGroupDescriptorW`: a count of 4 bytes, then for each file 72
/// bytes and a name of 260 letters.
pub fn first_name(group: &[u8]) -> String {
    group.get(76..76 + 520).map(utf16).unwrap_or_default()
}
