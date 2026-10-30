use super::*;
use super::lib::TEMPLATES;

fn validate(src: &str) -> Result<(), String> {
    let m = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).map_err(|e| format!("{e:?}"))?; Ok(())
}
#[test] fn every_template_wgsl_validates() {
    validate(&lang::wgsl_module(None)).unwrap();
    for t in TEMPLATES { let s = lang::wgsl_module(Some(t)); validate(&s).unwrap_or_else(|e| panic!("{}: {e}\n{s}", t.id)); }
}
#[test] fn template_catalogue_is_sane() {
    assert!(TEMPLATES.len() >= 28);
    let mut ids: Vec<_> = TEMPLATES.iter().map(|t| t.id).collect(); ids.sort(); ids.dedup(); assert_eq!(ids.len(), TEMPLATES.len());
    for t in TEMPLATES {
        assert!(!t.desc.is_empty() && lib::GROUPS.contains(&t.group), "{}", t.id);
        assert!(t.params.iter().filter(|p| p.kind != lib::PKind::Color).count() <= 24 && t.params.iter().filter(|p| p.kind == lib::PKind::Color).count() <= 2, "{}", t.id);
        for p in t.params { if p.kind != lib::PKind::Color { assert!(p.def >= p.min && p.def <= p.max, "{}.{}", t.id, p.key); } }
        for p in t.params { let tok = match p.kind { lib::PKind::Color => format!("c_{}", p.key), _ => format!("p_{}", p.key) }; assert!(t.code.contains(&tok), "{} never uses {tok}", t.id); }
    }
    for need in ["god_rays", "bloom", "lens_flare", "vignette", "chroma", "grain", "crt", "haze", "rain", "snow", "petals", "fog", "dust", "sun_beams", "pixelate", "posterize", "grade", "glitch", "dof", "sparkles", "aurora", "vhs", "motion_blur", "outline", "drop_shadow", "outer_glow"] { assert!(lib::find(need).is_some(), "{need}"); }
}
#[test] fn godot_text_has_no_wgsl_leftovers() {
    for t in TEMPLATES { let s = lang::godot_shader(t, &FxItem::new(1, t.id), "t"); assert!(s.starts_with("// t") && s.contains("shader_type canvas_item;") && s.contains("void fragment()"), "{}", t.id); assert!(!s.contains("u.p[") && !s.contains("var "), "{}", t.id); }
}
#[test] fn stack_serde_defaults_and_resolve() {
    let old: FxStack = serde_json::from_str(r#"{"items":[{"uid":3,"tpl":"god_rays"}]}"#).unwrap();
    assert!(old.items[0].on && old.items[0].amount == 1.0 && old.any_active());
    let mut s = FxStack::new("x"); let u = s.add("god_rays"); s.add("bloom");
    let js = serde_json::to_string(&s).unwrap(); assert_eq!(serde_json::from_str::<FxStack>(&js).unwrap(), s);
    let r = s.resolve("fx7.", &|n, d| if n == format!("fx7.{u}:weight") { 3.5 } else if n == format!("fx7.{u}:lx") { 0.1 } else { d });
    assert_eq!(r.items[0].param("weight"), 3.5); assert_eq!(r.items[0].light_pos()[0], 0.1); assert_eq!(r.items[1].param("threshold"), s.items[1].param("threshold"));
}
#[test] fn godot_export_files() {
    let mut s = FxStack::new("Night Rain"); s.add("rain"); s.add("vignette");
    let f = godot_files(&s, "fx"); let names: Vec<_> = f.iter().map(|x| x.0.as_str()).collect();
    assert!(names.contains(&"night_rain.tscn") && names.contains(&"night_rain_01_rain.gdshader") && names.contains(&"night_rain_02_vignette.tres"));
}
#[test] fn shader_def_converts_to_2d_stack() {
    let mut d = crate::tabs::shaders::ShaderDef::new("t", "psx"); d.set("quantize", "on", true.into()); d.set("emission", "on", true.into());
    let s = stack_from_shader_def(&d); assert!(s.items.iter().any(|i| i.tpl == "posterize") && s.items.iter().any(|i| i.tpl == "tint_emit"));
}
#[test] fn gpu_render_runs_and_slider_changes_do_not_rebuild() {
    let Some(g) = test_gpu() else { eprintln!("no GPU adapter: skipping"); return };
    let mut r = render::FxRenderer::new(&g);
    let (w, h) = (128u32, 72u32); let px = demo_scene(w, h); let input = crate::gpu::GpuTex::rgba8(&g, w, h, &px);
    let mut s = FxStack::new("t"); s.add("god_rays"); s.add("vignette");
    let _ = r.render(&s, &input, 0.5); let b0 = r.builds; assert_eq!(b0, 2);
    s.items[0].params.insert("weight".into(), 2.5); s.items[0].light = Some([0.3, 0.2]); let _ = r.render(&s, &input, 1.0); assert_eq!(r.builds, b0);
    for t in TEMPLATES { let mut st = FxStack::new("a"); st.add(t.id); let _ = r.render(&st, &input, 0.7); }
}

