//! Kiln's windows as the system knows them, for what reads them beside the interface: [`crate::pen`], [`crate::drops`] and
//! [`crate::shutdown`].
//!
//! A window is told by a number: its `wl_surface` on Wayland, its `HWND` on Windows, its id on X11.
use std::ffi::c_void;
use std::ptr::NonNull;

/// The window system that Kiln draws on, with what is needed to talk to it.
#[derive(Clone, Copy, Debug)]
pub enum Screen {
    /// The `wl_display` that Kiln's own windows use.
    Wayland(NonNull<c_void>),
    Windows,
    X11,
    /// None, in a test: nothing is read.
    Other,
}

/// What a reader asks of the interface. It is called from other threads.
pub trait Host: Send + Sync + 'static {
    /// Whether this window is one of Kiln's, and not a part of its frame that the system draws.
    fn has(&self, window: usize) -> bool;
    /// Draws this window again: something happened on it.
    fn draw(&self, window: usize);
}
