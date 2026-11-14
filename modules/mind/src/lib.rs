//! Kiln mind: the module file. Its source lives with the engine (`src/tabs/desk/mind.rs`) so the all-in-one build and this file are the
//! same code; this crate only gives that code the engine under the names it expects and exports the entry point.
#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs { pub use kiln_rs::tabs::*; pub mod desk { pub use kiln_rs::tabs::desk::*; #[path = "../../../../../src/tabs/desk/mind.rs"] pub mod mind; } }

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export { abi: kiln_rs::plugins::ABI, module: "mind", tabs: vec![("mind", |g, rs| { let _ = (&g, &rs); tabs::desk::mind::new() })] }
}
