use super::lib::TEMPLATES;
use super::*;

fn validate(src: &str) -> Result<(), String> {
    let m = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&m)
        .map_err(|e| format!("{e:?}"))?;
    Ok(())
}
#[test]
fn every_template_wgsl_validates() {
    validate(&lang::wgsl_module(None)).unwrap();
    for t in TEMPLATES {
        let s = lang::wgsl_module(Some(t));
        validate(&s).unwrap_or_else(|e| panic!("{}: {e}\n{s}", t.id));
    }
}
#[test]
fn template_catalogue_is_sane() {
    assert!(TEMPLATES.len() >= 28);
    let mut ids: Vec<_> = TEMPLATES.iter().map(|t| t.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), TEMPLATES.len());
    for t in TEMPLATES {
        assert!(!t.desc.is_empty() && lib::GROUPS.contains(&t.group), "{}", t.id);
        assert!(
            t.params.iter().filter(|p| p.kind != lib::PKind::Color).count() <= 24
                && t.params.iter().filter(|p| p.kind == lib::PKind::Color).count() <= 2,
            "{}",
            t.id
        );
        for p in t.params {
            if p.kind != lib::PKind::Color {
                assert!(p.def >= p.min && p.def <= p.max, "{}.{}", t.id, p.key);
            }
        }
        for p in t.params {
            let tok = match p.kind {
                lib::PKind::Color => format!("c_{}", p.key),
                _ => format!("p_{}", p.key),
            };
            assert!(t.code.contains(&tok), "{} never uses {tok}", t.id);
        }
    }
    for need in [
        "god_rays",
        "bloom",
        "lens_flare",
        "vignette",
        "chroma",
        "grain",
        "crt",
        "haze",
        "rain",
        "snow",
        "petals",
        "fog",
        "dust",
        "sun_beams",
        "pixelate",
        "posterize",
        "grade",
        "glitch",
        "dof",
        "sparkles",
        "aurora",
        "vhs",
        "motion_blur",
        "outline",
        "drop_shadow",
        "outer_glow",
    ] {
        assert!(lib::find(need).is_some(), "{need}");
    }
}
#[test]
fn godot_text_has_no_wgsl_leftovers() {
    for t in TEMPLATES {
        let s = lang::godot_shader(t, &FxItem::new(1, t.id), "t");
        assert!(s.starts_with("// t") && s.contains("shader_type canvas_item;") && s.contains("void fragment()"), "{}", t.id);
        assert!(!s.contains("u.p[") && !s.contains("var "), "{}", t.id);
    }
}
#[test]
fn stack_serde_defaults_and_resolve() {
    let old: FxStack = serde_json::from_str(r#"{"items":[{"uid":3,"tpl":"god_rays"}]}"#).unwrap();
    assert!(old.items[0].on && old.items[0].amount == 1.0 && old.any_active());
    let mut s = FxStack::new("x");
    let u = s.add("god_rays");
    s.add("bloom");
    let js = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<FxStack>(&js).unwrap(), s);
    let r = s.resolve("fx7.", &|n, d| {
        if n == format!("fx7.{u}:weight") {
            3.5
        } else if n == format!("fx7.{u}:lx") {
            0.1
        } else {
            d
        }
    });
    assert_eq!(r.items[0].param("weight"), 3.5);
    assert_eq!(r.items[0].light_pos()[0], 0.1);
    assert_eq!(r.items[1].param("threshold"), s.items[1].param("threshold"));
}
#[test]
fn godot_export_scene_uses_its_own_shaders_in_order() {
    let mut s = FxStack::new("Night Rain");
    s.add("rain");
    s.add("vignette");
    let f = godot_files(&s, "fx");
    let text = |n: &str| String::from_utf8(f.iter().find(|x| x.0 == n).unwrap_or_else(|| panic!("no {n}")).1.clone()).unwrap();
    let scene = text("night_rain.tscn");
    // Every resource path the scene and materials name is a file of the export.
    for file in ["night_rain.tscn", "night_rain_01_rain.tres", "night_rain_02_vignette.tres"] {
        for path in text(file).split("path=\"res://fx/").skip(1) {
            let name = &path[..path.find('"').unwrap()];
            assert!(f.iter().any(|x| x.0 == name), "{file} names res://fx/{name}, which is not exported");
        }
    }
    let rain = scene.find("night_rain_01_rain.gdshader").expect("the scene loads the rain shader");
    let vignette = scene.find("night_rain_02_vignette.gdshader").expect("the scene loads the vignette shader");
    assert!(rain < vignette, "effects stay in stack order");
    assert_eq!(scene.matches("type=\"ColorRect\"").count(), 2, "one full-screen rect per effect");
}
#[test]
fn shader_def_converts_to_2d_stack() {
    let mut d = crate::gfx::shaderdef::ShaderDef::new("t", "psx");
    d.set("quantize", "on", true.into());
    d.set("emission", "on", true.into());
    let s = stack_from_shader_def(&d);
    assert!(s.items.iter().any(|i| i.tpl == "posterize") && s.items.iter().any(|i| i.tpl == "tint_emit"));
}
#[test]
fn gpu_render_runs_and_slider_changes_do_not_rebuild() {
    let Some(g) = test_gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let mut r = render::FxRenderer::new(&g);
    let (w, h) = (128u32, 72u32);
    let px = demo_scene(w, h);
    let input = crate::gpu::GpuTex::rgba8(&g, w, h, &px);
    let mut s = FxStack::new("t");
    s.add("god_rays");
    s.add("vignette");
    let _ = r.render(&s, &input, 0.5);
    let b0 = r.builds;
    assert_eq!(b0, 2);
    s.items[0].params.insert("weight".into(), 2.5);
    s.items[0].light = Some([0.3, 0.2]);
    let _ = r.render(&s, &input, 1.0);
    assert_eq!(r.builds, b0);
    for t in TEMPLATES {
        let mut st = FxStack::new("a");
        st.add(t.id);
        let _ = r.render(&st, &input, 0.7);
    }
}

