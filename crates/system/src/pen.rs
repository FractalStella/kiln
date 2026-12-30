//! Pens of graphics tablets, where the interface does not hear all they say.
//!
//! - **Wayland**: it hears nothing of a pen, so [`Pens`] reads it on Kiln's own connection. `kiln_work::pen` makes the same
//!   events of it that a mouse gives.
//! - **Windows and X11**: it hears where the pen is and how hard it presses. This adds how it leans.
//!
//! The lean and the turn are kept as they were last ([`lean`], [`barrel`]), not for each point of a stroke: a hand changes
//! them slowly next to how often a brush draws.
use crate::window::{Host, Screen};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};

#[cfg(target_os = "linux")]
mod wayland;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
mod x11;

/// How a pen leans.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lean {
    /// From 0, upright, to 1, flat on the tablet.
    pub tilt: f32,
    /// The side it leans to, in radians on the screen: 0 is right, and it goes clockwise.
    pub side: f32,
}

/// What some pens tell besides.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Barrel {
    /// How far it is turned about itself, from 0 to 1.
    pub turn: Option<f32>,
    /// The wheel of an airbrush, from 0 to 1.
    pub wheel: Option<f32>,
}

/// What the pen said last.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Said {
    /// To the right and towards the user, in degrees from upright.
    tilt: Option<(f32, f32)>,
    barrel: Barrel,
}

static SAID: Mutex<Said> = Mutex::new(Said { tilt: None, barrel: Barrel { turn: None, wheel: None } });

/// Changes what the pen said last.
fn say(change: impl FnOnce(&mut Said)) {
    change(&mut SAID.lock().unwrap_or_else(PoisonError::into_inner));
}

/// How the pen leans now. None for a mouse, and for a pen that does not tell.
pub fn lean() -> Option<Lean> {
    SAID.lock().unwrap_or_else(PoisonError::into_inner).tilt.map(|(x, y)| lean_of(x, y))
}

/// How the pen is turned now, and where its wheel is.
pub fn barrel() -> Barrel {
    SAID.lock().unwrap_or_else(PoisonError::into_inner).barrel
}

/// The lean of a pen that is tilted by `x` degrees to the right and by `y` towards the user (-90 to 90). An upright one
/// leans to no side: that is 0.
pub fn lean_of(x: f32, y: f32) -> Lean {
    let slope = |degrees: f32| degrees.clamp(-89.9, 89.9).to_radians().tan();
    let (x, y) = (slope(x), slope(y));
    let steep = x.hypot(y);
    let side = if steep < 1e-4 { 0.0 } else { y.atan2(x) };
    Lean { tilt: (steep.atan() / std::f32::consts::FRAC_PI_2).clamp(0.0, 1.0), side }
}

/// A button on the side of a pen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Lower,
    Upper,
}

/// What a pen said at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PenFrame {
    /// The window it is over.
    pub window: usize,
    /// The end of the pen that said it: the tip, the eraser, or those of a second tablet. Each goes its own way.
    pub end: u32,
    /// In points of the window, before the size of the interface.
    pub at: Option<(f32, f32)>,
    /// From 0 to 1.
    pub pressure: Option<f32>,
    /// It touched the tablet, or was lifted.
    pub touches: Option<bool>,
    pub buttons: Vec<(Button, bool)>,
    /// It left the window, or is too far from the tablet.
    pub gone: bool,
}

/// Reads the pens. Drop it before the windows close.
pub struct Pens {
    frames: Receiver<PenFrame>,
    /// The windows it listens to.
    known: Vec<usize>,
    reader: Reader,
}

/// How the pens are read here.
#[cfg(target_os = "linux")]
enum Reader {
    Wayland { _reading: crate::wayland::Reading<wayland::Reader> },
    X11(x11::Reader),
}

/// How the pens are read here: each window hears them.
#[cfg(windows)]
struct Reader;

impl Pens {
    /// Begins to read. None when there is nothing to read.
    pub fn start(screen: Screen, host: Arc<dyn Host>) -> Option<Pens> {
        let (to, frames) = channel();
        #[cfg(target_os = "linux")]
        let reader = match screen {
            Screen::Wayland(_) => Reader::Wayland { _reading: wayland::start(screen, to, host)? },
            Screen::X11 => Reader::X11(x11::Reader::start()?),
            _ => return None,
        };
        #[cfg(windows)]
        let reader = {
            let _ = (to, host);
            matches!(screen, Screen::Windows).then_some(Reader)?
        };
        Some(Pens { frames, known: vec![], reader })
    }

    /// Listens to the windows that are new in this list of all open ones. Call it in every frame, on the thread of the
    /// windows. Wayland does not need it.
    pub fn watch(&mut self, windows: &[usize]) {
        for window in windows.iter().filter(|window| !self.known.contains(window)) {
            self.reader.watch(*window);
        }
        self.known = windows.to_vec();
    }

    /// What the pens said since the last call.
    pub fn frames(&self) -> impl Iterator<Item = PenFrame> {
        self.frames.try_iter()
    }
}

impl Reader {
    #[cfg(target_os = "linux")]
    fn watch(&self, window: usize) {
        if let Reader::X11(reader) = self {
            reader.watch(window);
        }
    }

    #[cfg(windows)]
    fn watch(&self, window: usize) {
        windows::watch(window);
    }
}
