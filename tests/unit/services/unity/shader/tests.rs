use super::*;
#[test]
#[ignore]
fn dump_unity_shaders() {
    use crate::tabs::shaders::{ShaderDef, generate_godot_shader};
    let Ok(dir) = crate::dev_env("KILN_UNITY_DUMP") else { return };
    for (n, t) in super::super::PACKAGE {
        if n.ends_with(".shader") {
            std::fs::write(format!("{dir}/builtin_pkg_{}", n.rsplit('/').next().unwrap()), t).unwrap();
        }
    }
    for pipe in [Pipeline::Urp, Pipeline::Builtin] {
        let k = pipe.key();
        for (key, _) in crate::tabs::shaders::PRESETS {
            let d = ShaderDef::new("check", key);
            std::fs::write(format!("{dir}/{k}_preset_{key}.shader"), spatial(&generate_godot_shader(&d), key, pipe)).unwrap();
        }
        let mut all = ShaderDef::new("check", "psx_lit");
        for e in ["wave", "wind", "triplanar", "psx_snap", "affine", "uv_anim", "quantize", "emission", "rim", "toon"] {
            all.params.entry(e.to_string()).or_default().insert("on".to_string(), serde_json::json!(true));
        }
        std::fs::write(format!("{dir}/{k}_preset_everything.shader"), spatial(&generate_godot_shader(&all), "everything", pipe)).unwrap();
        for (kind, _, _) in crate::texgen::anim::EFFECTS {
            let o = crate::texgen::anim::QuickOpts { kind: kind.to_string(), ..Default::default() };
            if let Some(s) = crate::texgen::anim::build_quick(&o).and_then(|g| g.godot_shader("check")) {
                std::fs::write(format!("{dir}/{k}_anim_{kind}.shader"), spatial(&s, kind, pipe)).unwrap();
            }
        }
        for t in crate::screenfx::lib::TEMPLATES {
            let it = crate::screenfx::stack::FxItem::new(1, t.id);
            std::fs::write(
                format!("{dir}/{k}_fx_{}.shader", t.id),
                screen_fx(&crate::screenfx::lang::godot_shader(t, &it, "check"), t.id, pipe),
            )
            .unwrap();
        }
    }
}
