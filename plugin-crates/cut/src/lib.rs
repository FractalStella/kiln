#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs {
    pub use kiln_rs::tabs::*;
    #[path = "../../../../src/modules/cut.rs"]
    pub mod cut;
}

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export {
        abi: kiln_rs::plugins::ABI,
        module: "cut",
        tabs: vec![("cut", |g, rs| {
            let _ = (&g, &rs);
            tabs::cut::new()
        })],
    }
}
