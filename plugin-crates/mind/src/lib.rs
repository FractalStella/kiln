#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs {
    pub use kiln_rs::tabs::*;
    pub mod desk {
        pub use kiln_rs::tabs::desk::*;
        #[path = "../../../../../src/modules/desk/mind.rs"]
        pub mod mind;
    }
}

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export {
        abi: kiln_rs::plugins::ABI,
        module: "mind",
        tabs: vec![("mind", |g, rs| {
            let _ = (&g, &rs);
            tabs::desk::mind::new()
        })],
    }
}
