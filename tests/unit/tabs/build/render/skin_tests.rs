    #[test] fn skin_wgsl_validates() {
        let m = naga::front::wgsl::parse_str(include_str!("../../../../../src/tabs/build/shaders/skin.wgsl")).expect("parse");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).expect("validate");
    }
