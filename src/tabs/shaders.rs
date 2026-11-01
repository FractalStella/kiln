//! SHADERS workspace: effect-stack shader lab. Generates Godot 4 `.gdshader` text and previews the same stack live in wgpu.
//!
//! Public API for other tabs (e.g. the Build exporter):
//! * [`ShaderDef`] - serde model of one shader (effect stack + optional hand-edited code).
//! * [`generate_godot_shader`] - the `.gdshader` text for a `ShaderDef` (custom code wins when set).
//! * [`godot_uniforms`] - the uniform values to push into a Godot `ShaderMaterial`.
//! * [`shaders_from_entries`] - read the shaders back out of the `shaders/shaders.json` project entry.
use super::*;
use serde_json::json;

#[allow(dead_code)]
mod def;
mod geom;
#[allow(dead_code)]
mod godot;
mod highlight;
mod preview;
mod wgsl;

pub use def::{effects, Effect, Kind, ShaderDef, PRESETS};
/// WGSL translation of a shader stack (used by Build's viewport to render shader materials).
pub use wgsl::{build_wgsl, Alpha as WgslAlpha};
#[allow(unused_imports)]
pub use godot::{generate_godot_shader, godot_uniforms, GodotValue};

use def::{hex_rgb, rgb_hex, When};
use egui::{vec2, Color32, RichText};

const SHAPES: [&str; 4] = ["sphere", "cube", "plane", "torus"];
const ENTRY: &str = "shaders.json";

/// Parse the shader list from a project's `Tab::save_entries` payload (the entry named `shaders.json`, i.e. `shaders/shaders.json` in the zip).
pub fn shaders_from_entries(entries: &HashMap<String, Vec<u8>>) -> Vec<ShaderDef> {
    entries.get(ENTRY).and_then(|b| serde_json::from_slice::<serde_json::Value>(b).ok())
        .and_then(|v| match serde_json::from_value::<Vec<ShaderDef>>(v.get("shaders").cloned().unwrap_or_default()) { Ok(x) => Some(x), Err(e) => { crate::project::note_damage(e.to_string()); None } }).unwrap_or_default()
}

/// Registry of the shaders currently defined in the SHADERS tab, for other tabs (Build renders / exports materials that reference a `ShaderDef::id`).
/// Returns `(version, list)`; the version only changes when the list changes.
pub fn published_shaders() -> (u64, Arc<Vec<ShaderDef>>) { let g = PUBLISHED.lock().unwrap_or_else(|e| e.into_inner()); (g.0, g.1.clone().unwrap_or_default()) }
static PUBLISHED: std::sync::Mutex<(u64, Option<Arc<Vec<ShaderDef>>>)> = std::sync::Mutex::new((0, None));
/// Publish the current shader list (called by the SHADERS tab every frame it is visible and after loading a project; a no-op when unchanged).
pub fn publish_shaders(list: &[ShaderDef]) {
    let mut g = PUBLISHED.lock().unwrap_or_else(|e| e.into_inner()); if g.1.as_ref().is_some_and(|c| c.as_slice() == list) { return; } g.0 += 1; g.1 = Some(Arc::new(list.to_vec()));
}

pub struct ShadersTab {
    gpu: Gpu, preview: preview::Preview, shaders: Vec<ShaderDef>, cur: Option<usize>,
    editing: bool, edit_buf: String, rename: Option<(usize, String)>,
    shape: usize, spin: bool, fog: bool, vcdemo: bool, tex: Option<u32>, yaw: f32, pitch: f32, dist: f32, angle: f32, time: f32,
    status: String, drawn: bool,
    fx: crate::screenfx::ui::FxLab, fx_mode: bool,
}

pub fn new(gpu: &Gpu, rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    let first = ShaderDef::new("PSX Unlit", "psx"); publish_shaders(std::slice::from_ref(&first));
    Box::new(ShadersTab { gpu: gpu.clone(), preview: preview::Preview::new(gpu, rs), shaders: vec![first], cur: Some(0), editing: false, edit_buf: String::new(), rename: None,
        shape: 0, spin: true, fog: false, vcdemo: true, tex: None, yaw: 0.6, pitch: 0.35, dist: 3.2, angle: 0.0, time: 0.0, status: String::new(), drawn: false, fx: crate::screenfx::ui::FxLab::new(gpu, rs), fx_mode: std::env::var("KILN_FX_MODE").is_ok() })
}

