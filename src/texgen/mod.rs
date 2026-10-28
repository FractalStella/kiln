//! Shared "texture lab" for the GENERATE, PATTERNS and NODES workspaces: GPU generators/filters, animated-preview + node-graph compiler, and the egui UI toolkit.
pub mod anim;
pub mod cube;
pub mod animenc;
pub mod defs;
pub mod lab;
pub mod post;
pub mod ui;
pub use lab::{AnimDraw, Family, Lab, LabTex};

#[cfg(test)]
mod tests;
