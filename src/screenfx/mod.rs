//! Screen FX: Wallpaper-Engine-style post-effect templates (god rays, bloom, rain, fog, CRT...), composable stacks, a GPU renderer,
//! Godot 4 export, the Shaders-tab UI (`ui`) and the pass descriptor the Rig 2D compositor consumes (`FxPass`).
pub mod lang;
pub mod lib;
pub mod render;
pub mod rigdoc;
pub mod stack;
pub mod ui;
pub mod filter;

pub use stack::{FxItem, FxStack};
use std::sync::{Arc, Mutex};

/// How the compositor applies a stack.
#[derive(Clone, Debug, PartialEq)]
pub enum PassKind { /// adjustment layer over everything composited so far
    Adjust { alpha_mask: bool }, /// pre-process a single layer's pixels
    Layer }
/// One resolved effect application handed to `gpu::Compositor` through `DrawLayer::fx`.
#[derive(Clone, Debug)]
pub struct FxPass { pub stack: FxStack, pub time: f32, pub kind: PassKind }

thread_local! { static CLOCK: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) }; }
/// Live preview clock override for effect time (None = use the animation time).
pub fn set_clock(t: Option<f32>) { CLOCK.with(|c| c.set(t)); }
pub fn clock(default: f32) -> f32 { CLOCK.with(|c| c.get()).unwrap_or(default) }

// ---------------------------------------------------------------- registry of stacks defined in the SHADERS tab
static PUBLISHED: Mutex<(u64, Option<Arc<Vec<FxStack>>>)> = Mutex::new((0, None));
pub fn published_stacks() -> (u64, Arc<Vec<FxStack>>) { let g = PUBLISHED.lock().unwrap_or_else(|e| e.into_inner()); (g.0, g.1.clone().unwrap_or_default()) }
pub fn publish_stacks(list: &[FxStack]) { let mut g = PUBLISHED.lock().unwrap_or_else(|e| e.into_inner()); if g.1.as_ref().is_some_and(|c| c.as_slice() == list) { return; } g.0 += 1; g.1 = Some(Arc::new(list.to_vec())); }

/// Convert a Shaders-tab `ShaderDef` into a 2D stack (tint, emission, tile/scroll, wave, snap -> pixelate, colour depth -> posterize, toon -> posterize).
pub fn stack_from_shader_def(def: &crate::tabs::shaders::ShaderDef) -> FxStack {
    let r = def.resolve(); let mut s = FxStack::new(&def.name);
    let on = |k: &str| r[k].on;
    if on("uv_anim") { let u = s.add("uv_scroll"); let it = s.items.iter_mut().find(|i| i.uid == u).unwrap(); let (t, sc) = (r["uv_anim"].v2("tile"), r["uv_anim"].v2("scroll"));
        it.params.insert("tx".into(), t[0].abs().max(0.25) as f32); it.params.insert("ty".into(), t[1].abs().max(0.25) as f32); it.params.insert("sx".into(), sc[0] as f32); it.params.insert("sy".into(), sc[1] as f32); }
    if on("wave") { let u = s.add("wave_warp"); let it = s.items.iter_mut().find(|i| i.uid == u).unwrap(); it.params.insert("amp".into(), (r["wave"].f("amp") * 0.1).clamp(0.0, 0.1) as f32); it.params.insert("freq".into(), (r["wave"].f("freq") * 3.0).clamp(0.5, 40.0) as f32); it.params.insert("speed".into(), r["wave"].f("speed") as f32); }
    if on("psx_snap") { let u = s.add("pixelate"); let it = s.items.iter_mut().find(|i| i.uid == u).unwrap(); let res = r["psx_snap"].v2("res"); it.params.insert("size".into(), (1080.0 / res[1].max(8.0)).clamp(1.0, 96.0) as f32); }
    if on("quantize") { let u = s.add("posterize"); let it = s.items.iter_mut().find(|i| i.uid == u).unwrap(); it.params.insert("levels".into(), r["quantize"].f("levels").clamp(2.0, 32.0) as f32); it.params.insert("dither".into(), r["quantize"].f("dither") as f32); }
    if on("toon") { let u = s.add("posterize"); let it = s.items.iter_mut().find(|i| i.uid == u).unwrap(); it.params.insert("levels".into(), r["toon"].f("steps").clamp(2.0, 8.0) as f32); it.params.insert("dither".into(), 0.0); it.params.insert("mode".into(), 1.0); }
    if on("emission") { let u = s.add("tint_emit"); let it = s.items.iter_mut().find(|i| i.uid == u).unwrap(); let c = hex3(r["emission"].s("color"));
        it.colors.insert("tint".into(), c); it.params.insert("energy".into(), r["emission"].f("energy") as f32); it.params.insert("pulse".into(), r["emission"].f("pulse") as f32); it.params.insert("speed".into(), r["emission"].f("speed") as f32); }
    s
}

