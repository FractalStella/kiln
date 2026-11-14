//! Kiln present: the module file. Its source lives with the engine (`src/tabs/office/present.rs`) so the all-in-one build and this file are the
//! same code; this crate only gives that code the engine under the names it expects and exports the entry point.
#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs { pub use kiln_rs::tabs::*; pub mod office { pub use kiln_rs::tabs::office::*; #[path = "../../../../../src/tabs/office/present.rs"] pub mod present; } }

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export { abi: kiln_rs::plugins::ABI, module: "present", tabs: vec![("present", |g, rs| { let _ = (&g, &rs); tabs::office::present::new() })] }
}
