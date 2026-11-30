#![allow(dead_code)]
pub use kiln_rs::*;
pub mod tabs {
    pub use kiln_rs::tabs::*;
    pub mod office {
        pub use kiln_rs::tabs::office::*;
        #[path = "../../../../../src/modules/office/present.rs"]
        pub mod present;
    }
}

#[unsafe(no_mangle)]
pub fn kiln_module() -> kiln_rs::plugins::Export {
    kiln_rs::plugins::Export {
        abi: kiln_rs::plugins::ABI,
        module: "present",
        tabs: vec![("present", |g, rs| {
            let _ = (&g, &rs);
            tabs::office::present::new()
        })],
    }
}
