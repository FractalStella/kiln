//! Every control Kiln has, drawn and working in one way. A screen uses these and never egui's own controls, so how a
//! control looks or behaves is changed here once. How each looks in each state comes from `kiln_look`.
//!
//! - Every control has a name, which screen readers say, and the ways to say what it does and why it is off
//!   ([`Button::tip`], [`Button::on_if`], [`Button::why_off`]) are the same for all.
//! - Nothing moves or changes size when it is hovered, pressed, chosen or renamed.
//! - `examples/gallery.rs` shows them all: `cargo run -p kiln_controls --example gallery`.

pub mod button;
pub mod by_hand;
pub mod chip;
pub mod choice;
pub mod colour;
pub mod date;
pub mod dialog;
pub mod drop_down;
pub mod field;
pub mod keyboard;
pub mod list;
pub mod menu;
pub mod message;
pub mod number;
pub mod person;
pub mod property;
pub mod scroll;
pub mod section;
pub mod slider;
mod steady;
pub mod tabs;
pub mod text;
pub mod tick;
pub mod tip;
pub mod vector;
pub mod window;

pub use button::Button;
pub use dialog::{Answer, Dialog};
pub use drop_down::DropDown;
pub use field::Field;
pub use number::Number;
pub use property::Property;
pub use section::Fold;
pub use slider::Slider;
pub use tick::{Round, Tick};
pub use vector::Vector;
pub use window::Window;
