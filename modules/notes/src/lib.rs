//! Kiln notes: the module file. Its source lives with the engine (`src/tabs/desk/notes.rs`) so the all-in-one build and this file are the
//! same code; this crate only gives that code the engine under the names it expects and exports the entry point.
#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs { pub use kiln_rs::tabs::*; pub mod desk { pub use kiln_rs::tabs::desk::*; #[path = "../../../../../src/tabs/desk/notes.rs"] pub mod notes; } }

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export { abi: kiln_rs::plugins::ABI, module: "notes", tabs: vec![("notes", |g, rs| { let _ = (&g, &rs); tabs::desk::notes::new() })] }
}