#[test] fn compositor_applies_effect_layer_and_layer_shader() {
    use crate::gpu::*;
    let Some(g) = test_gpu() else { eprintln!("no GPU adapter: skipping"); return };
    let mut c = Compositor::new(&g); c.resize(64, 64);
    let px: Vec<u8> = (0..32 * 32).flat_map(|_| [200u8, 40, 40, 255]).collect(); let tex = GpuTex::rgba8(&g, 32, 32, &px); let geo = LayerGeo::new(&g, 1, 1);
    let quad = |x: f32, y: f32| vec![[x, y], [x + 32.0, y], [x, y + 32.0], [x + 32.0, y + 32.0]];
    let layer = |fx: Option<FxPass>| DrawLayer { shade: [0.0; 4], grp: 0, color: &tex, geo: &geo, positions: quad(16.0, 16.0), src: [0.0, 0.0, 32.0, 32.0], opacity: 1.0, blend: crate::model::Blend::Normal, tint: [1.0; 3], masks: vec![], clip: None, rt_masks: vec![], fx };
    let at = |p: &[u8], x: usize, y: usize| { let i = (y * 64 + x) * 4; [p[i], p[i + 1], p[i + 2], p[i + 3]] };
    c.compose(&[layer(None)], [0.0; 3], true); let base = c.read_display();
    assert_eq!(at(&base, 30, 30)[3], 255); assert_eq!(at(&base, 2, 2)[3], 0);
    // effect layer: blue emission over everything below, masked by alpha
    let mut st = FxStack::new("t"); let u = st.add("tint_emit"); st.items[0].colors.insert("tint".into(), [0.0, 0.0, 1.0]); let _ = u;
    let mut it = st.items[0].clone(); it.mask = 1; st.items[0] = it;
    let adj = DrawLayer { shade: [0.0; 4], grp: 0, color: &tex, geo: &geo, positions: vec![], src: [0.0; 4], opacity: 1.0, blend: crate::model::Blend::Normal, tint: [1.0; 3], masks: vec![], clip: None, rt_masks: vec![], fx: Some(FxPass { stack: st.clone(), time: 0.0, kind: PassKind::Adjust { alpha_mask: false } }) };
    c.compose(&[layer(None), adj], [0.0; 3], true); let out = c.read_display();
    assert!(at(&out, 30, 30)[2] > at(&base, 30, 30)[2] + 100, "blue added on content: {:?}", at(&out, 30, 30));
    assert_eq!(at(&out, 2, 2)[3], 0, "mask by content leaves empty pixels alone");
    // opacity 0 = no change
    let adj0 = DrawLayer { shade: [0.0; 4], grp: 0, color: &tex, geo: &geo, positions: vec![], src: [0.0; 4], opacity: 0.0, blend: crate::model::Blend::Normal, tint: [1.0; 3], masks: vec![], clip: None, rt_masks: vec![], fx: Some(FxPass { stack: st.clone(), time: 0.0, kind: PassKind::Adjust { alpha_mask: false } }) };
    c.compose(&[layer(None), adj0], [0.0; 3], true); assert_eq!(c.read_display(), base);
    // per-layer shader: posterize-free check with tint multiply -> red channel killed
    let mut ls = FxStack::new("l"); ls.add("tint_emit"); ls.items[0].params.insert("mode".into(), 0.0); ls.items[0].colors.insert("tint".into(), [0.0, 1.0, 0.0]);
    c.compose(&[layer(Some(FxPass { stack: ls, time: 0.0, kind: PassKind::Layer }))], [0.0; 3], true); let lo = c.read_display();
    assert!(at(&lo, 30, 30)[0] < 10 && at(&lo, 30, 30)[1] > 20 && at(&lo, 30, 30)[3] == 255, "{:?}", at(&lo, 30, 30)); assert_eq!(at(&lo, 2, 2)[3], 0);
}