fn safe_name(n: &str) -> String {
    let mut out = String::new(); let mut run = false;
    for c in n.chars() { if c.is_alphanumeric() || c == '_' || c == '.' || c == '-' { out.push(c); run = false; } else if !run { out.push('_'); run = true; } }
    if out.is_empty() { "shader".into() } else { out }
}

impl ShadersTab {
    fn code(&self) -> String { self.cur.map(|i| generate_godot_shader(&self.shaders[i])).unwrap_or_default() }
    fn select(&mut self, i: Option<usize>) { self.cur = i; self.editing = false; self.rename = None; }
    fn create(&mut self, key: &str, label: &str) { self.shaders.push(ShaderDef::new(label, key)); let n = self.shaders.len() - 1; self.select(Some(n)); }
    fn duplicate(&mut self) {
        let Some(i) = self.cur else { return };
        let mut d = self.shaders[i].clone(); d.id = ShaderDef::new("", "psx").id; d.name = format!("{} copy", d.name);
        self.shaders.push(d); let n = self.shaders.len() - 1; self.select(Some(n));
    }
    fn delete(&mut self) {
        let Some(i) = self.cur else { return };
        self.shaders.remove(i); let n = if self.shaders.is_empty() { None } else { Some(i.min(self.shaders.len() - 1)) }; self.select(n);
    }
    fn download(&mut self) {
        let Some(i) = self.cur else { return };
        if let Some(p) = crate::unity::pipeline() { let n = safe_name(&self.shaders[i].name); let name = format!("{n}.shader"); let code = crate::unity::shader::spatial(&self.code(), &n, p).into_bytes(); super::fd::save_bytes(move || rfd::FileDialog::new().set_file_name(&name).add_filter("Unity shader", &["shader"]), code); return; }
        let name = format!("{}.gdshader", safe_name(&self.shaders[i].name));
        let code = self.code().into_bytes(); super::fd::save_bytes(move || rfd::FileDialog::new().set_file_name(&name).add_filter("Godot shader", &["gdshader"]), code);
    }
    fn export_all(&mut self) {
        if let Some(p) = crate::unity::pipeline() { let files: Vec<(String, String)> = self.shaders.iter().map(|s| { let n = safe_name(&s.name); (format!("{n}.shader"), crate::unity::shader::spatial(&generate_godot_shader(s), &n, p)) }).collect();
            super::fd::save_into(|| rfd::FileDialog::new().set_title("Save every shader into this folder"), move |dir| { let n = files.iter().filter(|(f, c)| std::fs::write(dir.join(f), c).is_ok()).count(); Ok(format!("Wrote {n} .shader files to {}", dir.display())) }); return; }
        let files: Vec<(String, String)> = self.shaders.iter().map(|s| (format!("{}.gdshader", safe_name(&s.name)), generate_godot_shader(s))).collect();
        super::fd::save_into(|| rfd::FileDialog::new().set_title("Save every shader into this folder"), move |dir| { let n = files.iter().filter(|(f, c)| std::fs::write(dir.join(f), c).is_ok()).count(); Ok(format!("Wrote {n} .gdshader files to {}", dir.display())) });
    }

