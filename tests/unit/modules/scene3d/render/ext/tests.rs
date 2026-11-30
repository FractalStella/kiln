use super::*;
fn validate(src: &str) -> Result<(), String> {
    let full = format!("{}\n{}", include_str!("../../../../../../src/modules/scene3d/shaders/common.wgsl"), src);
    let m = naga::front::wgsl::parse_str(&full).map_err(|e| e.emit_to_string(&full))?;
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&m)
        .map_err(|e| format!("{e:?}"))?;
    Ok(())
}
#[test]
fn shader_materials_validate_for_every_preset_and_effect() {
    for (k, _) in shaders::PRESETS {
        let d = ShaderDef::new(k, k);
        let w = shaders::build_wgsl(&d);
        let s = transform_shader(&w.src);
        assert!(s.contains("var<private> U"), "{k}");
        validate(&s).unwrap_or_else(|e| panic!("{k}: {e}\n{s}"));
    }
    for ef in shaders::effects() {
        for lit in [false, true] {
            let mut d = ShaderDef::new("one", "plain");
            d.set(ef.key, "on", true.into());
            d.set("base", "unshaded", (!lit).into());
            d.set("base", "alpha", "blend".into());
            let s = transform_shader(&shaders::build_wgsl(&d).src);
            validate(&s).unwrap_or_else(|e| panic!("{}: {e}\n{s}", ef.key));
        }
    }
    let mut d = ShaderDef::new("all", "psx");
    for ef in shaders::effects() {
        d.set(ef.key, "on", true.into());
    }
    d.set("base", "unshaded", false.into());
    d.set("base", "alpha", "cutout".into());
    let s = transform_shader(&shaders::build_wgsl(&d).src);
    validate(&s).unwrap_or_else(|e| panic!("all: {e}\n{s}"));
}
#[test]
fn animated_texture_scene_shader_validates() {
    let mut n = 0;
    for (k, _, _) in tanim::EFFECTS.iter().skip(1) {
        let o = tanim::QuickOpts { kind: (*k).into(), ..Default::default() };
        let g = tanim::build_quick(&o).expect(k);
        let (eval, params) = g.compile().expect(k);
        assert_eq!(params.len(), 256);
        validate(&anim_scene_src(&eval)).unwrap_or_else(|e| panic!("{k}: {e}"));
        n += 1;
    }
    assert!(n >= 3);
}
#[test]
fn helper_shaders_validate() {
    for (n, s) in [
        ("outline", include_str!("../../../../../../src/modules/scene3d/shaders/outline.wgsl")),
        ("objpick", include_str!("../../../../../../src/modules/scene3d/shaders/objpick.wgsl")),
    ] {
        validate(s).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    let m = naga::front::wgsl::parse_str(include_str!("../../../../../../src/modules/scene3d/shaders/paint.wgsl")).unwrap();
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap();
}
