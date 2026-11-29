use super::music::sfx::{self, SfxParams};
use crate::{tabs::{fd, notify, Level, Tab, TabCtx}, theme};
use eframe::egui::{self, pos2, vec2, Rect, Stroke};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

const RATE: u32 = 44100;
const GROUPS: [(&str, &[&str]); 5] = [("Envelope", &["attack", "sustain", "punch", "decay"]), ("Pitch", &["base_freq", "freq_limit", "slide", "dslide", "vib_depth", "vib_speed", "arp_mod", "arp_speed"]), ("Tone", &["duty", "duty_ramp", "repeat", "pha_offset", "pha_ramp"]), ("Filters", &["lpf", "lpf_ramp", "lpf_res", "hpf", "hpf_ramp"]), ("Output", &["volume", "bits", "crush"])];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)] #[serde(default)]
struct Sound { name: String, params: SfxParams }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Doc { sounds: Vec<Sound>, current: usize }
impl Default for Doc { fn default() -> Self { Doc { sounds: vec![Sound { name: "Coin".into(), params: sfx::preset("pickup", 7) }], current: 0 } } }

pub struct SoundFx { doc: Doc, seen: Doc, rev: u64, wave: Vec<f32>, made_from: Option<SfxParams>, auto: bool, locked: Vec<&'static str>, seed: i64, history: Vec<SfxParams>, play_soon: bool }
pub fn new() -> Box<dyn Tab> { Box::new(SoundFx::fresh()) }

impl SoundFx {
    fn fresh() -> SoundFx { SoundFx { doc: Doc::default(), seen: Doc::default(), rev: 0, wave: vec![], made_from: None, auto: true, locked: vec![], seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as i64), history: vec![], play_soon: false } }
    fn current(&mut self) -> &mut Sound { if self.doc.sounds.is_empty() { self.doc.sounds.push(Sound { name: "Sound".into(), params: SfxParams::default() }); } self.doc.current = self.doc.current.min(self.doc.sounds.len() - 1); let i = self.doc.current; &mut self.doc.sounds[i] }
    fn roll(&mut self) -> i64 { self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.seed >> 17).rem_euclid(1_000_000) }
    fn change(&mut self, mut to: SfxParams) {
        let from = self.current().params.clone(); for key in &self.locked { to.set(key, from.get(key)); }
        if to != from { self.history.push(from); if self.history.len() > 100 { self.history.remove(0); } self.current().params = to; self.play_soon = true; }
    }
    fn render(&mut self) -> bool { let p = self.current().params.clone(); if self.made_from.as_ref() == Some(&p) { return false; } self.wave = sfx::generate(&p, RATE); self.made_from = Some(p); true }
    fn play(&mut self) { self.render(); crate::sfx::play::stop(); crate::sfx::play::pcm(Arc::new(crate::sfx::Pcm { data: self.wave.clone(), rate: RATE as f32 }), 1.0, 0.0, 0); }
    fn file_name(name: &str) -> String { let s: String = name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect(); format!("{}.wav", if s.trim().is_empty() { "sound" } else { s.trim() }) }
    fn wav_of(p: &SfxParams) -> Vec<u8> { crate::sfx::bank::wav(&crate::sfx::Pcm { data: sfx::generate(p, RATE), rate: RATE as f32 }) }
}

