use super::*;
use crate::theme;
use eframe::egui::Stroke;
use std::collections::HashSet;

const RATE: u32 = 44100;
const GROUPS: [(&str, &[&str]); 5] = [
    ("Envelope", &["attack", "sustain", "punch", "decay"]),
    ("Pitch", &["base_freq", "freq_limit", "slide", "dslide", "vib_depth", "vib_speed", "arp_mod", "arp_speed"]),
    ("Tone", &["duty", "duty_ramp", "repeat", "pha_offset", "pha_ramp"]),
    ("Filters", &["lpf", "lpf_ramp", "lpf_res", "hpf", "hpf_ramp"]),
    ("Output", &["volume", "bits", "crush"]),
];

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct OldSound {
    name: String,
    params: SfxParams,
}
#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct OldDoc {
    sounds: Vec<OldSound>,
    current: usize,
}

pub(super) struct SfxUi {
    wave: Vec<f32>,
    made_from: Option<SfxParams>,
    auto: bool,
    locked: Vec<&'static str>,
    seed: i64,
    history: Vec<SfxParams>,
    history_of: String,
    play_soon: bool,
    loud: f32,
    seen: Vec<SfxEntry>,
}
impl Default for SfxUi {
    fn default() -> Self {
        SfxUi {
            wave: vec![],
            made_from: None,
            auto: false,
            locked: vec![],
            seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as i64),
            history: vec![],
            history_of: String::new(),
            play_soon: false,
            loud: 0.35,
            seen: vec![],
        }
    }
}

fn file_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect();
    format!("{}.wav", if s.trim().is_empty() { "sound" } else { s.trim() })
}
fn unique_files(list: &[SfxEntry]) -> Vec<(String, SfxParams)> {
    let mut used = HashSet::new();
    list.iter()
        .enumerate()
        .map(|(k, s)| {
            let mut file = file_name(&s.name);
            if !used.insert(file.to_lowercase()) {
                file = file.replace(".wav", &format!(" {}.wav", k + 1));
            }
            (file, s.params.clone())
        })
        .collect()
}

