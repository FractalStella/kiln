#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs {
    pub use kiln_rs::tabs::*;
    #[path = "../../../../src/modules/font.rs"]
    pub mod font;
}

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export {
        abi: kiln_rs::plugins::ABI,
        module: "fonts",
        tabs: vec![("font", |g, rs| {
            let _ = (&g, &rs);
            tabs::font::new(g, rs)
        })],
    }
}
