#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs {
    pub use kiln_rs::tabs::*;
    pub mod office {
        pub use kiln_rs::tabs::office::*;
        #[path = "../../../../../src/modules/office/scribe.rs"]
        pub mod scribe;
    }
}

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export {
        abi: kiln_rs::plugins::ABI,
        module: "scribe",
        tabs: vec![("scribe", |g, rs| {
            let _ = (&g, &rs);
            tabs::office::scribe::new()
        })],
    }
}
