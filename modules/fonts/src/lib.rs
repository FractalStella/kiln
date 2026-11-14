//! Kiln fonts: the module file. Its source lives with the engine (`src/tabs/font.rs`) so the all-in-one build and this file are the
//! same code; this crate only gives that code the engine under the names it expects and exports the entry point.
#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs { pub use kiln_rs::tabs::*; #[path = "../../../../src/tabs/font.rs"] pub mod font; }

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export { abi: kiln_rs::plugins::ABI, module: "fonts", tabs: vec![("font", |g, rs| { let _ = (&g, &rs); tabs::font::new(g, rs) })] }
}