    // ------------------------------------------------------------ panels
    fn list_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0); ui.label(RichText::new("Shaders").strong());
        let mut new: Option<(&str, &str)> = None; let (mut dup, mut del, mut all) = (false, false, false);
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("+ New", |ui| { for (k, l) in PRESETS { if ui.button(*l).clicked() { new = Some((k, l)); ui.close(); } } });
            if ui.button("Duplicate").clicked() { dup = true; }
            if ui.button("Delete").clicked() { del = true; }
        });
        if ui.button(if crate::unity::is_unity() { "Export all .shader…" } else { "Export all .gdshader…" }).clicked() { all = true; }
        ui.separator();
        let mut pick = None; let mut start_rename = None; let mut commit: Option<(usize, String)> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for i in 0..self.shaders.len() {
                if let Some((ri, buf)) = self.rename.as_mut().filter(|(ri, _)| *ri == i) {
                    let r = ui.add(egui::TextEdit::singleline(buf).desired_width(f32::INFINITY)); r.request_focus();
                    if r.lost_focus() { if ui.input(|x| x.key_pressed(egui::Key::Escape)) { commit = Some((*ri, String::new())); } else { commit = Some((*ri, buf.clone())); } }
                    continue;
                }
                let s = &self.shaders[i];
                let r = ui.horizontal_wrapped(|ui| { let r = ui.selectable_label(self.cur == Some(i), &s.name); if s.custom.is_some() { ui.small(RichText::new("code").color(Color32::from_rgb(0xff, 0x6a, 0x3d))); } r }).inner;
                if r.double_clicked() { start_rename = Some((i, s.name.clone())); } else if r.clicked() { pick = Some(i); }
            }
            if self.shaders.is_empty() { ui.weak("No shaders yet."); }
        });
        ui.separator(); ui.weak("Double-click to rename.");
        if let Some((i, n)) = commit { if !n.trim().is_empty() { self.shaders[i].name = n.trim().to_string(); } self.rename = None; }
        if let Some(r) = start_rename { self.rename = Some(r); }
        if let Some(i) = pick { self.select(Some(i)); }
        if let Some((k, l)) = new { self.create(k, l); }
        if dup { self.duplicate(); } if del { self.delete(); } if all { self.export_all(); }
    }

    fn fx_panel(&mut self, ui: &mut egui::Ui) {
        let Some(ci) = self.cur else { ui.add_space(8.0); ui.weak("No shader selected."); return };
        let d = &mut self.shaders[ci];
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut group = "";
            for ef in effects() {
                if ef.group != group { group = ef.group; ui.add_space(8.0); ui.label(RichText::new(group.to_uppercase()).small().color(Color32::from_rgb(0xff, 0x6a, 0x3d))); ui.separator(); }
                card(ui, ef, d);
            }
        });
    }

    fn code_panel(&mut self, ui: &mut egui::Ui) {
        let Some(ci) = self.cur else { return };
        let is_custom = self.shaders[ci].custom.is_some();
        let code = self.code();
        let (mut copy, mut dl, mut toggle, mut reset) = (false, false, false, false);
        ui.horizontal(|ui| {
            ui.label(RichText::new(if crate::unity::is_unity() { "SOURCE (Godot shader language) - exports translated for Unity" } else { "GODOT 4 - .gdshader" }).small().color(Color32::from_rgb(0x5f, 0xa8, 0xff)));
            if ui.small_button("Copy").clicked() { copy = true; }
            if ui.small_button(if crate::unity::is_unity() { "Download .shader" } else { "Download .gdshader" }).clicked() { dl = true; }
            if ui.add(egui::Button::new(if self.editing { "Done editing" } else { "Edit as code" }).small().selected(self.editing)).clicked() { toggle = true; }
            if ui.add_enabled(is_custom, egui::Button::new("Reset to generated").small()).clicked() { reset = true; }
            if !self.status.is_empty() { ui.weak(&self.status); }
        });
        if is_custom { ui.label(RichText::new("Custom code: preview uses the last generated effects, not your edits. Effect cards no longer change the exported code.").color(Color32::BLACK).background_color(Color32::from_rgb(0xe8, 0x7a, 0x1c))); }
        ui.separator();
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            if self.editing {
                let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| { let mut job = highlight::layout_job(text.as_str()); job.wrap.max_width = wrap; ui.fonts_mut(|f| f.layout_job(job)) };
                let r = ui.add(egui::TextEdit::multiline(&mut self.edit_buf).code_editor().lock_focus(true).desired_width(f32::INFINITY).desired_rows(12).layouter(&mut layouter));
                if r.changed() { self.shaders[ci].custom = Some(self.edit_buf.clone()); }
            } else {
                ui.add(egui::Label::new(highlight::layout_job(&code)).selectable(true).wrap_mode(egui::TextWrapMode::Extend));
            }
        });
        if copy { ui.ctx().copy_text(code.clone()); self.status = "Shader copied".into(); }
        if dl { self.download(); }
        if toggle { self.editing = !self.editing; if self.editing { self.edit_buf = code; } }
        if reset { self.shaders[ci].custom = None; self.editing = false; }
    }

    fn preview_panel(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        let Some(ci) = self.cur else { ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(0x14, 0x11, 0x0e)); ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "No shader selected", egui::FontId::proportional(14.0), Color32::GRAY); return };
        if resp.dragged() { let dl = resp.drag_delta(); self.yaw -= dl.x * 0.01; self.pitch = (self.pitch + dl.y * 0.01).clamp(-1.4, 1.4); }
        if resp.hovered() { let s = ui.input(|i| i.smooth_scroll_delta.y); if s != 0.0 { self.dist = (self.dist * (-s * 0.003).exp()).clamp(1.5, 14.0); } }
        if self.spin { self.angle += cx.dt * 0.6; } self.time += cx.dt;
        let ppp = ui.ctx().pixels_per_point();
        let view = preview::View { shape: self.shape, fog: self.fog, vcdemo: self.vcdemo, yaw: self.yaw, pitch: self.pitch, dist: self.dist, angle: self.angle, time: self.time,
            size: ((rect.width() * ppp).round().max(16.0) as u32, (rect.height() * ppp).round().max(16.0) as u32) };
        let tex = self.tex.and_then(|id| cx.shared.texture(id));
        let id = self.preview.render(&self.shaders[ci], &view, tex);
        self.drawn = true;
        ui.painter().image(id, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        // floating controls
        egui::Area::new(ui.scope_id().with("sl_bar")).order(egui::Order::Foreground).fixed_pos(rect.min + vec2(10.0, 10.0)).show(ui.ctx(), |ui| {
            egui::Frame::window(ui.style()).inner_margin(6.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, s) in SHAPES.iter().enumerate() { if ui.selectable_label(self.shape == i, *s).clicked() { self.shape = i; } }
                    ui.separator(); ui.label("Tex");
                    let cur = self.tex.and_then(|id| cx.shared.texture(id)).map_or("checker".to_string(), |t| t.name.clone());
                    egui::ComboBox::from_id_salt("sl_tex").selected_text(cur).width(110.0).show_ui(ui, |ui| {
                        if ui.selectable_label(self.tex.is_none(), "checker").clicked() { self.tex = None; }
                        for t in &cx.shared.textures { if ui.selectable_label(self.tex == Some(t.id), &t.name).clicked() { self.tex = Some(t.id); } }
                    });
                    ui.checkbox(&mut self.fog, "Fog"); ui.checkbox(&mut self.vcdemo, "V-color demo"); ui.checkbox(&mut self.spin, "Spin");
                });
            });
        });
        ui.ctx().request_repaint();
    }
}

