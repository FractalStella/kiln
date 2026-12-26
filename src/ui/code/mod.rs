pub mod brackets;
pub mod carets;
pub mod debug;
pub mod drag;
pub mod external;
pub mod find;
pub mod fold;
pub mod git;
pub mod highlight;
pub mod keys;
pub mod outline;
pub mod refactor;
pub mod reference;
pub mod shader_preview;
pub mod spelling;
pub mod syntax;
pub mod terminal;
pub mod text;
pub mod view;
pub mod widget;

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/edits/tests.rs"]
mod edit_tests;
