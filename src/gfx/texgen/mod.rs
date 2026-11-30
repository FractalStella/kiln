pub mod anim;
pub mod animenc;
pub mod cube;
pub mod defs;
pub mod lab;
pub mod post;
pub mod ui;
pub use lab::{AnimDraw, Family, Lab, LabTex};

#[cfg(test)]
#[path = "../../../tests/unit/gfx/texgen/tests.rs"]
mod tests;
