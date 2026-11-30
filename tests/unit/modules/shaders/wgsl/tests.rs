use super::*;
fn validate(src: &str) -> Result<(), String> {
    let m = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&m)
        .map_err(|e| format!("{e:?}"))?;
    Ok(())
}
#[test]
fn presets_and_all_effect_combos_validate() {
    for (k, _) in PRESETS {
        let d = ShaderDef::new(k, k);
        let w = build_wgsl(&d);
        validate(&w.src).unwrap_or_else(|e| panic!("{k}: {e}\n{}", w.src));
    }
    for alpha in ["opaque", "cutout", "blend", "add"] {
        for lit in [false, true] {
            for mask in ["height", "vertex_red", "none"] {
                for cull in ["back", "none"] {
                    let mut d = ShaderDef::new("all", "psx");
                    for ef in effects() {
                        d.set(ef.key, "on", true.into());
                    }
                    d.set("base", "alpha", alpha.into());
                    d.set("base", "unshaded", (!lit).into());
                    d.set("wind", "mask", mask.into());
                    d.set("base", "cull", cull.into());
                    let w = build_wgsl(&d);
                    validate(&w.src).unwrap_or_else(|e| panic!("{alpha} {lit}: {e}\n{}", w.src));
                }
            }
        }
    }
    for ef in effects() {
        let mut d = ShaderDef::new("one", "plain");
        d.set(ef.key, "on", true.into());
        let w = build_wgsl(&d);
        validate(&w.src).unwrap_or_else(|e| panic!("{}: {e}\n{}", ef.key, w.src));
    }
}
#[test]
fn params_are_not_baked_into_the_module() {
    let mut d = ShaderDef::new("w", "water");
    let a = build_wgsl(&d).key();
    d.set("wave", "amp", 1.5.into());
    d.set("uv_anim", "scroll", serde_json::json!([3, 4]));
    assert_eq!(a, build_wgsl(&d).key());
    d.set("wave", "on", false.into());
    assert_ne!(a, build_wgsl(&d).key());
}