impl Music {
    fn sfx_current(&mut self) -> usize {
        if self.d.sfx.is_empty() {
            self.d.sfx.push(SfxEntry { id: uid("s"), name: "Sound".into(), params: SfxParams::default() });
        }
        let at = self.sfx_id.as_ref().and_then(|id| self.d.sfx.iter().position(|s| &s.id == id)).unwrap_or(0);
        self.sfx_id = Some(self.d.sfx[at].id.clone());
        if self.sx.history_of != self.d.sfx[at].id {
            self.sx.history.clear();
            self.sx.history_of = self.d.sfx[at].id.clone();
        }
        at
    }
    fn sfx_params_now(&mut self) -> SfxParams {
        let k = self.sfx_current();
        self.d.sfx[k].params.clone()
    }
    fn sfx_used(&self, id: &str) -> bool {
        self.d.instruments.iter().any(|i| i.p.sfx.as_deref() == Some(id))
    }
    fn sfx_roll_seed(&mut self) -> i64 {
        self.sx.seed = self.sx.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.sx.seed >> 17).rem_euclid(1_000_000)
    }
    fn sfx_change(&mut self, mut to: SfxParams) {
        let k = self.sfx_current();
        let from = self.d.sfx[k].params.clone();
        for key in &self.sx.locked {
            to.set(key, from.get(key));
        }
        if to != from {
            self.sx.history.push(from);
            if self.sx.history.len() > 100 {
                self.sx.history.remove(0);
            }
            self.d.sfx[k].params = to;
            self.sx.play_soon = self.sx.auto;
        }
    }
    fn sfx_roll_to(&mut self, to: SfxParams, name: Option<&str>) {
        let k = self.sfx_current();
        if self.sfx_used(&self.d.sfx[k].id) {
            let mut copy = self.d.sfx[k].clone();
            copy.id = uid("s");
            copy.name = format!("{} {}", copy.name, self.d.sfx.len() + 1);
            notify(Level::Info, format!("An instrument uses “{}”, so it is kept. This is a copy", self.d.sfx[k].name));
            self.sfx_id = Some(copy.id.clone());
            self.d.sfx.push(copy);
        }
        self.sfx_change(to);
        if let Some(name) = name {
            let k = self.sfx_current();
            self.d.sfx[k].name = name.to_string();
        }
    }
    fn sfx_remove(&mut self, k: usize) {
        if self.d.sfx.len() <= 1 || k >= self.d.sfx.len() {
            return;
        }
        if self.sfx_used(&self.d.sfx[k].id) {
            notify(Level::Warn, format!("An instrument uses “{}”. Delete the instrument first", self.d.sfx[k].name));
            return;
        }
        let gone = self.d.sfx.remove(k);
        if self.sfx_id.as_ref() == Some(&gone.id) {
            self.sfx_id = Some(self.d.sfx[k.saturating_sub(1)].id.clone());
        }
        notify(Level::Info, format!("Removed “{}”. Ctrl+Z brings it back", gone.name));
    }
    fn sfx_render(&mut self) {
        let p = self.sfx_params_now();
        if self.sx.made_from.as_ref() != Some(&p) {
            self.sx.wave = sfx::generate(&p, RATE);
            self.sx.made_from = Some(p);
        }
    }
    fn sfx_play(&mut self) {
        self.sfx_render();
        crate::sfx::play::stop();
        crate::sfx::play::pcm(Arc::new(crate::sfx::Pcm { data: self.sx.wave.clone(), rate: RATE as f32 }), self.sx.loud, 0.0, 0);
    }
    fn sfx_untouched(&self) -> HashSet<String> {
        let fresh = model::starter_sfx();
        self.d
            .sfx
            .iter()
            .filter(|x| !self.sfx_used(&x.id) && fresh.iter().any(|f| f.name == x.name && f.params == x.params))
            .map(|x| x.id.clone())
            .collect()
    }
    pub(super) fn sfx_forge_files(&mut self) -> Vec<crate::auto_export::ForgeFile> {
        let skip = self.sfx_untouched();
        let own: Vec<SfxEntry> = self.d.sfx.iter().filter(|x| !skip.contains(&x.id)).cloned().collect();
        unique_files(&own)
            .into_iter()
            .map(|(file, params)| crate::auto_export::ForgeFile::later("sfx", file, move || sfx_wav(&params)))
            .collect()
    }
    pub(super) fn load_old_sfx(&mut self, bytes: &[u8], fresh_file: bool) {
        let Some(old) = crate::project::parse::<OldDoc>(bytes) else { return };
        if old.sounds.is_empty() {
            return;
        }
        if fresh_file {
            let skip = self.sfx_untouched();
            self.d.sfx.retain(|x| !skip.contains(&x.id));
        }
        let mut picked = None;
        for (k, s) in old.sounds.into_iter().enumerate() {
            let id = match self.d.sfx.iter().find(|x| x.name == s.name && x.params == s.params) {
                Some(x) => x.id.clone(),
                None => {
                    let id = uid("s");
                    self.d.sfx.push(SfxEntry { id: id.clone(), name: s.name, params: s.params });
                    id
                }
            };
            if k == old.current || picked.is_none() {
                picked = Some(id);
            }
        }
        self.sfx_id = picked;
        self.undo.clear();
        self.redo.clear();
        self.last_snap = self.snapshot();
    }

    pub(super) fn sfx_screen(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        {
            let (delete, rename) = theme::list_keys(&ctx);
            if delete {
                let k = self.sfx_current();
                self.sfx_remove(k);
            }
            if rename {
                theme::focus_field(&ctx, "soundfx_name");
            }
        }
        self.sfx_current();
        if !ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
            self.sfx_play();
        }
        let (mut play, mut back, mut export, mut export_all, mut export_json, mut bank, mut inst) =
            (false, false, false, false, false, false, false);
        let can_back = !self.sx.history.is_empty();
        let auto = &mut self.sx.auto;
        let loud = &mut self.sx.loud;
        theme::module_bar(
            ui,
            "soundfx",
            |ui| {
                if theme::primary_button(ui, "play", "Play", "Space").clicked() {
                    play = true;
                }
                crate::theme::kit::checkbox(ui, auto, "Play after every change");
                ui.label(egui::RichText::new("Volume").color(theme::TEXT_SECONDARY));
                ui.spacing_mut().slider_width = 90.0;
                ui.add(crate::theme::kit::Slider::new(loud, 0.0..=1.0).show_value(false))
                    .on_hover_text("How loud it plays here. The saved sound does not change");
                if ui
                    .add_enabled(can_back, crate::theme::kit::Button::new("◀ Back"))
                    .on_disabled_hover_text("Nothing to go back to")
                    .on_hover_text("The sound as it was before the last change")
                    .clicked()
                {
                    back = true;
                }
            },
            |ui| {
                let r = theme::primary_button(ui, "export", "Export", "This sound, or the whole list");
                crate::ui::export_card::buttons_under(&r, |ui| {
                    if crate::theme::btn(ui, "This sound (.wav)…").on_hover_text("The selected sound as one file").clicked() {
                        export = true;
                        ui.close();
                    }
                    if crate::theme::btn_any(ui, "Every sound into a folder…")
                        .on_hover_text("Every sound in the list, as WAV files in one folder")
                        .clicked()
                    {
                        export_all = true;
                        ui.close();
                    }
                    if crate::theme::btn(ui, "This sound (.ksfx.json)…").on_hover_text("The settings, for another Audio file").clicked() {
                        export_json = true;
                        ui.close();
                    }
                });
                if crate::theme::btn(ui, "Send to sound bank").on_hover_text("So Rig, Model and Audio can use it").clicked() {
                    bank = true;
                }
                if crate::theme::btn(ui, "Use as instrument").on_hover_text("Play this sound as notes in your songs").clicked() {
                    inst = true;
                }
            },
        );
        if play {
            self.sfx_play();
        }
        if back && let Some(p) = self.sx.history.pop() {
            let k = self.sfx_current();
            self.d.sfx[k].params = p;
            self.sx.play_soon = self.sx.auto;
        }
        let k = self.sfx_current();
        let now = self.d.sfx[k].clone();
        if export {
            let p = now.params.clone();
            let file = file_name(&now.name);
            crate::ui::files::save_bytes(
                move || crate::ui::files::Dialog::new().set_title("Export the sound").add_filter("WAV", &["wav"]).set_file_name(file),
                sfx_wav(&p),
            );
        }
        if export_json {
            let file = format!("{}.ksfx.json", slug(&now.name));
            let bytes = serde_json::to_vec_pretty(&webfmt::sfx_file(&now)).unwrap_or_default();
            crate::ui::files::save_bytes(move || crate::ui::files::Dialog::new().set_file_name(file), bytes);
        }
        if export_all {
            let list = unique_files(&self.d.sfx);
            crate::ui::files::save_into(
                || crate::ui::files::Dialog::new().set_title("Folder for the WAV files"),
                move |dir| {
                    for (file, p) in &list {
                        std::fs::write(dir.join(file), sfx_wav(p)).map_err(|e| e.to_string()).map_err(anyhow::Error::msg)?;
                    }
                    Ok(crate::util::text::pl(format!("Exported {} sound(s)", list.len())))
                },
            );
        }
        if bank {
            self.sfx_render();
            let id = crate::sfx::bank().add_pcm(&now.name, &crate::sfx::Pcm { data: self.sx.wave.clone(), rate: RATE as f32 });
            crate::sfx::bank().file_as(id, "sound fx", "Sound FX");
            notify(Level::Success, format!("“{}” is in the sound bank", now.name));
        }
        if inst {
            let mut i = default_inst(InstType::Sfx, Some(&now.name));
            i.p.sfx = Some(now.id.clone());
            self.inst_id = Some(i.id.clone());
            self.d.instruments.push(i);
            self.commit();
            notify(Level::Success, format!("Added the instrument “{}”. Use it in your songs", now.name));
        }
        egui::Panel::left("soundfx_make").default_size(190.0).size_range(160.0..=260.0).frame(theme::card()).show(ui, |ui| {
            theme::fixed_panel(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    theme::section(ui, "Make a");
                    for (kind, label) in sfx::PRESET_LABELS {
                        if ui
                            .add(crate::theme::kit::Button::new(*label).min_size(vec2(ui.available_width(), 28.0)))
                            .on_hover_text("Each click rolls a new one")
                            .clicked()
                        {
                            let seed = self.sfx_roll_seed();
                            self.sfx_roll_to(sfx::preset(kind, seed), Some(label));
                        }
                    }
                    if ui
                        .add(
                            crate::theme::kit::Button::new(egui::RichText::new("Mutate").strong())
                                .min_size(vec2(ui.available_width(), 28.0)),
                        )
                        .on_hover_text("A close variation of this sound")
                        .clicked()
                    {
                        let seed = self.sfx_roll_seed();
                        let p = sfx::mutate(&self.sfx_params_now(), 0.12, seed);
                        self.sfx_roll_to(p, None);
                    }
                    theme::section(ui, "My sounds");
                    let mut remove = None;
                    for k in 0..self.d.sfx.len() {
                        ui.horizontal(|ui| {
                            let (id, name) = (self.d.sfx[k].id.clone(), self.d.sfx[k].name.clone());
                            let wide = (ui.available_width() - 40.0).max(40.0);
                            let button = crate::theme::kit::Button::selectable(
                                self.sfx_id.as_ref() == Some(&id),
                                if name.is_empty() { "Untitled".to_string() } else { name },
                            )
                            .truncate();
                            if ui.add_sized([wide, 22.0], button).clicked() {
                                self.sfx_id = Some(id);
                                self.sx.play_soon = self.sx.auto;
                            }
                            if self.d.sfx.len() > 1 && theme::icon_btn(ui, "close", "").on_hover_text("Remove").clicked() {
                                remove = Some(k);
                            }
                        });
                    }
                    if let Some(k) = remove {
                        self.sfx_remove(k);
                    }
                    if crate::theme::btn(ui, "+ Keep a copy").on_hover_text("Keeps this one and carries on with a copy").clicked() {
                        let k = self.sfx_current();
                        let mut copy = self.d.sfx[k].clone();
                        copy.id = uid("s");
                        copy.name = format!("{} {}", copy.name, self.d.sfx.len() + 1);
                        self.sfx_id = Some(copy.id.clone());
                        self.d.sfx.push(copy);
                    }
                });
            })
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(12))).show(
            ui,
            |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let k = self.sfx_current();
                    ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut self.d.sfx[k].name)
                            .id(egui::Id::unique("soundfx_name"))
                            .hint_text("Name")
                            .desired_width(280.0)
                            .font(egui::FontId::new(crate::theme::text::HEADING, theme::semibold())),
                    );
                    self.sfx_render();
                    let (r, resp) =
                        crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 120.0), egui::Sense::click(), "Click to play");
                    let p = ui.painter_at(r);
                    p.rect_filled(r, 6.0, theme::BAR);
                    p.line_segment([pos2(r.left(), r.center().y), pos2(r.right(), r.center().y)], Stroke::new(1.0, theme::SEPARATOR));
                    let wide = r.width().max(1.0) as usize;
                    let step = (self.sx.wave.len() as f32 / wide as f32).max(1.0);
                    for x in 0..wide {
                        let from = (x as f32 * step) as usize;
                        if from >= self.sx.wave.len() {
                            break;
                        }
                        let part = &self.sx.wave[from..(from + step.ceil() as usize).min(self.sx.wave.len())];
                        let (low, high) = part.iter().fold((0.0f32, 0.0f32), |a, v| (a.0.min(*v), a.1.max(*v)));
                        p.rect_filled(
                            Rect::from_min_max(
                                pos2(r.left() + x as f32, r.center().y - high * 56.0),
                                pos2(r.left() + x as f32 + 1.0, r.center().y - low * 56.0 + 1.0),
                            ),
                            0.0,
                            theme::ACCENT,
                        );
                    }
                    p.text(
                        r.right_top() + vec2(-8.0, 6.0),
                        egui::Align2::RIGHT_TOP,
                        format!("{:.2} s", self.sx.wave.len() as f32 / RATE as f32),
                        egui::FontId::monospace(crate::theme::text::BODY),
                        theme::TEXT_MUTED,
                    );
                    if resp.on_hover_text("Click to play").clicked() {
                        self.sfx_play();
                    }
                    ui.add_space(8.0);
                    let mut params = self.sfx_params_now();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Wave").color(theme::TEXT_SECONDARY));
                        for (k, name) in sfx::WAVES.iter().enumerate() {
                            if crate::theme::kit::selectable_label(ui, params.wave.round() as usize == k, *name).clicked() {
                                params.wave = k as f32;
                            }
                        }
                    });
                    let columns = ((ui.available_width() / 370.0).floor() as usize).clamp(1, 3);
                    ui.spacing_mut().item_spacing.x = 24.0;
                    ui.columns(columns, |cols| {
                        for (g, (title, keys)) in GROUPS.iter().enumerate() {
                            let ui = &mut cols[g % columns];
                            theme::section(ui, title);
                            for key in *keys {
                                let Some((low, high, stride, label)) = sfx::range(key) else { continue };
                                ui.horizontal(|ui| {
                                    let mut locked = self.sx.locked.contains(key);
                                    if crate::theme::kit::checkbox(ui, &mut locked, "")
                                        .on_hover_text("Keep this one when rolling")
                                        .changed()
                                    {
                                        if locked {
                                            self.sx.locked.push(key);
                                        } else {
                                            self.sx.locked.retain(|x| x != key);
                                        }
                                    }
                                    if ui
                                        .add_sized(
                                            [120.0, 18.0],
                                            egui::Label::new(egui::RichText::new(label).small().color(theme::TEXT_SECONDARY))
                                                .truncate()
                                                .sense(egui::Sense::click()),
                                        )
                                        .double_clicked()
                                    {
                                        params.set(key, SfxParams::default().get(key));
                                    }
                                    let mut v = params.get(key);
                                    ui.spacing_mut().slider_width = ui.available_width();
                                    if ui
                                        .add(crate::theme::kit::Slider::new(&mut v, low..=high).step_by(stride as f64).max_decimals(3))
                                        .changed()
                                    {
                                        params.set(key, v);
                                    }
                                });
                            }
                        }
                    });
                    if params != self.sfx_params_now() {
                        let held = std::mem::take(&mut self.sx.locked);
                        self.sfx_change(params);
                        self.sx.locked = held;
                    }
                });
            },
        );
        if self.sx.play_soon && !ctx.input(|i| i.pointer.any_down()) {
            self.sx.play_soon = false;
            if self.sx.auto {
                self.sfx_play();
            }
        }
        if !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused() && self.sx.seen != self.d.sfx {
            self.sx.seen = self.d.sfx.clone();
            self.commit();
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/audio/tabs/music/sfxtab/tests.rs"]
mod tests;