/// One effect card: header (enable checkbox + title) and parameter rows.
fn card(ui: &mut egui::Ui, ef: &Effect, d: &mut ShaderDef) {
    let r = d.resolve(); let o = r[ef.key].clone(); let mut on = o.on;
    let id = ui.make_persistent_id(("sl_fx", ef.key));
    let st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, o.on);
    let mut toggled = false;
    st.show_header(ui, |ui| {
        if !ef.always && ui.checkbox(&mut on, "").changed() { toggled = true; }
        ui.label(RichText::new(ef.label).strong());
    }).body(|ui| {
        if !ef.desc.is_empty() { ui.weak(ef.desc); }
        for q in &ef.params {
            if !o.shows(q.when) { continue; }
            ui.horizontal_wrapped(|ui| {
                ui.add_sized([110.0, 18.0], egui::Label::new(q.label).truncate());
                let v = &o.v[q.key];
                match q.kind {
                    Kind::Float { min, max, step } => { let mut x = v.as_f64().unwrap_or(0.0); if ui.add(crate::theme::slider(&mut x, min..=max).step_by(step).max_decimals(3)).changed() { d.set(ef.key, q.key, json!(x)); } }
                    Kind::Int { min, max } => { let mut x = v.as_f64().unwrap_or(0.0).round() as i32; if ui.add(crate::theme::drag_value(&mut x).range(min..=max).speed(0.5)).changed() { d.set(ef.key, q.key, json!(x)); } }
                    Kind::Bool => { let mut x = o.b(q.key); if ui.checkbox(&mut x, "").changed() { d.set(ef.key, q.key, json!(x)); } }
                    Kind::Color => { let c = hex_rgb(v.as_str().unwrap_or("")); let mut a = [(c[0] * 255.0).round() as u8, (c[1] * 255.0).round() as u8, (c[2] * 255.0).round() as u8];
                        if ui.color_edit_button_srgb(&mut a).changed() { d.set(ef.key, q.key, json!(rgb_hex(a))); } }
                    Kind::Choice(opts) => { let mut cur = o.s(q.key).to_string(); let before = cur.clone();
                        egui::ComboBox::from_id_salt((ef.key, q.key)).selected_text(&cur).show_ui(ui, |ui| { for op in opts { ui.selectable_value(&mut cur, op.to_string(), *op); } });
                        if cur != before { d.set(ef.key, q.key, json!(cur)); } }
                    Kind::Vec2 { min, max } => { let mut a = o.v2(q.key); let mut ch = false;
                        ui.label("x"); ch |= ui.add(crate::theme::drag_value(&mut a[0]).range(min..=max).speed(0.1).max_decimals(3)).changed();
                        ui.label("y"); ch |= ui.add(crate::theme::drag_value(&mut a[1]).range(min..=max).speed(0.1).max_decimals(3)).changed();
                        if ch { d.set(ef.key, q.key, json!([a[0], a[1]])); } }
                }
            });
        }
    });
    if toggled { d.set(ef.key, "on", json!(on)); let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, on); st.set_open(on); st.store(ui.ctx()); }
    let _ = When::Always;
}

