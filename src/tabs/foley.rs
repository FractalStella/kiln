//! Foley: a library of short sounds. Import or record them, tag and rate them, trim and shape each one, find them again by name
//! or tag, then export the chosen ones as WAV or send them to the project's sound bank (where the other modules can use them).
use crate::{sfx::{self, Pcm}, tabs::{fd, notify, studio::rec::Recorder, Level, Tab, TabCtx}, theme};
use eframe::egui::{self, pos2, vec2, Rect, Stroke};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

const CATEGORIES: [&str; 9] = ["Footsteps", "Impacts", "Cloth", "UI", "Voice", "Ambience", "Magic", "Creature", "Other"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
struct Sound { id: u32, name: String, ext: String, tags: Vec<String>, cat: u8, rating: u8, notes: String, /** seconds kept from the start and the end */ trim: [f32; 2], gain_db: f32, fade: [f32; 2], normalise: bool, len: f32 }
impl Default for Sound { fn default() -> Self { Sound { id: 0, name: String::new(), ext: "wav".into(), tags: vec![], cat: 8, rating: 0, notes: String::new(), trim: [0.0, 0.0], gain_db: 0.0, fade: [0.0, 0.0], normalise: false, len: 0.0 } } }
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
struct Doc { sounds: Vec<Sound>, next: u32 }
/// A sound's original file and its decoded samples.
struct Clip { bytes: Arc<Vec<u8>>, pcm: Arc<Pcm> }

pub struct Foley { doc: Doc, seen: Doc, rev: u64, clips: HashMap<u32, Clip>, sel: Option<u32>, picked: Vec<u32>, find: String, cat_f: Option<u8>, stars_f: u8, rec: Option<Recorder>, new_tag: String, drag: Option<u8>, todo: Vec<&'static str> }
pub fn new() -> Box<dyn Tab> { Box::new(Foley::fresh()) }

/// The sound as it will be used: trimmed, faded, with its gain (or normalised).
fn processed(s: &Sound, p: &Pcm) -> Pcm {
    let n = p.data.len(); let r = p.rate.max(1.0); let a = ((s.trim[0] * r) as usize).min(n); let b = n.saturating_sub((s.trim[1] * r) as usize).max(a);
    let mut d: Vec<f32> = p.data[a..b].to_vec(); let len = d.len();
    let gain = if s.normalise { 0.98 / d.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6) } else { 10f32.powf(s.gain_db / 20.0) };
    let (fi, fo) = ((s.fade[0] * r) as usize, (s.fade[1] * r) as usize);
    for (i, v) in d.iter_mut().enumerate() { let mut g = gain; if fi > 0 && i < fi { g *= i as f32 / fi as f32; } if fo > 0 && i + fo > len { g *= (len - i) as f32 / fo as f32; } *v = (*v * g).clamp(-1.0, 1.0); }
    Pcm { data: d, rate: p.rate }
}
impl Foley {
    fn fresh() -> Foley { Foley { doc: Doc::default(), seen: Doc::default(), rev: 0, clips: HashMap::new(), sel: None, picked: vec![], find: String::new(), cat_f: None, stars_f: 0, rec: None, new_tag: String::new(), drag: None, todo: vec![] } }
    fn add(&mut self, name: &str, ext: &str, bytes: Vec<u8>) -> Result<(), String> {
        let pcm = sfx::bank::decode(&bytes)?; self.doc.next += 1; let id = self.doc.next; let len = pcm.data.len() as f32 / pcm.rate.max(1.0);
        let lower = name.to_lowercase(); let cat = [("step", 0u8), ("foot", 0), ("hit", 1), ("punch", 1), ("impact", 1), ("cloth", 2), ("click", 3), ("ui", 3), ("button", 3), ("voice", 4), ("moan", 4), ("breath", 4), ("amb", 5), ("rain", 5), ("magic", 6), ("spell", 6), ("growl", 7), ("roar", 7)].iter().find(|(k, _)| lower.contains(k)).map_or(8, |x| x.1);
        self.doc.sounds.push(Sound { id, name: name.to_string(), ext: ext.to_string(), cat, len, ..Sound::default() }); self.clips.insert(id, Clip { bytes: Arc::new(bytes), pcm: Arc::new(pcm) }); self.sel = Some(id); Ok(())
    }
    fn add_file(&mut self, p: &std::path::Path) -> bool {
        let name = p.file_stem().map_or_else(|| "sound".into(), |s| s.to_string_lossy().to_string()); let ext = p.extension().map_or_else(|| "wav".into(), |e| e.to_string_lossy().to_lowercase());
        match std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| self.add(&name, &ext, b)) { Ok(()) => true, Err(e) => { notify(Level::Warn, format!("{}: {e}", p.display())); false } }
    }
    fn shown(&self) -> Vec<usize> {
        let f = self.find.trim().to_lowercase();
        (0..self.doc.sounds.len()).filter(|k| { let s = &self.doc.sounds[*k]; self.cat_f.is_none_or(|c| s.cat == c) && s.rating >= self.stars_f && (f.is_empty() || s.name.to_lowercase().contains(&f) || s.tags.iter().any(|t| t.contains(&f)) || s.notes.to_lowercase().contains(&f)) }).collect()
    }
    fn chosen(&self) -> Vec<u32> { if self.picked.is_empty() { self.sel.into_iter().collect() } else { self.picked.clone() } }
    fn play(&self, id: u32) { let (Some(s), Some(c)) = (self.doc.sounds.iter().find(|s| s.id == id), self.clips.get(&id)) else { return }; sfx::play::stop(); sfx::play::pcm(Arc::new(processed(s, &c.pcm)), 1.0, 1.0, 0); }
    fn run(&mut self, what: &str) {
        match what {
            "import" => fd::pick_many("foley_import", || rfd::FileDialog::new().set_title("Add sounds").add_filter("Sound", &["wav", "ogg", "mp3", "flac"])),
            "record" => match self.rec.take() {
                Some(r) => { let data = r.stop(); if data.len() < 400 { notify(Level::Warn, "Nothing was recorded"); return; } let pcm = Pcm { data, rate: r.rate as f32 }; let n = self.doc.sounds.len() + 1; let _ = self.add(&format!("Recording {n}"), "wav", sfx::bank::wav(&pcm)); }
                None => match Recorder::open(None, 0, 0.0, 0.0) { Ok(r) => { r.start(); self.rec = Some(r); } Err(e) => notify(Level::Warn, format!("Could not open the microphone: {e}")) },
            },
            "play" => { if let Some(id) = self.sel { self.play(id); } }
            "stop" => sfx::play::stop(),
            "delete" => { for id in self.chosen() { self.doc.sounds.retain(|s| s.id != id); self.clips.remove(&id); } self.sel = None; self.picked.clear(); }
            "bank" => { let ids = self.chosen(); let mut n = 0; for id in &ids { if let (Some(s), Some(c)) = (self.doc.sounds.iter().find(|s| s.id == *id), self.clips.get(id)) { sfx::bank().add_pcm(&s.name, &processed(s, &c.pcm)); n += 1; } }
                if n > 0 { notify(Level::Success, format!("Added {n} {} to the project's sound bank", if n == 1 { "sound" } else { "sounds" })); } }
            "export" => { let list: Vec<(String, Vec<u8>)> = self.chosen().iter().filter_map(|id| { let s = self.doc.sounds.iter().find(|s| s.id == *id)?; let c = self.clips.get(id)?; Some((s.name.clone(), sfx::bank::wav(&processed(s, &c.pcm)))) }).collect();
                if list.is_empty() { return; } fd::save_into(|| rfd::FileDialog::new().set_title("Folder for the WAV files"), move |dir| { for (n, b) in &list { let safe: String = n.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect(); std::fs::write(dir.join(format!("{}.wav", safe.trim())), b).map_err(|e| e.to_string())?; } Ok(format!("Exported {} sounds to {}", list.len(), dir.display())) }); }
            _ => {}
        }
    }
    fn waveform(&mut self, ui: &mut egui::Ui, id: u32) {
        let Some(clip) = self.clips.get(&id) else { return }; let Some(k) = self.doc.sounds.iter().position(|s| s.id == id) else { return }; let pcm = clip.pcm.clone();
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), egui::Sense::click_and_drag()); let p = ui.painter(); p.rect_filled(rect, 6.0, theme::INK1);
        let n = pcm.data.len().max(1); let len = n as f32 / pcm.rate.max(1.0); let cols = rect.width() as usize; let mid = rect.center().y; let s = &self.doc.sounds[k];
        let x_of = |t: f32| rect.left() + t / len.max(1e-6) * rect.width(); let (a, b) = (x_of(s.trim[0]), x_of(len - s.trim[1]));
        for c in 0..cols { let (i0, i1) = (c * n / cols, ((c + 1) * n / cols).max(c * n / cols + 1).min(n)); let (lo, hi) = pcm.data[i0..i1].iter().fold((0.0f32, 0.0f32), |m, v| (m.0.min(*v), m.1.max(*v))); let x = rect.left() + c as f32 + 0.5; let inside = x >= a && x <= b;
            p.line_segment([pos2(x, mid - hi * rect.height() * 0.46), pos2(x, mid - lo * rect.height() * 0.46)], Stroke::new(1.0, if inside { theme::EMBER_HI } else { theme::INK3 })); }
        for (x, i) in [(a, 0u8), (b, 1u8)] { p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(2.0, theme::BONE)); p.rect_filled(Rect::from_center_size(pos2(x, rect.top() + 8.0), vec2(10.0, 14.0)), 2.0, if self.drag == Some(i) { theme::EMBER } else { theme::BONE }); }
        if resp.drag_started() { if let Some(q) = resp.interact_pointer_pos() { self.drag = Some(if (q.x - a).abs() < (q.x - b).abs() { 0 } else { 1 }); } }
        if let (Some(i), Some(q)) = (self.drag, resp.interact_pointer_pos()) { if resp.dragged() { let t = ((q.x - rect.left()) / rect.width() * len).clamp(0.0, len); let s = &mut self.doc.sounds[k]; if i == 0 { s.trim[0] = t.min(len - s.trim[1] - 0.01).max(0.0); } else { s.trim[1] = (len - t).min(len - s.trim[0] - 0.01).max(0.0); } } }
        if resp.drag_stopped() { self.drag = None; } if resp.clicked() { self.play(id); }
        resp.on_hover_text("Drag the white handles to trim; click to play");
    }
}
impl Tab for Foley {
    fn id(&self) -> &'static str { "foley" }
    fn title(&self) -> &'static str { "FOLEY" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(ps) = fd::take_many("foley_import") { for p in ps { self.add_file(&p); } }
        egui::Panel::top("foley_top").frame(theme::bar_card()).show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            if ui.button("Add sounds…").clicked() { self.todo.push("import"); }
            let recording = self.rec.is_some(); if ui.add(egui::Button::new(egui::RichText::new(if recording { "Stop recording" } else { "Record" }).color(if recording { theme::INK0 } else { theme::BONE })).fill(if recording { theme::DANGER } else { theme::INK2 })).on_hover_text("Record from the default microphone").clicked() { self.todo.push("record"); }
            if let Some(r) = &self.rec { ui.label(egui::RichText::new(format!("{:.1} s", r.take_secs())).monospace().color(theme::DANGER)); ctx.request_repaint_after(std::time::Duration::from_millis(100)); }
            ui.separator(); ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("Search names and tags").desired_width(180.0));
            egui::ComboBox::from_id_salt("foley_cat").width(110.0).selected_text(self.cat_f.map_or("Every kind", |c| CATEGORIES[c as usize])).show_ui(ui, |ui| { ui.selectable_value(&mut self.cat_f, None, "Every kind"); for (i, c) in CATEGORIES.iter().enumerate() { ui.selectable_value(&mut self.cat_f, Some(i as u8), *c); } });
            egui::ComboBox::from_id_salt("foley_stars").width(90.0).selected_text(if self.stars_f == 0 { "Any rating".to_string() } else { format!("{}+ stars", self.stars_f) }).show_ui(ui, |ui| { for k in 0..=5u8 { ui.selectable_value(&mut self.stars_f, k, if k == 0 { "Any rating".to_string() } else { format!("{k}+ stars") }); } });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let n = self.chosen().len(); ui.add_enabled_ui(n > 0, |ui| {
                    if ui.button("Send to sound bank").on_hover_text("The project's sound bank: Rig, Animate and Story can use these sounds").clicked() { self.todo.push("bank"); }
                    if ui.button("Export WAV…").clicked() { self.todo.push("export"); } });
                ui.label(egui::RichText::new(if self.picked.len() > 1 { format!("{} chosen", self.picked.len()) } else { format!("{} sounds", self.doc.sounds.len()) }).color(theme::BONE3));
            });
        }); });
        egui::Panel::left("foley_list").default_size(330.0).size_range(240.0..=520.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let shown = self.shown(); if shown.is_empty() { ui.label(egui::RichText::new(if self.doc.sounds.is_empty() { "No sounds yet. Add files, drop them on the window, or record." } else { "Nothing matches." }).color(theme::BONE3)); }
                for k in shown { let s = &self.doc.sounds[k]; let (on, picked) = (self.sel == Some(s.id), self.picked.contains(&s.id));
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), egui::Sense::click()); let p = ui.painter();
                    p.rect_filled(r, 6.0, if on || picked { theme::CARD_SEL } else if resp.hovered() { theme::INK2 } else { theme::INK1 });
                    let clip = p.with_clip_rect(r.shrink(4.0)); clip.text(r.min + vec2(12.0, 13.0), egui::Align2::LEFT_CENTER, &s.name, egui::FontId::new(13.5, theme::semibold()), theme::BONE);
                    clip.text(r.min + vec2(12.0, 30.0), egui::Align2::LEFT_CENTER, format!("{} · {:.2} s{}{}", CATEGORIES[s.cat as usize % 9], s.len - s.trim[0] - s.trim[1], if s.tags.is_empty() { String::new() } else { format!(" · {}", s.tags.join(", ")) }, if s.rating > 0 { format!(" · {}", "★".repeat(s.rating as usize)) } else { String::new() }), egui::FontId::proportional(11.5), theme::BONE3);
                    if resp.clicked() { let add = ui.input(|i| i.modifiers.command || i.modifiers.shift); if add { if picked { self.picked.retain(|x| *x != s.id); } else { if self.picked.is_empty() { if let Some(c) = self.sel { self.picked.push(c); } } self.picked.push(s.id); } } else { self.picked.clear(); self.sel = Some(s.id); self.play(s.id); } }
                    ui.add_space(3.0); }
            });
        }));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0).inner_margin(egui::Margin::same(16))).show(ui, |ui| {
            let Some(id) = self.sel.filter(|id| self.doc.sounds.iter().any(|s| s.id == *id)) else { ui.centered_and_justified(|ui| { ui.label(egui::RichText::new("Pick a sound on the left. Space plays it.").color(theme::BONE3)); }); return };
            let k = self.doc.sounds.iter().position(|s| s.id == id).unwrap_or(0);
            ui.add(egui::TextEdit::singleline(&mut self.doc.sounds[k].name).desired_width(f32::INFINITY).font(egui::FontId::new(18.0, theme::semibold())));
            ui.add_space(8.0); self.waveform(ui, id); ui.add_space(8.0);
            let s = &mut self.doc.sounds[k]; let lab = |ui: &mut egui::Ui, t: &str| { ui.label(egui::RichText::new(t).color(theme::BONE2)); };
            ui.horizontal(|ui| { if ui.button("Play").on_hover_text("Space").clicked() { self.todo.push("play"); } if ui.button("Stop").clicked() { self.todo.push("stop"); }
                ui.add_space(12.0); lab(ui, "Gain"); ui.add_enabled(!s.normalise, theme::drag_value(&mut s.gain_db).range(-30.0..=24.0).speed(0.1).suffix(" dB")); ui.checkbox(&mut s.normalise, "Normalise");
                lab(ui, "Fade in"); ui.add(theme::drag_value(&mut s.fade[0]).range(0.0..=5.0).speed(0.005).suffix(" s")); lab(ui, "out"); ui.add(theme::drag_value(&mut s.fade[1]).range(0.0..=5.0).speed(0.005).suffix(" s")); });
            ui.add_space(10.0);
            ui.horizontal(|ui| { lab(ui, "Kind"); egui::ComboBox::from_id_salt("foley_kind").width(110.0).selected_text(CATEGORIES[s.cat as usize % 9]).show_ui(ui, |ui| { for (i, c) in CATEGORIES.iter().enumerate() { ui.selectable_value(&mut s.cat, i as u8, *c); } });
                ui.add_space(12.0); lab(ui, "Rating"); for i in 1..=5u8 { if ui.add(egui::Button::new(egui::RichText::new(if s.rating >= i { "★" } else { "☆" }).size(16.0).color(if s.rating >= i { theme::GOLD } else { theme::BONE3 })).frame(false)).clicked() { s.rating = if s.rating == i { 0 } else { i }; } } });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| { lab(ui, "Tags"); let mut drop = None; for (i, t) in s.tags.iter().enumerate() { if ui.add(egui::Button::new(format!("{t}  ×")).small()).on_hover_text("Remove").clicked() { drop = Some(i); } } if let Some(i) = drop { s.tags.remove(i); }
                let e = ui.add(egui::TextEdit::singleline(&mut self.new_tag).hint_text("add a tag").desired_width(110.0)); if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { let t = self.new_tag.trim().to_lowercase(); if !t.is_empty() && !s.tags.contains(&t) { s.tags.push(t); } self.new_tag.clear(); e.request_focus(); } });
            ui.add_space(6.0); lab(ui, "Notes"); ui.add(egui::TextEdit::multiline(&mut s.notes).desired_rows(3).desired_width(f32::INFINITY));
            ui.add_space(12.0); if ui.button(egui::RichText::new("Delete").color(theme::DANGER)).clicked() { self.todo.push("delete"); }
        });
        if ctx.memory(|m| m.focused().is_none()) { let (sp, del) = ctx.input(|i| (i.key_pressed(egui::Key::Space), i.key_pressed(egui::Key::Delete))); if sp { self.todo.push("play"); } if del { self.todo.push("delete"); } }
        for t in std::mem::take(&mut self.todo) { self.run(t); }
        if self.doc != self.seen { self.rev += 1; self.seen = self.doc.clone(); }
    }
    fn help(&self) -> &'static str { "Add sounds (or drop WAV, OGG, MP3, FLAC on the window), or Record from the microphone\nClick a sound to hear it; Ctrl or Shift click picks several; Space plays, Del removes\nDrag the white handles on the waveform to trim; set gain or normalise, fades, kind, rating, tags\nSearch finds names, tags and notes\nExport WAV writes the chosen sounds as they sound here; Send to sound bank shares them with the other modules" }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool { if p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "wav" | "ogg" | "mp3" | "flac")) { let ok = self.add_file(p); if ok { self.rev += 1; } ok } else { false } }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.doc == Doc::default() { return vec![]; } let mut out = vec![("sounds.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())]; for s in &self.doc.sounds { if let Some(c) = self.clips.get(&s.id) { out.push((format!("s/{}.{}", s.id, s.ext), c.bytes.to_vec())); } } out }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1; *self = Foley { rev, ..Foley::fresh() }; self.doc = e.get("sounds.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        for s in &self.doc.sounds { if let Some(b) = e.get(&format!("s/{}.{}", s.id, s.ext)) { if let Ok(p) = sfx::bank::decode(b) { self.clips.insert(s.id, Clip { bytes: Arc::new(b.clone()), pcm: Arc::new(p) }); } } }
        self.seen = self.doc.clone();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = Foley { rev, ..Foley::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("Add sounds", "import"), ("Record from the microphone", "record"), ("Export chosen sounds as WAV", "export"), ("Send chosen sounds to the sound bank", "bank")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["import", "record", "export", "bank"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn trimming_fades_and_search() {
        let pcm = Pcm { data: vec![0.5; 1000], rate: 1000.0 }; let mut f = Foley::fresh(); f.add("Footstep gravel 01", "wav", sfx::bank::wav(&pcm)).unwrap(); assert_eq!(f.doc.sounds[0].cat, 0);
        let mut s = f.doc.sounds[0].clone(); s.trim = [0.1, 0.2]; s.fade = [0.1, 0.0]; let p = processed(&s, &f.clips[&s.id].pcm); assert_eq!(p.data.len(), 700); assert!(p.data[0].abs() < 0.01 && (p.data[600] - 0.5).abs() < 0.02);
        s.normalise = true; let n = processed(&s, &f.clips[&s.id].pcm); assert!((n.data[600] - 0.98).abs() < 0.02);
        f.doc.sounds[0].tags = vec!["gravel".into()]; f.find = "grav".into(); assert_eq!(f.shown().len(), 1); f.find = "door".into(); assert!(f.shown().is_empty());
    }
}
