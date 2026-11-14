//! Kiln scribe: the module file. Its source lives with the engine (`src/tabs/office/scribe.rs`) so the all-in-one build and this file are the
//! same code; this crate only gives that code the engine under the names it expects and exports the entry point.
#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs { pub use kiln_rs::tabs::*; pub mod office { pub use kiln_rs::tabs::office::*; #[path = "../../../../../src/tabs/office/scribe.rs"] pub mod scribe; } }

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export { abi: kiln_rs::plugins::ABI, module: "scribe", tabs: vec![("scribe", |g, rs| { let _ = (&g, &rs); tabs::office::scribe::new() })] }
}
