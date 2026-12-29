//! The code editor: a text with several carets and its undo, the colours of each language, and the editor on screen.
//! It reads no file, runs no git and knows no language server: a module gives it marks, mistakes and suggestions.
pub mod bar;
mod brackets;
pub mod colours;
pub mod find;
mod fold;
pub mod language;
pub mod letters;
pub mod marks;
pub mod moves;
pub mod read;
pub mod spelling;
pub mod suggest;
pub mod text;
pub mod tips;
pub mod typing;
pub mod view;

pub use marks::Marks;
pub use text::Text;
pub use view::{Editor, Look, Seen};