fn hex3(h: &str) -> [f32; 3] { let h = h.trim_start_matches('#'); let g = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).unwrap_or(255) as f32 / 255.0; [g(0), g(2), g(4)] }

// ---------------------------------------------------------------- Godot export
fn slug(s: &str) -> String { let o: String = s.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect(); if o.is_empty() { "fx".into() } else { o } }
fn gv(v: f32) -> String { if v.fract() == 0.0 { format!("{v:.1}") } else { format!("{v}") } }
/// Files for a stack: one `.gdshader` + `.tres` ShaderMaterial per active effect and a `.tscn` with a CanvasLayer of full-rect ColorRects in order.
/// Paths inside the files assume everything is copied to `res://<dir>/`.
pub fn godot_files(stack: &FxStack, dir: &str) -> Vec<(String, Vec<u8>)> {
    let base = slug(&stack.name); let mut files: Vec<(String, Vec<u8>)> = vec![]; let mut ext = String::new(); let mut subs = String::new(); let mut nodes = String::new();
    let act: Vec<&FxItem> = stack.items.iter().filter(|i| i.active()).collect();
    for (n, it) in act.iter().enumerate() {
        let t = it.template().unwrap(); let name = format!("{base}_{:02}_{}", n + 1, t.id);
        files.push((format!("{name}.gdshader"), lang::godot_shader(t, it, &stack.name).into_bytes()));
        let l = it.light_pos();
        let mut params = format!("shader_parameter/fx_amount = {}\nshader_parameter/fx_blend = {}\nshader_parameter/fx_mask = {}\nshader_parameter/light_pos = Vector2({}, {})\n", gv(it.amount), gv(it.blend as f32), gv(it.mask as f32), gv(l[0]), gv(l[1]));
        for p in t.params { match p.kind { lib::PKind::Color => { let c = it.color(p.key); params.push_str(&format!("shader_parameter/c_{} = Color({}, {}, {}, 1)\n", p.key, gv(c[0]), gv(c[1]), gv(c[2]))); }
            _ => params.push_str(&format!("shader_parameter/p_{} = {}\n", p.key, gv(it.param(p.key)))) } }
        files.push((format!("{name}.tres"), format!("[gd_resource type=\"ShaderMaterial\" load_steps=2 format=3]\n\n[ext_resource type=\"Shader\" path=\"res://{dir}/{name}.gdshader\" id=\"1\"]\n\n[resource]\nshader = ExtResource(\"1\")\n{params}").into_bytes()));
        ext.push_str(&format!("[ext_resource type=\"Shader\" path=\"res://{dir}/{name}.gdshader\" id=\"s{n}\"]\n"));
        subs.push_str(&format!("[sub_resource type=\"ShaderMaterial\" id=\"m{n}\"]\nshader = ExtResource(\"s{n}\")\n{params}\n"));
        // Godot copies the screen once per canvas layer: re-copy it so this effect reads the previous one's result
        if n > 0 { nodes.push_str(&format!("[node name=\"Copy{:02}\" type=\"BackBufferCopy\" parent=\".\"]\ncopy_mode = 2\n\n", n + 1)); }
        nodes.push_str(&format!("[node name=\"{name}\" type=\"ColorRect\" parent=\".\"]\nmaterial = SubResource(\"m{n}\")\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\ngrow_horizontal = 2\ngrow_vertical = 2\nmouse_filter = 2\n\n"));
    }
    let tscn = format!("[gd_scene load_steps={} format=3]\n\n{ext}\n{subs}[node name=\"{}\" type=\"CanvasLayer\"]\nlayer = 10\n\n{nodes}", act.len() * 2 + 1, base);
    files.push((format!("{base}.tscn"), tscn.into_bytes()));
    files.push((format!("{base}_README.txt"), format!("Kiln Screen FX stack \"{}\"\nCopy these files to res://{dir}/ and instance {base}.tscn into your scene (or add its ColorRects under any CanvasLayer).\nEffects run top to bottom; each ColorRect reads the screen behind it.\nThe light position is the `light_pos` shader parameter (0..1 of the screen) - animate it from a script/AnimationPlayer.\nTIME-driven effects (rain, fog...) animate automatically.\n", stack.name).into_bytes()));
    files
}

