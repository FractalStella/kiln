//! Everything that talks to the computer: other programs, the clipboard, work on threads of its own, and what the
//! interface does not hear from the system by itself (pens, controllers, drops, the system shutting down).

pub mod background;
pub mod clipboard;
pub mod controllers;
pub mod drops;
pub mod editors;
pub mod pen;
pub mod programs;
pub mod shutdown;
#[cfg(target_os = "linux")]
mod wayland;
pub mod window;