#[test]
fn compositor_applies_effect_layer_and_layer_shader() {
    use crate::gpu::*;
    let Some(g) = test_gpu() else {
        eprintln!("no GPU adapter: skipping");
        return;
    };
    let mut c = Compositor::new(&g);
    c.resize(64, 64);
    let px: Vec<u8> = (0..32 * 32).flat_map(|_| [200u8, 40, 40, 255]).collect();
    let tex = GpuTex::rgba8(&g, 32, 32, &px);
    let geo = LayerGeo::new(&g, 1, 1);
    let quad = |x: f32, y: f32| vec![[x, y], [x + 32.0, y], [x, y + 32.0], [x + 32.0, y + 32.0]];
    let layer = |fx: Option<FxPass>| DrawLayer {
        smooth: false,
        correct: None,
        shade: [0.0; 4],
        grp: 0,
        color: &tex,
        geo: &geo,
        positions: quad(16.0, 16.0),
        src: [0.0, 0.0, 32.0, 32.0],
        opacity: 1.0,
        blend: crate::gfx::rig2d::model::Blend::Normal,
        tint: [1.0; 3],
        tint_as_colour: false,
        masks: vec![],
        clip: None,
        rt_masks: vec![],
        fx,
    };
    let at = |p: &[u8], x: usize, y: usize| {
        let i = (y * 64 + x) * 4;
        [p[i], p[i + 1], p[i + 2], p[i + 3]]
    };
    c.compose(&[layer(None)], [0.0; 3], true);
    let base = c.read_display();
    assert_eq!(at(&base, 30, 30)[3], 255);
    assert_eq!(at(&base, 2, 2)[3], 0);
    let mut st = FxStack::new("t");
    let u = st.add("tint_emit");
    st.items[0].colors.insert("tint".into(), [0.0, 0.0, 1.0]);
    let _ = u;
    let mut it = st.items[0].clone();
    it.mask = 1;
    st.items[0] = it;
    let adj = DrawLayer {
        smooth: false,
        correct: None,
        shade: [0.0; 4],
        grp: 0,
        color: &tex,
        geo: &geo,
        positions: vec![],
        src: [0.0; 4],
        opacity: 1.0,
        blend: crate::gfx::rig2d::model::Blend::Normal,
        tint: [1.0; 3],
        tint_as_colour: false,
        masks: vec![],
        clip: None,
        rt_masks: vec![],
        fx: Some(FxPass { stack: st.clone(), time: 0.0, kind: PassKind::Adjust { alpha_mask: false } }),
    };
    c.compose(&[layer(None), adj], [0.0; 3], true);
    let out = c.read_display();
    assert!(at(&out, 30, 30)[2] > at(&base, 30, 30)[2] + 100, "blue added on content: {:?}", at(&out, 30, 30));
    assert_eq!(at(&out, 2, 2)[3], 0, "mask by content leaves empty pixels alone");
    let adj0 = DrawLayer {
        smooth: false,
        correct: None,
        shade: [0.0; 4],
        grp: 0,
        color: &tex,
        geo: &geo,
        positions: vec![],
        src: [0.0; 4],
        opacity: 0.0,
        blend: crate::gfx::rig2d::model::Blend::Normal,
        tint: [1.0; 3],
        tint_as_colour: false,
        masks: vec![],
        clip: None,
        rt_masks: vec![],
        fx: Some(FxPass { stack: st.clone(), time: 0.0, kind: PassKind::Adjust { alpha_mask: false } }),
    };
    c.compose(&[layer(None), adj0], [0.0; 3], true);
    assert_eq!(c.read_display(), base);
    let mut ls = FxStack::new("l");
    ls.add("tint_emit");
    ls.items[0].params.insert("mode".into(), 0.0);
    ls.items[0].colors.insert("tint".into(), [0.0, 1.0, 0.0]);
    c.compose(&[layer(Some(FxPass { stack: ls, time: 0.0, kind: PassKind::Layer }))], [0.0; 3], true);
    let lo = c.read_display();
    assert!(at(&lo, 30, 30)[0] < 10 && at(&lo, 30, 30)[1] > 20 && at(&lo, 30, 30)[3] == 255, "{:?}", at(&lo, 30, 30));
    assert_eq!(at(&lo, 2, 2)[3], 0);
}