/// Files for a stack in Unity: one full-screen `.shader` per active effect, and a data file Kiln's editor scripts turn into materials
/// (URP: added as Full Screen Pass features; Built-in: a prefab with `KilnScreenFx`).
pub fn unity_files(stack: &FxStack, pipe: crate::unity::Pipeline) -> Vec<(String, Vec<u8>)> {
    let base = slug(&stack.name); let mut files = vec![]; let mut passes = vec![];
    for (n, it) in stack.items.iter().filter(|i| i.active()).enumerate() {
        let t = it.template().unwrap(); let name = format!("{base}_{:02}_{}", n + 1, t.id); files.push((format!("{name}.shader"), crate::unity::shader::screen_fx(&lang::godot_shader(t, it, &stack.name), &name, pipe).into_bytes()));
        let l = it.light_pos(); let mut props = vec![serde_json::json!({"name": "fx_amount", "type": "float", "v": [it.amount]}), serde_json::json!({"name": "fx_blend", "type": "float", "v": [it.blend as f32]}), serde_json::json!({"name": "fx_mask", "type": "float", "v": [it.mask as f32]}), serde_json::json!({"name": "light_pos", "type": "vector", "v": [l[0], l[1]]})];
        for p in t.params { props.push(match p.kind { lib::PKind::Color => serde_json::json!({"name": format!("c_{}", p.key), "type": "color", "v": it.color(p.key)}), _ => serde_json::json!({"name": format!("p_{}", p.key), "type": "float", "v": [it.param(p.key)]}) }); }
        passes.push(serde_json::json!({"shader": format!("{name}.shader"), "name": name, "props": props}));
    }
    let doc = serde_json::json!({"kind": "screenfx", "name": base, "pipeline": pipe.key(), "passes": passes}); files.push((format!("{base}.kiln.json"), serde_json::to_vec_pretty(&doc).unwrap_or_default()));
    files
}

// ---------------------------------------------------------------- built-in demo scene (CPU generated)
pub fn demo_scene(w: u32, h: u32) -> Vec<u8> {
    let mut px = vec![0u8; (w * h * 4) as usize];
    let (wf, hf) = (w as f32, h as f32);
    for y in 0..h { for x in 0..w {
        let (u, v) = (x as f32 / wf, y as f32 / hf);
        let sky = [0.10 + 0.55 * v, 0.14 + 0.38 * v, 0.32 + 0.30 * v];
        let (dx, dy) = ((u - 0.8) * wf / hf, v - 0.12); let sun = (1.0 - (dx * dx + dy * dy).sqrt() / 0.07).clamp(0.0, 1.0).powf(0.6) * 2.5;
        let mut c = [sky[0] + sun, sky[1] + sun * 0.9, sky[2] + sun * 0.7];
        let ridge = 0.62 + 0.07 * (u * 9.0).sin() + 0.04 * (u * 23.0 + 1.0).sin(); if v > ridge { c = [0.10, 0.16, 0.16]; }
        let ridge2 = 0.74 + 0.05 * (u * 6.0 + 2.0).sin(); if v > ridge2 { c = [0.05, 0.09, 0.09]; }
        // a tree trunk + canopy and a small figure for occlusion
        let tx = (u - 0.3) * wf / hf; if tx.abs() < 0.012 && v > 0.35 && v < 0.8 { c = [0.04, 0.03, 0.03]; }
        let (cx, cy) = (tx, v - 0.33); if (cx * cx / 0.05 + cy * cy / 0.02) < 0.012 * 4.0 { c = [0.05, 0.12, 0.07]; }
        let fx = (u - 0.55) * wf / hf; let body = fx.abs() < 0.03 && v > 0.58 && v < 0.78; let head = (fx * fx + (v - 0.54) * (v - 0.54)) < 0.0004; if body || head { c = [0.03, 0.03, 0.05]; }
        let i = ((y * w + x) * 4) as usize; for k in 0..3 { px[i + k] = (c[k].clamp(0.0, 1.0) * 255.0) as u8; } px[i + 3] = 255;
    } }
    px
}

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod timetests;
#[cfg(test)]
mod timetests2;