impl Tab for SoundFx {
    fn id(&self) -> &'static str { "soundfx" }
    fn title(&self) -> &'static str { "SOUND FX" }
    #[cfg(test)] fn make_example(&mut self, _cx: &mut TabCtx) {
        self.doc.sounds = [("Coin", "pickup"), ("Jump", "jump"), ("Laser", "laser"), ("Explosion", "explosion"), ("Hurt", "hit"), ("Power up", "powerup"), ("Menu blip", "blip")].iter().enumerate().map(|(i, (name, kind))| Sound { name: name.to_string(), params: sfx::preset(kind, 11 + i as i64) }).collect();
        self.doc.current = 0;
    }
    fn hidden(&mut self, _ctx: &egui::Context) { crate::sfx::play::stop(); }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone(); self.current();
        if !ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) { self.play(); }
        let (mut play, mut back, mut export, mut export_all, mut bank) = (false, false, false, false, false); let can_back = !self.history.is_empty(); let auto = &mut self.auto;
        theme::top_bar(ui, "soundfx", |ui| {
            if theme::primary_button(ui, "play", "Play", "Space").clicked() { play = true; }
            ui.checkbox(auto, "Play after every change");
            if ui.add_enabled(can_back, egui::Button::new("◀ Back")).on_hover_text("The sound as it was before the last change").clicked() { back = true; }
        }, |ui| {
            if ui.button("Export WAV…").clicked() { export = true; }
            if ui.button("Export all…").on_hover_text("Every sound in the list, as WAV files in one folder").clicked() { export_all = true; }
            if ui.button("Send to sound bank").on_hover_text("So Rig, Animate and Audio can use it").clicked() { bank = true; }
        });
        if play { self.play(); }
        if back && let Some(p) = self.history.pop() { self.current().params = p; self.play_soon = true; }
        if export { let s = self.current().clone(); let bytes = Self::wav_of(&s.params); let file = Self::file_name(&s.name); fd::save_bytes(move || crate::tabs::fd::Dialog::new().set_title("Export the sound").add_filter("WAV", &["wav"]).set_file_name(file), bytes); }
        if export_all { let list = self.doc.sounds.clone(); fd::save_into(|| crate::tabs::fd::Dialog::new().set_title("Folder for the WAV files"), move |dir| { let mut used = std::collections::HashSet::new(); for (k, s) in list.iter().enumerate() { let mut file = SoundFx::file_name(&s.name); if !used.insert(file.clone()) { file = file.replace(".wav", &format!(" {}.wav", k + 1)); } std::fs::write(dir.join(file), SoundFx::wav_of(&s.params)).map_err(|e| e.to_string())?; } Ok(format!("Exported {} sounds", list.len())) }); }
        if bank { let s = self.current().clone(); self.render(); let id = crate::sfx::bank().add_pcm(&s.name, &crate::sfx::Pcm { data: self.wave.clone(), rate: RATE as f32 }); crate::sfx::bank().file_as(id, "sound fx", "Sound FX"); notify(Level::Success, format!("“{}” is in the sound bank", s.name)); }
        egui::Panel::left("soundfx_make").default_size(190.0).size_range(160.0..=260.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            theme::section(ui, "Make a");
            for (kind, label) in sfx::PRESET_LABELS { if ui.add(egui::Button::new(*label).min_size(vec2(ui.available_width(), 28.0))).on_hover_text("Each click rolls a new one").clicked() { let seed = self.roll(); self.change(sfx::preset(kind, seed)); self.current().name = label.to_string(); } }
            if ui.add(egui::Button::new(egui::RichText::new("Mutate").strong()).min_size(vec2(ui.available_width(), 28.0))).on_hover_text("A close variation of this sound").clicked() { let seed = self.roll(); let p = sfx::mutate(&self.current().params, 0.12, seed); self.change(p); }
            theme::section(ui, "My sounds");
            let mut remove = None;
            for k in 0..self.doc.sounds.len() { ui.horizontal(|ui| { let name = self.doc.sounds[k].name.clone(); if ui.add(egui::Button::selectable(k == self.doc.current, if name.is_empty() { "Untitled".to_string() } else { name }).truncate().min_size(vec2((ui.available_width() - 26.0).max(40.0), 22.0))).clicked() { self.doc.current = k; self.history.clear(); self.play_soon = true; } if self.doc.sounds.len() > 1 && theme::icon_btn(ui, "close", "").on_hover_text("Remove").clicked() { remove = Some(k); } }); }
            if let Some(k) = remove { self.doc.sounds.remove(k); if self.doc.current >= k && self.doc.current > 0 { self.doc.current -= 1; } self.history.clear(); }
            if ui.button("+ Keep a copy").on_hover_text("Keeps this one and carries on with a copy").clicked() { let mut copy = self.current().clone(); copy.name = format!("{} {}", copy.name, self.doc.sounds.len() + 1); self.doc.sounds.push(copy); self.doc.current = self.doc.sounds.len() - 1; self.history.clear(); }
        }); }));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0).inner_margin(egui::Margin::same(12))).show(ui, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.current().name).id(egui::Id::new("soundfx_name")).hint_text("Name").desired_width(280.0).font(egui::FontId::new(16.0, theme::semibold())));
            self.render();
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), egui::Sense::click()); let p = ui.painter_at(r); p.rect_filled(r, 6.0, theme::INK1); p.line_segment([pos2(r.left(), r.center().y), pos2(r.right(), r.center().y)], Stroke::new(1.0, theme::LINE));
            let wide = r.width().max(1.0) as usize; let step = (self.wave.len() as f32 / wide as f32).max(1.0);
            for x in 0..wide { let from = (x as f32 * step) as usize; if from >= self.wave.len() { break; } let part = &self.wave[from..(from + step.ceil() as usize).min(self.wave.len())]; let (low, high) = part.iter().fold((0.0f32, 0.0f32), |a, v| (a.0.min(*v), a.1.max(*v))); p.rect_filled(Rect::from_min_max(pos2(r.left() + x as f32, r.center().y - high * 56.0), pos2(r.left() + x as f32 + 1.0, r.center().y - low * 56.0 + 1.0)), 0.0, theme::EMBER); }
            p.text(r.right_top() + vec2(-8.0, 6.0), egui::Align2::RIGHT_TOP, format!("{:.2} s", self.wave.len() as f32 / RATE as f32), egui::FontId::monospace(12.0), theme::BONE3);
            if resp.on_hover_text("Click to play").clicked() { self.play(); }
            ui.add_space(8.0);
            let mut params = self.current().params.clone();
            ui.horizontal(|ui| { ui.label(egui::RichText::new("Wave").color(theme::BONE2)); for (k, name) in sfx::WAVES.iter().enumerate() { if ui.selectable_label(params.wave.round() as usize == k, *name).clicked() { params.wave = k as f32; } } });
            ui.label(egui::RichText::new("Tick a lock to keep a slider still while you roll new sounds. Double-click a slider's name to reset it").small().color(theme::BONE3));
            let columns = ((ui.available_width() / 370.0).floor() as usize).clamp(1, 3);
            ui.spacing_mut().item_spacing.x = 24.0; ui.columns(columns, |cols| {
                for (g, (title, keys)) in GROUPS.iter().enumerate() {
                    let ui = &mut cols[g % columns]; theme::section(ui, title);
                    for key in *keys {
                        let Some((low, high, stride, label)) = sfx::range(key) else { continue };
                        ui.horizontal(|ui| {
                            let mut locked = self.locked.contains(key); if ui.checkbox(&mut locked, "").on_hover_text("Keep this one when rolling").changed() { if locked { self.locked.push(key); } else { self.locked.retain(|x| x != key); } }
                            if ui.add_sized([120.0, 18.0], egui::Label::new(egui::RichText::new(label).small().color(theme::BONE2)).truncate().sense(egui::Sense::click())).double_clicked() { params.set(key, SfxParams::default().get(key)); }
                            let mut v = params.get(key); ui.spacing_mut().slider_width = (ui.available_width() - 92.0).max(40.0);
                            if ui.add(egui::Slider::new(&mut v, low..=high).step_by(stride as f64).max_decimals(3)).changed() { params.set(key, v); }
                        });
                    }
                }
            });
            if params != self.current().params { let held = std::mem::take(&mut self.locked); self.change(params); self.locked = held; self.play_soon = self.auto; }
        }); });
        if self.play_soon && !ctx.input(|i| i.pointer.any_down()) { self.play_soon = false; if self.auto { self.play(); } }
        if self.doc != self.seen && !ctx.input(|i| i.pointer.any_down()) { self.rev += 1; self.seen = self.doc.clone(); }
    }
    fn help(&self) -> &'static str { "Pick a kind on the left (Coin, Laser, Explosion…): every click rolls a new one. Mutate makes a close variation, Back returns to the one before\nShape it with the sliders; tick a lock to keep a slider while rolling\nSpace or a click on the wave plays it\nKeep a copy builds a set; Export all writes them as WAV files. Send to sound bank makes it usable in Rig, Animate and Audio" }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.doc == Doc::default() { vec![] } else { vec![("soundfx.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())] } }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) { let rev = self.rev + 1; *self = SoundFx { rev, ..SoundFx::fresh() }; if let Some(d) = e.get("soundfx.json").and_then(|b| crate::project::parse::<Doc>(b)) { self.doc = d; } self.seen = self.doc.clone(); }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = SoundFx { rev, ..SoundFx::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn rolling_keeps_locked_sliders_and_back_returns() {
        let mut s = SoundFx::fresh(); let first = s.current().params.clone(); s.locked.push("decay"); s.change(sfx::preset("explosion", 3)); assert_eq!(s.current().params.decay, first.decay); assert_ne!(s.current().params, first);
        assert!(s.render() && !s.wave.is_empty() && !s.render()); assert_eq!(s.history.pop(), Some(first)); assert_eq!(&SoundFx::wav_of(&s.current().params.clone())[..4], b"RIFF"); assert_eq!(SoundFx::file_name("a/b: c"), "a_b_ c.wav");
    }
}