#[test]
fn old_anims_and_fxdoc_load_without_new_fields() {
    let a: crate::gfx::rig2d::rig::Anim =
        serde_json::from_str(r#"{"id":1,"name":"a","length":2.0,"fps":30.0,"looping":true,"nodes":{},"bones":{}}"#).unwrap();
    assert!(a.params.is_empty());
    let d: rigdoc::FxDoc = serde_json::from_str("{}").unwrap();
    assert!(d.effect_layers.is_empty() && d.layer_stacks.is_empty());
    let mut an = crate::gfx::rig2d::rig::Anim::new(1, "x");
    an.params.insert(
        "fx5.1:lx".into(),
        vec![
            crate::gfx::rig2d::rig::Key::new(0.0, 0.2, crate::gfx::rig2d::rig::Ease::Linear),
            crate::gfx::rig2d::rig::Key::new(1.0, 0.8, crate::gfx::rig2d::rig::Ease::Linear),
        ],
    );
    let mut st = FxStack::new("s");
    st.add("god_rays");
    let r = rigdoc::resolve(&st, 5, Some(&an), 0.5);
    assert!((r.items[0].light_pos()[0] - 0.5).abs() < 1e-5);
    let js = serde_json::to_string(&an).unwrap();
    assert!(serde_json::from_str::<crate::gfx::rig2d::rig::Anim>(&js).unwrap().params.contains_key("fx5.1:lx"));
}
#[test]
#[ignore = "dev tool: writes or prints data for a person to look at"]
fn dump_godot_shaders() {
    let Ok(dir) = crate::dev_env("KILN_FX_DUMP") else { return };
    for t in TEMPLATES {
        std::fs::write(format!("{dir}/{}.gdshader", t.id), lang::godot_shader(t, &FxItem::new(1, t.id), "check")).unwrap();
    }
}
pub fn test_gpu() -> Option<crate::gpu::Gpu> {
    let instance = crate::test_support::gpu::instance();
    let adapter = pollster_block(instance.request_adapter(&Default::default())).ok()?;
    let (device, queue) = pollster_block(adapter.request_device(&Default::default())).ok()?;
    Some(crate::gpu::Gpu { device, queue })
}
pub(crate) fn pollster_block<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {}
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VT)
    }
    static VT: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VT)) };
    let mut cx = Context::from_waker(&waker);
    let mut f = Box::pin(f);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

/// A look whose effect was renamed or removed would silently do less.
#[test]
fn every_ready_made_look_has_all_its_effects() {
    let mut ids = std::collections::HashSet::new();
    for l in filter::FILTERS {
        assert!(ids.insert(l.id), "{} twice", l.id);
        let stack = filter::make(l.id).unwrap();
        assert_eq!(stack.items.len(), l.templates.len(), "{}", l.id);
        assert_eq!(stack.name, l.id, "files find the look by its id");
    }
}
#[test]
fn only_effects_that_read_the_clock_move() {
    let one = |tpl: &str| {
        let mut s = FxStack::new("s");
        s.add(tpl);
        s
    };
    assert!(!one("vignette").any_moving() && !one("grade").any_moving());
    let mut rain = one("rain");
    assert!(rain.any_moving() && one("glitch").any_moving());
    rain.items[0].play = false;
    assert!(!rain.any_moving(), "paused");
    rain.items[0].play = true;
    rain.items[0].on = false;
    assert!(!rain.any_moving(), "switched off");
}