impl Tab for ShadersTab {
    fn assets(&self) -> Vec<library::Provided> {
        self.shaders.iter().map(|d| { let def = d.clone(); let name = d.name.clone(); library::Provided { source: "shaders".into(), kind: library::AssetKind::Shader, name: d.name.clone(), detail: "Godot 4 shader".into(),
            files: std::sync::Arc::new(move || { let n = name.replace(['/', '\\', ' '], "_"); match crate::unity::pipeline() { Some(p) => vec![(format!("{n}.shader"), crate::unity::shader::spatial(&generate_godot_shader(&def), &n, p).into_bytes())], None => vec![(format!("{n}.gdshader"), generate_godot_shader(&def).into_bytes())] } }) } }).collect()
    }
    fn id(&self) -> &'static str { "shaders" }
    fn shell_undo(&self) -> bool { true }
    // ---- help overlay text (QA) ----
    fn help(&self) -> &'static str { "Drag in the preview - orbit      Scroll - zoom\nDouble-click a shader name - rename (Enter commits, Esc cancels)\nTick an effect card to enable it, click its arrow to open the sliders" }
    fn title(&self) -> &'static str { "SHADERS" }
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut TabCtx) {
        publish_shaders(&self.shaders);
        egui::Panel::top("sl_mode").frame(crate::theme::bar_card()).show(ui, |ui| ui.horizontal(|ui| { ui.selectable_value(&mut self.fx_mode, false, "3D shader stack"); ui.selectable_value(&mut self.fx_mode, true, "Screen FX (god rays, rain, bloom...)"); }));
        if self.fx_mode { self.fx.ui(ui, cx); return; }
        egui::Panel::left("sl_list").default_size(210.0).size_range(180.0..=320.0).frame(crate::theme::card()).show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.list_panel(ui)));
        egui::Panel::right("sl_fx").default_size(320.0).size_range(230.0..=380.0).frame(crate::theme::card()).show(ui, |ui| crate::theme::fixed_panel(ui, |ui| self.fx_panel(ui)));
        egui::Panel::bottom("sl_code").default_size(300.0).resizable(true).frame(crate::theme::card()).show(ui, |ui| self.code_panel(ui));
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.preview_panel(ui, cx));
    }
    fn open_path(&mut self, p: &Path, _cx: &mut TabCtx) -> bool {
        if p.extension().is_none_or(|e| e != "gdshader") { return false; }
        let Ok(text) = std::fs::read_to_string(p) else { return false };
        let mut d = ShaderDef::new(&p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), "psx"); d.custom = Some(text);
        self.shaders.push(d); let n = self.shaders.len() - 1; self.select(Some(n)); true
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let cur = self.cur.and_then(|i| self.shaders.get(i)).map(|s| s.id.clone());
        vec![(ENTRY.into(), serde_json::to_vec(&json!({"shaders": self.shaders, "cur": cur})).unwrap_or_default()), ("screenfx.json".into(), self.fx.save())]
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        if let Some(b) = e.get("screenfx.json") { self.fx.load(b); }
        let Some(b) = e.get(ENTRY) else { return };
        self.shaders = shaders_from_entries(e);
        let cur = crate::project::parse::<serde_json::Value>(b).and_then(|v| v["cur"].as_str().map(String::from));
        let i = cur.and_then(|c| self.shaders.iter().position(|s| s.id == c)).or(if self.shaders.is_empty() { None } else { Some(0) });
        self.select(i); publish_shaders(&self.shaders);
    }
    fn ready(&self) -> bool { self.drawn || self.fx.drawn }
    fn test_scenario(&mut self, cx: &mut TabCtx) {
        // a procedural brick texture published to the shared library
        let (w, h) = (64u32, 64u32); let mut px = vec![255u8; (w * h * 4) as usize];
        for y in 0..h { for x in 0..w { let row = y / 16; let xo = (x + if row % 2 == 1 { 16 } else { 0 }) % 32; let mortar = y % 16 < 2 || xo < 2;
            let c: [u8; 3] = if mortar { [150, 140, 125] } else { [170 + ((x * 7 + y * 3) % 30) as u8, 80 + ((x * 5) % 20) as u8, 60] }; let o = ((y * w + x) * 4) as usize; px[o..o + 3].copy_from_slice(&c); } }
        let tex = cx.shared.add_texture("brick", w, h, px);
        self.shaders.clear();
        for (k, l) in [("psx", "PSX Unlit"), ("water", "Water"), ("toon", "Toon"), ("triplanar_stone", "Triplanar Stone"), ("glow_pulse", "Glow Pulse")] { self.shaders.push(ShaderDef::new(l, k)); }
        // build a lava + wave + rim stack on top of the lava preset
        let mut lava = ShaderDef::new("Lava Rim", "lava"); lava.set("rim", "on", json!(true)); lava.set("rim", "color", json!("#ffcc66")); lava.set("wave", "amp", json!(0.1)); lava.set("wave", "freq", json!(4.0));
        self.shaders.push(lava); let n = self.shaders.len() - 1; self.select(Some(n));
        if let Ok(k) = std::env::var("KILN_SL_PRESET") { self.shaders.push(ShaderDef::new(&k, &k)); let n = self.shaders.len() - 1; self.select(Some(n)); }
        self.tex = Some(tex); self.shape = std::env::var("KILN_SL_SHAPE").ok().and_then(|s| s.parse().ok()).unwrap_or(3); self.fog = true; self.spin = false; self.angle = 0.9; self.time = 1.3;
        // round-trip through the project entries
        let saved: HashMap<String, Vec<u8>> = self.save_entries(cx).into_iter().collect(); let before = self.shaders.clone();
        self.load_entries(&saved, cx);
        eprintln!("shaders scenario: roundtrip {} ({} shaders), code {} bytes, pipeline builds so far {}", if before == self.shaders { "ok" } else { "MISMATCH" }, self.shaders.len(), self.code().len(), self.preview.builds);
        let _ = &self.gpu;
    }
}
