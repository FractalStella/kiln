//! Starts Kiln. Everything is in the library, where tests reach it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    kiln_program::start::run(std::env::args_os().skip(1).collect())
}
