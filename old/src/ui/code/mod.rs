// The editor is in crates/code. What is left goes with the Code module and the languages: the terminal, the help pages,
// extracting a function, debugger calls, the names in a file. The shader picture goes with Forge, other editors with Kiln's
// window. Blame and changed lines are in crates/git and crates/base.
pub mod debug;
pub mod external;
pub mod outline;
pub mod refactor;
pub mod reference;
pub mod shader_preview;
pub mod terminal;

#[cfg(test)]
#[path = "../../../tests/unit/ui/code/edits/tests.rs"]
mod edit_tests;
