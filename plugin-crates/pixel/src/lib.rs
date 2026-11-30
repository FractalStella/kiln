#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs {
    pub use kiln_rs::tabs::*;
    #[path = "../../../../src/modules/pixel.rs"]
    pub mod pixel;
}

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export {
        abi: kiln_rs::plugins::ABI,
        module: "pixel",
        tabs: vec![("pixel", |g, rs| {
            let _ = (&g, &rs);
            tabs::pixel::new()
        })],
    }
}
