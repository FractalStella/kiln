use crate::ui::window;
use crate::{
    modules::{
        Level, Tab, TabCtx,
        audio::tabs::studio::{kit, rec::Recorder},
        notify,
    },
    sfx::{self, Pcm},
    theme,
};
use eframe::egui::{self, Rect, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

const CATEGORIES: [&str; 9] = ["Footsteps", "Impacts", "Cloth", "UI", "Voice", "Ambience", "Magic", "Creature", "Other"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
struct Sound {
    id: u32,
    name: String,
    ext: String,
    tags: Vec<String>,
    cat: u8,
    rating: u8,
    notes: String,
    trim: [f32; 2],
    gain_db: f32,
    fade: [f32; 2],
    normalise: bool,
    len: f32,
}
impl Default for Sound {
    fn default() -> Self {
        Sound {
            id: 0,
            name: String::new(),
            ext: "wav".into(),
            tags: vec![],
            cat: 8,
            rating: 0,
            notes: String::new(),
            trim: [0.0, 0.0],
            gain_db: 0.0,
            fade: [0.0, 0.0],
            normalise: false,
            len: 0.0,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)]
#[serde(default)]
struct Doc {
    sounds: Vec<Sound>,
    next: u32,
}
struct Clip {
    bytes: Arc<Vec<u8>>,
    pcm: Arc<Pcm>,
}

pub struct Foley {
    doc: Doc,
    seen: Doc,
    rev: u64,
    clips: HashMap<u32, Clip>,
    sel: Option<u32>,
    picked: Vec<u32>,
    find: String,
    cat_f: Option<u8>,
    stars_f: u8,
    rec: Option<Recorder>,
    new_tag: String,
    drag: Option<u8>,
    todo: Vec<&'static str>,
    peaks: HashMap<u32, Vec<(f32, f32)>>,
    play_id: Option<u32>,
    play_tag: u64,
    export_open: bool,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Foley::fresh())
}

fn processed(s: &Sound, p: &Pcm) -> Pcm {
    let n = p.data.len();
    let r = p.rate.max(1.0);
    let a = ((s.trim[0] * r) as usize).min(n);
    let b = n.saturating_sub((s.trim[1] * r) as usize).max(a);
    let mut d: Vec<f32> = p.data[a..b].to_vec();
    let len = d.len();
    let gain = if s.normalise { 0.98 / d.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6) } else { 10f32.powf(s.gain_db / 20.0) };
    let (fi, fo) = ((s.fade[0] * r) as usize, (s.fade[1] * r) as usize);
    for (i, v) in d.iter_mut().enumerate() {
        let mut g = gain;
        if fi > 0 && i < fi {
            g *= i as f32 / fi as f32;
        }
        if fo > 0 && i + fo > len {
            g *= (len - i) as f32 / fo as f32;
        }
        *v = (*v * g).clamp(-1.0, 1.0);
    }
    Pcm { data: d, rate: p.rate }
}
impl Foley {
    fn fresh() -> Foley {
        Foley {
            doc: Doc::default(),
            seen: Doc::default(),
            rev: 0,
            clips: HashMap::new(),
            sel: None,
            picked: vec![],
            find: String::new(),
            cat_f: None,
            stars_f: 0,
            rec: None,
            new_tag: String::new(),
            drag: None,
            todo: vec![],
            peaks: HashMap::new(),
            play_id: None,
            play_tag: 91_000,
            export_open: false,
        }
    }
    fn add(&mut self, name: &str, ext: &str, bytes: Vec<u8>) -> anyhow::Result<()> {
        let pcm = sfx::bank::decode(&bytes)?;
        self.doc.next += 1;
        let id = self.doc.next;
        let len = pcm.data.len() as f32 / pcm.rate.max(1.0);
        let lower = name.to_lowercase();
        let cat = [
            ("step", 0u8),
            ("foot", 0),
            ("hit", 1),
            ("punch", 1),
            ("impact", 1),
            ("cloth", 2),
            ("click", 3),
            ("ui", 3),
            ("button", 3),
            ("voice", 4),
            ("moan", 4),
            ("breath", 4),
            ("amb", 5),
            ("rain", 5),
            ("magic", 6),
            ("spell", 6),
            ("growl", 7),
            ("roar", 7),
        ]
        .iter()
        .find(|(k, _)| lower.contains(k))
        .map_or(8, |x| x.1);
        self.doc.sounds.push(Sound { id, name: name.to_string(), ext: ext.to_string(), cat, len, ..Sound::default() });
        self.clips.insert(id, Clip { bytes: Arc::new(bytes), pcm: Arc::new(pcm) });
        self.sel = Some(id);
        Ok(())
    }
    fn add_file(&mut self, p: &std::path::Path) -> bool {
        let name = p.file_stem().map_or_else(|| "sound".into(), |s| s.to_string_lossy().to_string());
        let ext = p.extension().map_or_else(|| "wav".into(), |e| e.to_string_lossy().to_lowercase());
        match std::fs::read(p).map_err(anyhow::Error::from).and_then(|b| self.add(&name, &ext, b)) {
            Ok(()) => true,
            Err(e) => {
                notify(Level::Warn, format!("{}: {e}", p.display()));
                false
            }
        }
    }
    fn shown(&self) -> Vec<usize> {
        let f = self.find.trim().to_lowercase();
        (0..self.doc.sounds.len())
            .filter(|k| {
                let s = &self.doc.sounds[*k];
                self.cat_f.is_none_or(|c| s.cat == c)
                    && s.rating >= self.stars_f
                    && (f.is_empty()
                        || s.name.to_lowercase().contains(&f)
                        || s.tags.iter().any(|t| t.contains(&f))
                        || s.notes.to_lowercase().contains(&f))
            })
            .collect()
    }
    fn chosen(&self) -> Vec<u32> {
        if self.picked.is_empty() { self.sel.into_iter().collect() } else { self.picked.clone() }
    }
    fn play(&mut self, id: u32) {
        let (Some(s), Some(c)) = (self.doc.sounds.iter().find(|s| s.id == id), self.clips.get(&id)) else { return };
        sfx::play::stop();
        self.play_tag += 1;
        self.play_id = Some(id);
        sfx::play::pcm(Arc::new(processed(s, &c.pcm)), 1.0, 1.0, self.play_tag);
    }
    fn run(&mut self, what: &str) {
        match what {
            "import" => crate::ui::files::pick_many("foley_import", || {
                crate::ui::files::Dialog::new().set_title("Add sounds").add_filter("Sound", &["wav", "ogg", "mp3", "flac"])
            }),
            "record" => match self.rec.take() {
                Some(r) => {
                    let data = r.stop();
                    if data.len() < 400 {
                        notify(Level::Warn, "Nothing was recorded. Check that your microphone is plugged in, picked and not muted");
                        return;
                    }
                    let pcm = Pcm { data, rate: r.rate as f32 };
                    let n = self.doc.sounds.len() + 1;
                    let _ = self.add(&format!("Recording {n}"), "wav", sfx::bank::wav(&pcm));
                }
                None => match Recorder::open(None, 0, 0.0, 0.0) {
                    Ok(r) => {
                        r.start();
                        self.rec = Some(r);
                    }
                    Err(e) => notify(Level::Warn, format!("Could not open the microphone: {e}")),
                },
            },
            "play" => {
                if let Some(id) = self.sel {
                    self.play(id);
                }
            }
            "stop" => {
                sfx::play::stop();
                self.play_id = None;
            }
            "delete" => {
                for id in self.chosen() {
                    self.doc.sounds.retain(|s| s.id != id);
                    self.clips.remove(&id);
                }
                self.sel = None;
                self.picked.clear();
            }
            "bank" => {
                let ids = self.chosen();
                let mut n = 0;
                for id in &ids {
                    if let (Some(s), Some(c)) = (self.doc.sounds.iter().find(|s| s.id == *id), self.clips.get(id)) {
                        sfx::bank().add_pcm(&s.name, &processed(s, &c.pcm));
                        n += 1;
                    }
                }
                if n > 0 {
                    notify(Level::Success, format!("Added {n} {} to the project's sound bank", if n == 1 { "sound" } else { "sounds" }));
                }
            }
            "export" => {
                let list: Vec<(String, Vec<u8>)> = self
                    .chosen()
                    .iter()
                    .filter_map(|id| {
                        let s = self.doc.sounds.iter().find(|s| s.id == *id)?;
                        let c = self.clips.get(id)?;
                        Some((s.name.clone(), sfx::bank::wav(&processed(s, &c.pcm))))
                    })
                    .collect();
                if list.is_empty() {
                    return;
                }
                crate::ui::files::save_into(
                    || crate::ui::files::Dialog::new().set_title("Folder for the WAV files"),
                    move |dir| {
                        for (n, b) in &list {
                            let safe: String =
                                n.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect();
                            std::fs::write(dir.join(format!("{}.wav", safe.trim())), b)?;
                        }
                        Ok(format!("Exported {} sounds to {}", list.len(), dir.display()))
                    },
                );
            }
            _ => {}
        }
    }
    fn waveform(&mut self, ui: &mut egui::Ui, id: u32) {
        let Some(clip) = self.clips.get(&id) else { return };
        let Some(k) = self.doc.sounds.iter().position(|s| s.id == id) else { return };
        let pcm = clip.pcm.clone();
        let ph = self.playhead(id);
        let (rect, resp) = ui.allocate_exact_size(
            vec2(ui.available_width(), (ui.available_height() * 0.38).clamp(140.0, 260.0)),
            egui::Sense::click_and_drag(),
        );
        let p = ui.painter();
        p.rect_filled(rect, 6.0, theme::FIELD);
        let n = pcm.data.len().max(1);
        let len = n as f32 / pcm.rate.max(1.0);
        let cols = rect.width() as usize;
        let mid = rect.center().y;
        let s = &self.doc.sounds[k];
        let x_of = |t: f32| rect.left() + t / len.max(1e-6) * rect.width();
        let (a, b) = (x_of(s.trim[0]), x_of(len - s.trim[1]));
        for c in 0..cols {
            let (i0, i1) = (c * n / cols, ((c + 1) * n / cols).max(c * n / cols + 1).min(n));
            let (lo, hi) = pcm.data[i0..i1].iter().fold((0.0f32, 0.0f32), |m, v| (m.0.min(*v), m.1.max(*v)));
            let x = rect.left() + c as f32 + 0.5;
            let inside = x >= a && x <= b;
            p.line_segment(
                [pos2(x, mid - hi * rect.height() * 0.46), pos2(x, mid - lo * rect.height() * 0.46)],
                Stroke::new(1.0, if inside { theme::ACCENT } else { theme::CONTROL }),
            );
        }
        for (x, i) in [(a, 0u8), (b, 1u8)] {
            p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(2.0, theme::TEXT));
            p.rect_filled(
                Rect::from_center_size(pos2(x, rect.top() + 8.0), vec2(10.0, 14.0)),
                2.0,
                if self.drag == Some(i) { theme::ACCENT } else { theme::TEXT },
            );
        }
        if resp.drag_started() {
            if let Some(q) = resp.interact_pointer_pos() {
                self.drag = Some(if (q.x - a).abs() < (q.x - b).abs() { 0 } else { 1 });
            }
        }
        if let (Some(i), Some(q)) = (self.drag, resp.interact_pointer_pos()) {
            if resp.dragged() {
                let t = ((q.x - rect.left()) / rect.width() * len).clamp(0.0, len);
                let s = &mut self.doc.sounds[k];
                if i == 0 {
                    s.trim[0] = t.min(len - s.trim[1] - 0.01).max(0.0);
                } else {
                    s.trim[1] = (len - t).min(len - s.trim[0] - 0.01).max(0.0);
                }
            }
        }
        if let Some(t) = ph {
            let x = x_of(self.doc.sounds[k].trim[0] + t);
            p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.5, theme::TEXT));
            ui.ctx().request_repaint();
        }
        if resp.drag_stopped() {
            self.drag = None;
        }
        if resp.clicked() {
            self.play(id);
        }
        resp.on_hover_text("Drag the white handles to trim; click to play");
    }
}
impl Foley {
    fn peaks(&mut self, id: u32, n: usize) -> Vec<(f32, f32)> {
        if let Some(p) = self.peaks.get(&id) {
            return p.clone();
        }
        let Some(c) = self.clips.get(&id) else { return vec![] };
        let d = &c.pcm.data;
        let len = d.len().max(1);
        let p: Vec<(f32, f32)> = (0..n)
            .map(|k| {
                let (a, b) = (k * len / n, ((k + 1) * len / n).max(k * len / n + 1).min(len));
                d.get(a..b).unwrap_or(&[]).iter().fold((0.0f32, 0.0f32), |m, v| (m.0.min(*v), m.1.max(*v)))
            })
            .collect();
        self.peaks.insert(id, p.clone());
        p
    }
    fn playhead(&self, id: u32) -> Option<f32> {
        if self.play_id != Some(id) {
            return None;
        }
        let c = self.clips.get(&id)?;
        sfx::play::position(self.play_tag, c.pcm.rate)
    }
    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let recording = self.rec.is_some();
        let secs = self.rec.as_ref().map(|r| r.take_secs());
        let mut act: Option<&'static str> = None;
        let mut act_r: Option<&'static str> = None;
        let n = self.chosen().len();
        theme::top_bar(
            ui,
            "foley_top",
            |ui| {
                ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut self.find)
                        .hint_text("Search names, tags and notes")
                        .desired_width((ui.available_width() * 0.32).clamp(200.0, 380.0))
                        .min_size(vec2(0.0, crate::theme::size::CONTROL)),
                );
                if !self.find.is_empty() && theme::quiet_button(ui, "Clear", "").clicked() {
                    self.find.clear();
                }
                ui.add_space(8.0);
                if ui
                    .add(crate::theme::kit::Button::new("Add sounds…").min_size(vec2(0.0, 28.0)))
                    .on_hover_text("WAV, OGG, MP3 or FLAC files (or drop them on the window)")
                    .clicked()
                {
                    act = Some("import");
                }
                if kit::record_button(
                    ui,
                    recording,
                    28.0,
                    if recording {
                        "Stop recording (keeps the take as a new sound)"
                    } else {
                        "Record a new sound from the default microphone"
                    },
                )
                .clicked()
                {
                    act = Some("record");
                }
                if let Some(s) = secs {
                    ui.label(egui::RichText::new(format!("● {s:.1} s")).monospace().color(theme::DANGER));
                }
            },
            |ui| {
                if theme::primary_button(
                    ui,
                    "export",
                    "Export",
                    "Save the chosen sounds as WAV files, or send them to the project's sound bank",
                )
                .clicked()
                {
                    act_r = Some("export_sheet");
                }
                crate::theme::enabled_group(ui, n > 0, "There are no sounds yet", |ui| {
                    theme::more_menu(ui, "More", |ui| {
                        if crate::theme::btn_any(ui, "Send to the sound bank")
                            .on_hover_text("The project's sound bank: Rig, Model, Story and Audio can use these sounds")
                            .clicked()
                        {
                            act_r = Some("bank");
                            ui.close();
                        }
                        if theme::btn(ui, &format!("Delete {n} sound{}", if n == 1 { "" } else { "s" })).clicked() {
                            act_r = Some("delete");
                            ui.close();
                        }
                    })
                });
                ui.label(
                    egui::RichText::new(if self.picked.len() > 1 {
                        format!("{} chosen", self.picked.len())
                    } else {
                        format!("{} sounds", self.doc.sounds.len())
                    })
                    .color(theme::TEXT_MUTED),
                );
            },
        );
        if let Some(r) = &self.rec {
            let _ = r;
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        match act.or(act_r) {
            Some("export_sheet") => self.export_open = true,
            Some(t) => self.todo.push(t),
            None => {}
        }
    }
    fn filter_row(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("foley_filters")
            .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::symmetric(10, 6)))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let count = |c: Option<u8>| self.doc.sounds.iter().filter(|s| c.is_none_or(|c| s.cat == c)).count();
                    if ui
                        .add(
                            crate::theme::kit::Button::selectable(self.cat_f.is_none(), format!("All  {}", count(None)))
                                .min_size(vec2(0.0, 24.0)),
                        )
                        .clicked()
                    {
                        self.cat_f = None;
                    }
                    for (i, c) in CATEGORIES.iter().enumerate() {
                        let k = count(Some(i as u8));
                        if k == 0 && self.cat_f != Some(i as u8) {
                            continue;
                        }
                        if ui
                            .add(
                                crate::theme::kit::Button::selectable(self.cat_f == Some(i as u8), format!("{c}  {k}"))
                                    .min_size(vec2(0.0, 24.0)),
                            )
                            .clicked()
                        {
                            self.cat_f = if self.cat_f == Some(i as u8) { None } else { Some(i as u8) };
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        crate::theme::kit::ComboBox::from_id_salt("foley_stars")
                            .width(104.0)
                            .selected_text(if self.stars_f == 0 {
                                "Any rating".to_string()
                            } else {
                                format!("{} stars or more", self.stars_f)
                            })
                            .show_ui(ui, |ui| {
                                for k in 0..=5u8 {
                                    crate::theme::kit::selectable_value(
                                        ui,
                                        &mut self.stars_f,
                                        k,
                                        if k == 0 { "Any rating".to_string() } else { format!("{k}+ stars") },
                                    );
                                }
                            });
                    });
                });
            });
    }
    fn list(&mut self, ui: &mut egui::Ui) {
        let shown = self.shown();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if shown.is_empty() && !self.doc.sounds.is_empty() {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| ui.label(egui::RichText::new("Nothing matches the search.").color(theme::TEXT_MUTED)));
            }
            for k in shown {
                let (id, on, picked) = {
                    let s = &self.doc.sounds[k];
                    (s.id, self.sel == Some(s.id), self.picked.contains(&s.id))
                };
                let pk = self.peaks(id, 48);
                let ph = self.playhead(id);
                let s = &self.doc.sounds[k];
                let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 46.0), egui::Sense::click(), "Sound");
                let p = ui.painter();
                p.rect_filled(
                    r,
                    6.0,
                    if on || picked {
                        theme::SELECTED
                    } else if resp.hovered() {
                        theme::DOCK
                    } else {
                        theme::FIELD
                    },
                );
                let wr = Rect::from_min_size(r.min + vec2(8.0, 7.0), vec2(72.0, 32.0));
                p.rect_filled(wr, 4.0, theme::BACKGROUND);
                for (c, (lo, hi)) in pk.iter().enumerate() {
                    let x = wr.left() + 1.0 + c as f32 * 70.0 / pk.len().max(1) as f32;
                    p.line_segment(
                        [pos2(x, wr.center().y - hi * 14.0), pos2(x, wr.center().y - lo * 14.0 + 0.5)],
                        Stroke::new(1.0, if on { theme::ACCENT } else { theme::TEXT_MUTED }),
                    );
                }
                if let Some(t) = ph {
                    let x = wr.left() + ((s.trim[0] + t) / s.len.max(1e-3)).clamp(0.0, 1.0) * wr.width();
                    p.line_segment([pos2(x, wr.top()), pos2(x, wr.bottom())], Stroke::new(1.0, theme::TEXT));
                    ui.ctx().request_repaint();
                }
                let tx = wr.right() + 10.0;
                let clip = p.with_clip_rect(Rect::from_min_max(pos2(tx, r.top()), r.max - vec2(8.0, 0.0)));
                clip.text(
                    pos2(tx, r.top() + 15.0),
                    egui::Align2::LEFT_CENTER,
                    &s.name,
                    egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                    theme::TEXT,
                );
                clip.text(
                    pos2(tx, r.top() + 32.0),
                    egui::Align2::LEFT_CENTER,
                    format!(
                        "{} · {:.2} s{}",
                        CATEGORIES[s.cat as usize % 9],
                        s.len - s.trim[0] - s.trim[1],
                        if s.tags.is_empty() { String::new() } else { format!(" · {}", s.tags.join(", ")) }
                    ),
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT_MUTED,
                );
                if s.rating > 0 {
                    p.text(
                        pos2(r.right() - 10.0, r.top() + 15.0),
                        egui::Align2::RIGHT_CENTER,
                        "★".repeat(s.rating as usize),
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        theme::DECORATION,
                    );
                }
                if resp.clicked() {
                    let add = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                    if add {
                        if picked {
                            self.picked.retain(|x| *x != id);
                        } else {
                            if self.picked.is_empty() {
                                if let Some(c) = self.sel {
                                    self.picked.push(c);
                                }
                            }
                            self.picked.push(id);
                        }
                    } else {
                        self.picked.clear();
                        self.sel = Some(id);
                        self.play(id);
                    }
                }
                ui.add_space(3.0);
            }
        });
    }
    fn editor(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.sel.filter(|id| self.doc.sounds.iter().any(|s| s.id == *id)) else {
            ui.centered_and_justified(|ui| {
                crate::forge_ui::empty(ui, "select", "Pick a sound on the left", "Space plays it.");
            });
            return;
        };
        let k = self.doc.sounds.iter().position(|s| s.id == id).unwrap_or(0);
        ui.horizontal(|ui| {
            let playing = self.playhead(id).is_some();
            if kit::play_button(ui, playing, 34.0, "Space - play / stop").clicked() {
                self.todo.push(if playing { "stop" } else { "play" });
            }
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut self.doc.sounds[k].name)
                    .id(egui::Id::unique("foley_name"))
                    .desired_width(f32::INFINITY)
                    .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold())),
            );
        });
        ui.add_space(8.0);
        self.waveform(ui, id);
        ui.add_space(4.0);
        let s = &mut self.doc.sounds[k];
        let lab = |ui: &mut egui::Ui, t: &str| {
            kit::label_w(ui, 70.0, egui::RichText::new(t).color(theme::TEXT_SECONDARY));
        };
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("Kept {:.2} s of {:.2} s", (s.len - s.trim[0] - s.trim[1]).max(0.0), s.len))
                    .small()
                    .color(theme::TEXT_MUTED),
            );
            if (s.trim[0] > 0.0 || s.trim[1] > 0.0) && theme::quiet_button(ui, "Reset trim", "Keep the whole sound").clicked() {
                s.trim = [0.0, 0.0];
            }
        });
        theme::section(ui, "Sound");
        ui.horizontal(|ui| {
            lab(ui, "Gain");
            ui.add_enabled(!s.normalise, theme::drag_value(&mut s.gain_db).range(-30.0..=24.0).speed(0.1).suffix(" dB"))
                .on_disabled_hover_text("Turn Normalise off to set the gain yourself");
            crate::forge_ui::toggle(ui, &mut s.normalise, "Normalise", "Make the loudest peak just below full scale");
        });
        ui.horizontal(|ui| {
            lab(ui, "Fade in");
            ui.add(theme::drag_value(&mut s.fade[0]).range(0.0..=5.0).speed(0.005).suffix(" s"));
            ui.add_space(12.0);
            ui.label(egui::RichText::new("Fade out").color(theme::TEXT_SECONDARY));
            ui.add(theme::drag_value(&mut s.fade[1]).range(0.0..=5.0).speed(0.005).suffix(" s"));
        });
        theme::section(ui, "Organise");
        ui.horizontal(|ui| {
            lab(ui, "Kind");
            crate::theme::kit::ComboBox::from_id_salt("foley_kind").width(120.0).selected_text(CATEGORIES[s.cat as usize % 9]).show_ui(
                ui,
                |ui| {
                    for (i, c) in CATEGORIES.iter().enumerate() {
                        crate::theme::kit::selectable_value(ui, &mut s.cat, i as u8, *c);
                    }
                },
            );
        });
        ui.horizontal(|ui| {
            lab(ui, "Rating");
            for i in 1..=5u8 {
                if ui
                    .add_sized(
                        [22.0, 22.0],
                        crate::theme::kit::Button::new(
                            egui::RichText::new(if s.rating >= i { "★" } else { "☆" })
                                .size(crate::theme::text::ICON)
                                .color(if s.rating >= i { theme::DECORATION } else { theme::TEXT_MUTED }),
                        )
                        .wrap_mode(egui::TextWrapMode::Extend)
                        .frame(false)
                        .min_size(egui::vec2(22.0, 22.0)),
                    )
                    .clicked()
                {
                    s.rating = if s.rating == i { 0 } else { i };
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            lab(ui, "Tags");
            let mut drop = None;
            for (i, t) in s.tags.iter().enumerate() {
                if crate::theme::small(ui, format!("{t}  ×")).on_hover_text("Remove").clicked() {
                    drop = Some(i);
                }
            }
            if let Some(i) = drop {
                s.tags.remove(i);
            }
            let e = ui.add(crate::theme::kit::TextEdit::singleline(&mut self.new_tag).hint_text("add a tag, Enter").desired_width(120.0));
            if e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                let t = self.new_tag.trim().to_lowercase();
                if !t.is_empty() && !s.tags.contains(&t) {
                    s.tags.push(t);
                }
                self.new_tag.clear();
                e.request_focus();
            }
        });
        ui.horizontal(|ui| {
            lab(ui, "Notes");
            ui.add(crate::theme::kit::TextEdit::multiline(&mut s.notes).desired_rows(2).desired_width(f32::INFINITY));
        });
    }
    fn export_sheet(&mut self, ctx: &egui::Context) {
        if !self.export_open {
            return;
        }
        let n = self.chosen().len();
        let shown = self.shown().len();
        let mut close = false;
        let mut act = None;
        let m = window::Modal::new(egui::Id::unique("foley_export")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(egui::RichText::new("Export sounds").size(crate::theme::text::HEADING).strong());
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(if n > 0 {
                    format!("{n} chosen sound{} - trimmed, faded and with their gain, as they sound here.", if n == 1 { "" } else { "s" })
                } else {
                    "No sound is chosen. Click one in the list (Ctrl or Shift click for several).".into()
                })
                .color(theme::TEXT_SECONDARY),
            );
            if n == 0 && shown > 0 && crate::theme::btn_any(ui, format!("Choose all {shown} shown")).clicked() {
                act = Some("all");
            }
            ui.add_space(10.0);
            crate::theme::enabled_group(ui, n > 0, "There are no sounds yet", |ui| {
                if theme::primary_button(ui, "export", "Save as WAV files…", "Pick a folder; one WAV per sound").clicked() {
                    act = Some("export");
                }
                ui.add_space(4.0);
                if ui
                    .add(crate::theme::kit::Button::new("Send to the project's sound bank").min_size(vec2(0.0, 28.0)))
                    .on_hover_text("Rig, Model, Story and Audio can then use them")
                    .clicked()
                {
                    act = Some("bank");
                }
            });
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::quiet_button(ui, "Close", "").clicked() {
                    close = true;
                }
            });
        });
        if m.should_close() || close {
            self.export_open = false;
        }
        match act {
            Some("all") => {
                self.picked = self.shown().iter().map(|k| self.doc.sounds[*k].id).collect();
            }
            Some(t) => {
                self.todo.push(t);
                self.export_open = false;
            }
            None => {}
        }
    }
}
impl Tab for Foley {
    fn forge_files(&mut self, _stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        let mut used = std::collections::HashSet::new();
        self.doc
            .sounds
            .iter()
            .filter_map(|s| {
                let clip = self.clips.get(&s.id)?;
                let name: String =
                    s.name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect();
                let base = if name.trim().is_empty() { format!("sound {}", s.id) } else { name.trim().to_string() };
                let mut file = format!("{base}.{}", s.ext);
                if !used.insert(file.to_lowercase()) {
                    file = format!("{base} {}.{}", s.id, s.ext);
                }
                Some(crate::auto_export::ForgeFile::new("sfx", file, clip.bytes.to_vec()))
            })
            .collect()
    }
    fn shell_undo(&self) -> bool {
        true
    }
    fn undo_restore(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let (sel, find, cat, stars) = (self.sel, self.find.clone(), self.cat_f, self.stars_f);
        self.load_entries(e, cx);
        self.sel = sel.filter(|id| self.doc.sounds.iter().any(|s| s.id == *id));
        self.find = find;
        self.cat_f = cat;
        self.stars_f = stars;
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        self.doc
            .sounds
            .iter()
            .filter_map(|snd| {
                let clip = self.clips.get(&snd.id)?;
                let bytes = clip.bytes.clone();
                let file = format!("{}.{}", crate::gfx::scene3d::glb::slug(&snd.name), snd.ext);
                let detail = format!("{:.2} s, {}", snd.len, CATEGORIES.get(snd.cat as usize).copied().unwrap_or("Other"));
                Some(crate::project::assets::Provided {
                    source: "foley".into(),
                    kind: crate::project::assets::Kind::Audio,
                    name: snd.name.clone(),
                    detail,
                    files: std::sync::Arc::new(move || vec![(file.clone(), bytes.to_vec())]),
                })
            })
            .collect()
    }
    fn on_hide(&mut self, _ctx: &egui::Context) {
        if self.rec.is_some() {
            self.run("record");
        }
        self.run("stop");
    }
    fn id(&self) -> &'static str {
        "foley"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "foley_name");
        }
        let ctx = ui.ctx().clone();
        if let Some(ps) = crate::ui::files::take_many("foley_import") {
            for p in ps {
                self.add_file(&p);
            }
        }
        self.top_bar(ui);
        if self.doc.sounds.is_empty() {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND)).show(ui, |ui| {
                let r = ui.max_rect();
                match theme::empty_state(ui, r, "Your sound library", "Add or drop sound files, or record one.", &["Add sounds…", "Record"])
                {
                    Some(0) => self.todo.push("import"),
                    Some(_) => self.todo.push("record"),
                    None => {}
                }
            });
        } else {
            self.filter_row(ui);
            let w = kit::side_w(ui, 0.42, 300.0, 560.0);
            let max = (ui.available_width() * 0.6).max(300.0);
            egui::Panel::left("foley_list")
                .default_size(w)
                .size_range(260.0..=max)
                .frame(theme::card())
                .show(ui, |ui| theme::fixed_panel(ui, |ui| self.list(ui)));
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(16)))
                .show(ui, |ui| self.editor(ui));
        }
        self.export_sheet(&ctx);
        if !self.export_open && !ctx.text_edit_focused() {
            let (sp, del) = ctx.input(|i| (i.key_pressed(egui::Key::Space), i.key_pressed(egui::Key::Delete)));
            if sp {
                self.todo.push("play");
            }
            if del {
                self.todo.push("delete");
            }
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let rate = 44100.0f32;
        let mk = |f: f32, secs: f32, noise: f32| {
            let n = (rate * secs) as usize;
            let data: Vec<f32> = (0..n)
                .map(|i| {
                    let t = i as f32 / rate;
                    let env = (1.0 - t / secs).max(0.0).powf(2.0);
                    ((t * f * std::f32::consts::TAU).sin() * (1.0 - noise) + (((i * 2654435761usize) >> 7) % 2000) as f32 / 1000.0 * noise
                        - noise)
                        * env
                        * 0.8
                })
                .collect();
            sfx::bank::wav(&Pcm { data, rate })
        };
        for (name, f, secs, noise, tags, stars) in [
            ("Footstep gravel 01", 90.0, 0.4, 0.8, "gravel,outdoor", 4u8),
            ("Footstep gravel 02", 95.0, 0.45, 0.8, "gravel,outdoor", 3),
            ("Door slam heavy", 60.0, 1.2, 0.5, "wood,interior", 5),
            ("UI click soft", 1200.0, 0.08, 0.1, "menu", 2),
            ("Magic sparkle", 1800.0, 1.6, 0.2, "spell,shimmer", 4),
            ("Rain on roof", 300.0, 3.0, 0.95, "loop,weather", 0),
            ("Sword impact", 420.0, 0.7, 0.6, "metal,combat", 3),
        ] {
            let _ = self.add(name, "wav", mk(f, secs, noise));
            if let Some(s) = self.doc.sounds.last_mut() {
                s.tags = tags.split(',').map(String::from).collect();
                s.rating = stars;
            }
        }
        if let Some(s) = self.doc.sounds.get_mut(2) {
            s.trim = [0.05, 0.3];
            s.fade = [0.0, 0.2];
        }
        self.sel = self.doc.sounds.get(2).map(|s| s.id);
    }
    fn help(&self) -> &'static str {
        "Add sounds (or drop WAV, OGG, MP3, FLAC on the window), or Record from the microphone\nClick a sound to hear it; Ctrl or Shift click picks several; Space plays, Del removes\nDrag the white handles on the waveform to trim; set gain or normalise, fades, kind, rating, tags\nSearch finds names, tags and notes\nExport WAV writes the chosen sounds as they sound here; Send to sound bank shares them with the other modules"
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "wav" | "ogg" | "mp3" | "flac"))
        {
            let ok = self.add_file(p);
            if ok {
                self.rev += 1;
            }
            ok
        } else {
            false
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() {
            return vec![];
        }
        let mut out = vec![("sounds.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())];
        for s in &self.doc.sounds {
            if let Some(c) = self.clips.get(&s.id) {
                out.push((format!("s/{}.{}", s.id, s.ext), c.bytes.to_vec()));
            }
        }
        out
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Foley { rev, ..Foley::fresh() };
        self.doc = e.get("sounds.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        for s in &self.doc.sounds {
            if let Some(b) = e.get(&format!("s/{}.{}", s.id, s.ext)) {
                if let Ok(p) = sfx::bank::decode(b) {
                    self.clips.insert(s.id, Clip { bytes: Arc::new(b.clone()), pcm: Arc::new(p) });
                }
            }
        }
        self.seen = self.doc.clone();
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Foley { rev, ..Foley::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Add sounds", "import"),
            ("Record from the microphone", "record"),
            ("Export chosen sounds as WAV", "export"),
            ("Send chosen sounds to the sound bank", "bank"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["import", "record", "export", "bank"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/audio/tabs/foley/tests.rs"]
mod tests;
