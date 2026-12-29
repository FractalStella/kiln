//! Every control Kiln has, drawn and working in one way. A screen uses these and never egui's own controls, so how a
//! control looks or behaves is changed here once. How each looks in each state comes from `kiln_look`.
//!
//! - Every control has a name, which screen readers say. What it does and why it is off are said in one way
//!   ([`Button::tip`], [`Button::on_if`], [`Button::why_off`]); a control made of several (a row of choices, a vector, a
//!   date) is switched off with [`tip::group_on_if`], which asks for the reason too.
//! - Nothing moves or changes size when it is hovered, pressed, chosen or renamed.
//! - **A new control also goes in the gallery** (`crates/gallery`), the page where all of them can be tried. A test there
//!   fails until it does. `cargo run -p kiln_gallery --example gallery` opens it.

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
pub mod steady;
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
