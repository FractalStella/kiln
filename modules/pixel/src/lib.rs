//! Kiln pixel: the module file. Its source lives with the engine (`src/tabs/pixel.rs`) so the all-in-one build and this file are the
//! same code; this crate only gives that code the engine under the names it expects and exports the entry point.
#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs { pub use kiln_rs::tabs::*; #[path = "../../../../src/tabs/pixel.rs"] pub mod pixel; }

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export { abi: kiln_rs::plugins::ABI, module: "pixel", tabs: vec![("pixel", |g, rs| { let _ = (&g, &rs); tabs::pixel::new() })] }
}