#[test] fn old_anims_and_fxdoc_load_without_new_fields() {
    let a: crate::rig::Anim = serde_json::from_str(r#"{"id":1,"name":"a","length":2.0,"fps":30.0,"looping":true,"nodes":{},"bones":{}}"#).unwrap(); assert!(a.params.is_empty());
    let d: rigdoc::FxDoc = serde_json::from_str("{}").unwrap(); assert!(d.effect_layers.is_empty() && d.layer_stacks.is_empty());
    let mut an = crate::rig::Anim::new(1, "x"); an.params.insert("fx5.1:lx".into(), vec![crate::rig::Key::new(0.0, 0.2, crate::rig::Ease::Linear), crate::rig::Key::new(1.0, 0.8, crate::rig::Ease::Linear)]);
    let mut st = FxStack::new("s"); st.add("god_rays"); let r = rigdoc::resolve(&st, 5, Some(&an), 0.5); assert!((r.items[0].light_pos()[0] - 0.5).abs() < 1e-5);
    let js = serde_json::to_string(&an).unwrap(); assert!(serde_json::from_str::<crate::rig::Anim>(&js).unwrap().params.contains_key("fx5.1:lx"));
}
/// `KILN_FX_DUMP=/dir cargo test --release dump_godot -- --ignored` writes every effect as a Godot shader (for the headless Godot check in tests/godot_fx/).
#[test] #[ignore] fn dump_godot_shaders() {
    let Ok(dir) = std::env::var("KILN_FX_DUMP") else { return };
    for t in TEMPLATES { std::fs::write(format!("{dir}/{}.gdshader", t.id), lang::godot_shader(t, &FxItem::new(1, t.id), "check")).unwrap(); }
}
/// `KILN_FX_DUMP=/dir cargo test --release dump_spatial -- --ignored`: every effect alone and all of them chained, as the spatial shader of the Godot export.
#[test] #[ignore] fn dump_spatial_shaders() {
    let Ok(dir) = std::env::var("KILN_FX_DUMP") else { return };
    let items: Vec<FxItem> = TEMPLATES.iter().enumerate().map(|(i, t)| FxItem::new(i as u32 + 1, t.id)).collect();
    for it in &items { let t = it.template().unwrap(); std::fs::write(format!("{dir}/spatial_{}.gdshader", t.id), lang::godot_spatial_stack(&[lang::SpatialGroup { items: vec![(t, it)], mask: None, opacity: 1.0, blend: 0, alpha_mask: false }], "check")).unwrap(); }
    let pairs: Vec<(&lib::Template, &FxItem)> = items.iter().map(|it| (it.template().unwrap(), it)).collect();
    let groups: Vec<lang::SpatialGroup> = pairs.chunks(3).enumerate().map(|(i, c)| lang::SpatialGroup { items: c.to_vec(), mask: if i % 2 == 0 { Some(i % 3) } else { None }, opacity: 0.6, blend: (i % 5) as u32, alpha_mask: i % 3 == 0 }).collect();
    std::fs::write(format!("{dir}/spatial_all_chained.gdshader"), lang::godot_spatial_stack(&groups, "check")).unwrap();
}
pub fn test_gpu()-> Option<crate::gpu::Gpu> {
    let instance = eframe::wgpu::Instance::new(eframe::wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster_block(instance.request_adapter(&Default::default())).ok()?;
    let (device, queue) = pollster_block(adapter.request_device(&Default::default())).ok()?;
    Some(crate::gpu::Gpu { device, queue })
}
fn pollster_block<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {} fn clone(_: *const ()) -> RawWaker { RawWaker::new(std::ptr::null(), &VT) }
    static VT: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VT)) }; let mut cx = Context::from_waker(&waker);
    let mut f = Box::pin(f);
    loop { if let Poll::Ready(v) = f.as_mut().poll(&mut cx) { return v; } std::thread::yield_now(); }
}

#[test] fn godot_spatial_stack_is_well_formed() {
    use super::{lang, lib, FxItem};
    let items: Vec<FxItem> = lib::TEMPLATES.iter().enumerate().map(|(i, t)| FxItem::new(i as u32 + 1, t.id)).collect();
    let pairs: Vec<(&lib::Template, &FxItem)> = items.iter().map(|it| (it.template().unwrap(), it)).collect();
    let groups: Vec<lang::SpatialGroup> = pairs.chunks(3).enumerate().map(|(i, c)| lang::SpatialGroup { items: c.to_vec(), mask: if i % 2 == 0 { Some(i % 3) } else { None }, opacity: 0.6, blend: (i % 5) as u32, alpha_mask: i % 3 == 0 }).collect();
    let src = lang::godot_spatial_stack(&groups, "all");
    assert_eq!(src.matches('{').count(), src.matches('}').count(), "unbalanced braces");
    assert!(src.contains("shader_type spatial;") && src.contains("POSITION = vec4(VERTEX.xy, 1.0, 1.0)") && src.contains("hint_screen_texture"));
    for k in 1..=pairs.len() { assert!(src.contains(&format!("effect{k}(uv, c)")), "effect{k} not called"); }
    // every dialect token must have been renamed (p_x / c_x per effect, RES / AMOUNT / ... to Godot names)
    let code: String = src.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");   // comments may use ordinary words
    let ident = |w: &str| -> bool { code.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|t| t == w) };
    for bad in ["RES", "AMOUNT", "BLENDMODE", "MASKMODE", "LIGHT", "LOOP", "effect"] { assert!(!ident(bad), "dialect token {bad} left in the shader"); }
    assert!(!code.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|t| t.starts_with("p_") || t.starts_with("c_")), "unrenamed parameter left");
}
