use super::{SfxEvent, bank, bank::Edit, play};
use crate::theme;
use eframe::egui::{self, Color32, Rect, Sense, Stroke, pos2, vec2};
use std::{path::PathBuf, sync::mpsc::Receiver};

pub const LANE_H: f32 = 26.0;
pub fn sound_color(id: u32) -> Color32 {
    // The golden ratio spreads neighbouring ids over different groups.
    crate::theme::GROUPS[((id as f32 * 0.618_034 + 0.12).fract() * 8.0) as usize % 8]
}
type FileRx = Receiver<Option<Vec<PathBuf>>>;
fn pick_audio(ctx: &egui::Context) -> FileRx {
    crate::modules::dialog_thread(ctx, || crate::ui::files::Dialog::new().add_filter("Audio", &["wav", "ogg", "mp3", "flac"]).pick_files())
}
pub fn is_audio(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["wav", "ogg", "mp3", "flac"].contains(&e.to_lowercase().as_str()))
}
pub fn import(paths: &[PathBuf]) -> (Vec<u32>, String) {
    let mut b = bank();
    let (mut ids, mut bad) = (vec![], vec![]);
    for p in paths {
        match b.add_path(p) {
            Ok(id) => ids.push(id),
            Err(e) => bad.push(format!("{} ({e})", p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()))),
        }
    }
    let msg = if bad.is_empty() {
        format!("Added {} sound{}", ids.len(), if ids.len() == 1 { "" } else { "s" })
    } else {
        format!("Added {} · could not read {}", ids.len(), bad.join(", "))
    };
    (ids, msg)
}

#[derive(Default)]
pub struct Lane {
    pub sel: Option<u32>,
    drag: Option<(u32, f32)>,
    menu: Option<(Option<u32>, f32)>,
    import: Option<(FileRx, f32)>,
}
#[derive(Default)]
pub struct LaneOut {
    pub changed: bool,
    pub commit: bool,
}

pub fn lane(
    ui: &mut egui::Ui,
    rect: Rect,
    t2x: &dyn Fn(f32) -> f32,
    x2t: &dyn Fn(f32) -> f32,
    len: f32,
    fps: f32,
    evs: &mut Vec<SfxEvent>,
    st: &mut Lane,
) -> LaneOut {
    let mut out = LaneOut::default();
    let p = ui.painter_at(rect);
    let snap = |t: f32| ((t * fps.max(1.0)).round() / fps.max(1.0)).clamp(0.0, len.max(0.0));
    p.rect_filled(rect, 0.0, theme::DOCK);
    p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, theme::SEPARATOR));
    p.text(
        pos2(rect.min.x + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        "SOUNDS",
        egui::FontId::proportional(crate::theme::text::SMALL),
        theme::TEXT_MUTED,
    );
    let names = bank().names();
    let name_of = |id: u32| names.iter().find(|n| n.0 == id).map_or("(missing)".to_string(), |n| n.1.clone());
    let mut hits: Vec<(Rect, u32)> = vec![];
    for e in evs.iter() {
        let x = t2x(e.t);
        let nm = name_of(e.sound);
        let c = sound_color(e.sound);
        let g = p.layout_no_wrap(nm, egui::FontId::proportional(crate::theme::text::SMALL), theme::FIELD);
        let r = Rect::from_min_size(pos2(x, rect.min.y + 4.0), vec2(g.size().x + 10.0, rect.height() - 8.0));
        p.rect_filled(r, 4.0, c.gamma_multiply(if st.sel == Some(e.id) { 1.0 } else { 0.8 }));
        p.line_segment([pos2(x, rect.min.y + 2.0), pos2(x, rect.max.y - 2.0)], Stroke::new(2.0, c));
        if st.sel == Some(e.id) {
            p.rect_stroke(r, 4.0, Stroke::new(1.5, theme::TEXT), egui::StrokeKind::Outside);
        }
        p.galley(r.min + vec2(6.0, (r.height() - g.size().y) / 2.0), g, theme::BACKGROUND);
        hits.push((r, e.id));
    }
    if evs.is_empty() {
        p.text(
            pos2(t2x(0.0) + 8.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "right-click to add a sound (or drop an audio file on the window)",
            egui::FontId::proportional(crate::theme::text::SMALL),
            theme::TEXT_MUTED.gamma_multiply(0.7),
        );
    }
    let resp = ui.interact(rect, ui.scope_id().with("sfx_lane"), Sense::click_and_drag());
    let at = |pos: egui::Pos2| hits.iter().rev().find(|h| h.0.contains(pos)).map(|h| h.1);
    if resp.drag_started() {
        if let Some(pp) = resp.interact_pointer_pos() {
            if let Some(id) = at(pp) {
                let t = evs.iter().find(|e| e.id == id).map_or(0.0, |e| e.t);
                st.drag = Some((id, t - x2t(pp.x)));
                st.sel = Some(id);
            }
        }
    }
    if let (Some((id, off)), Some(pp)) = (st.drag, resp.interact_pointer_pos()) {
        if resp.dragged() {
            if let Some(e) = evs.iter_mut().find(|e| e.id == id) {
                let t = snap(x2t(pp.x) + off);
                if t != e.t {
                    e.t = t;
                    out.changed = true;
                }
            }
        }
    }
    if resp.drag_stopped() && st.drag.take().is_some() {
        out.commit = true;
    }
    if resp.clicked() {
        st.sel = resp.interact_pointer_pos().and_then(at);
        if let Some(e) = st.sel.and_then(|id| evs.iter().find(|e| e.id == id)) {
            play::event(e);
        }
    }
    if resp.secondary_clicked() {
        if let Some(pp) = resp.interact_pointer_pos() {
            let hit = at(pp);
            if hit.is_some() {
                st.sel = hit;
            }
            st.menu = Some((hit, snap(x2t(pp.x))));
        }
    }
    if resp.hovered() {
        if let Some(pp) = resp.hover_pos() {
            if at(pp).is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
    }
    if (resp.hovered() || st.sel.is_some() && ui.ui_contains_pointer())
        && !ui.ctx().text_edit_focused()
        && ui.input(|i| i.key_pressed(egui::Key::Delete))
    {
        if let Some(id) = st.sel.take() {
            evs.retain(|e| e.id != id);
            out.commit = true;
        }
    }
    let (menu_ev, menu_t) = st.menu.unwrap_or((None, 0.0));
    let mut close = false;
    resp.context_menu(|ui| {
        match menu_ev.and_then(|id| evs.iter().position(|e| e.id == id)) {
            Some(i) => {
                let e = &mut evs[i];
                ui.label(egui::RichText::new(format!("Sound at {:.2} s", e.t)).small().weak());
                crate::theme::kit::ComboBox::from_id_salt("sfx_pick").selected_text(name_of(e.sound)).show_ui(ui, |ui| {
                    for (id, n) in &names {
                        if crate::theme::kit::selectable_value(ui, &mut e.sound, *id, n).clicked() {
                            out.commit = true;
                        }
                    }
                });
                out.commit |= ui.add(crate::theme::slider(&mut e.vol, 0.0..=2.0).text("volume")).drag_stopped();
                out.commit |= ui.add(crate::theme::slider(&mut e.pitch, -12.0..=12.0).text("pitch (semitones)")).drag_stopped();
                out.commit |= ui
                    .add(crate::theme::slider(&mut e.rand, 0.0..=6.0).text("random pitch"))
                    .on_hover_text("Each play picks a pitch within +- this many semitones (footsteps, hits)")
                    .drag_stopped();
                let (mut dup, mut del) = (false, false);
                ui.horizontal(|ui| {
                    if crate::theme::btn(ui, "Play").clicked() {
                        play::event(e);
                    }
                    dup = crate::theme::btn(ui, "Duplicate").clicked();
                    del = crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER)).clicked();
                });
                if dup {
                    let mut d = evs[i].clone();
                    d.id = super::next_id(evs);
                    d.t = snap(d.t + 0.25);
                    st.sel = Some(d.id);
                    evs.push(d);
                    out.commit = true;
                    close = true;
                }
                if del {
                    let id = evs[i].id;
                    evs.retain(|x| x.id != id);
                    st.sel = None;
                    out.commit = true;
                    close = true;
                }
            }
            None => {
                ui.label(egui::RichText::new(format!("Add a sound at {menu_t:.2} s")).small().weak());
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    for (id, n) in &names {
                        if crate::theme::btn_any(ui, n).clicked() {
                            let e = SfxEvent { id: super::next_id(evs), t: menu_t, sound: *id, vol: 1.0, pitch: 0.0, rand: 0.0 };
                            st.sel = Some(e.id);
                            play::event(&e);
                            evs.push(e);
                            out.commit = true;
                            close = true;
                        }
                    }
                });
                if names.is_empty() {
                    ui.label(egui::RichText::new("No sounds yet").weak());
                }
                ui.separator();
                if crate::theme::btn(ui, "Import sound files…").clicked() {
                    st.import = Some((pick_audio(ui.ctx()), menu_t));
                    close = true;
                }
                if crate::suite::reachable("studio") && crate::theme::btn(ui, "Open the sound editor (Studio > Sound bank)").clicked() {
                    crate::modules::request_tab("studio");
                    crate::modules::mailbox::post("studio", "view", "bank".into());
                    close = true;
                }
            }
        }
        if close {
            ui.close();
        }
    });
    if let Some((rx, t)) = &st.import {
        if let Ok(r) = rx.try_recv() {
            let t = *t;
            st.import = None;
            if let Some(ps) = r {
                let (ids, _) = import(&ps);
                for (k, id) in ids.into_iter().enumerate() {
                    let e = SfxEvent { id: super::next_id(evs), t: snap(t + k as f32 * 0.25), sound: id, vol: 1.0, pitch: 0.0, rand: 0.0 };
                    st.sel = Some(e.id);
                    evs.push(e);
                    out.commit = true;
                }
            }
        }
    }
    if out.commit {
        out.changed = true;
    }
    out
}

pub struct Editor {
    pub sel: Option<u32>,
    import: Option<FileRx>,
    peaks: Option<(u32, String, Vec<(f32, f32)>)>,
    drag: Option<u8>,
    split: bool,
    thresh: f32,
    gap: f32,
    min_len: f32,
    pad: f32,
    slices: u32,
    use_slices: bool,
    pub status: String,
    tag: u64,
}
impl Default for Editor {
    fn default() -> Self {
        Editor {
            sel: None,
            import: None,
            peaks: None,
            drag: None,
            split: false,
            thresh: -36.0,
            gap: 0.15,
            min_len: 0.05,
            pad: 0.02,
            slices: 4,
            use_slices: false,
            status: String::new(),
            tag: 1,
        }
    }
}

impl Editor {
    pub fn import_paths(&mut self, ps: &[PathBuf]) {
        let (ids, msg) = import(ps);
        if let Some(id) = ids.first() {
            self.sel = Some(*id);
        }
        self.status = msg;
    }
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        if let Some(rx) = &self.import {
            if let Ok(r) = rx.try_recv() {
                self.import = None;
                if let Some(ps) = r {
                    self.import_paths(&ps);
                }
            }
        }
        let list = bank().sounds.iter().map(|s| (s.id, s.name.clone())).collect::<Vec<_>>();
        if self.sel.is_some_and(|id| !list.iter().any(|s| s.0 == id)) {
            self.sel = list.first().map(|s| s.0);
        }
        if self.sel.is_none() {
            self.sel = list.first().map(|s| s.0);
        }
        egui::Panel::left("snd_list").default_size(230.0).size_range(172.5..=345.0).frame(crate::theme::card()).show(ui, |ui| {
            crate::theme::fixed_panel(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Sounds");
                    if crate::theme::btn(ui, "Import…").on_hover_text("WAV, OGG, MP3 or FLAC (or drop files on the window)").clicked() {
                        self.import = Some(pick_audio(ui.ctx()));
                    }
                });
                ui.label(
                    egui::RichText::new("Sounds here can be placed on Rig 2D and Animate timelines and export with them to Godot.")
                        .small()
                        .weak(),
                );
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (id, n) in &list {
                        let r = ui.add(
                            crate::theme::kit::Button::selectable(self.sel == Some(*id), egui::RichText::new(n))
                                .min_size(vec2(ui.available_width(), 22.0)),
                        );
                        if r.clicked() {
                            self.sel = Some(*id);
                            self.split = false;
                        }
                        if r.double_clicked() {
                            play::sound(*id, 1.0, 0.0);
                        }
                    }
                });
                if list.is_empty() {
                    ui.add_space(20.0);
                    ui.label(egui::RichText::new("No sounds yet. A long recording can be split into several.").weak());
                }
            })
        });
        let Some(id) = self.sel else {
            ui.centered_and_justified(|ui| ui.label(egui::RichText::new("Import sounds to edit them").color(theme::TEXT_MUTED)));
            return;
        };
        let (name, edit, src) = {
            let mut b = bank();
            let s = b.get(id).map(|s| (s.name.clone(), s.edit.clone()));
            let src = b.source(id);
            match (s, src) {
                (Some((n, e)), Some(p)) => (n, e, p),
                _ => {
                    ui.label("This sound's audio could not be decoded.");
                    return;
                }
            }
        };
        let (mut name2, mut e) = (name.clone(), edit.clone());
        let dur = src.secs();
        ui.horizontal(|ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut name2).desired_width(220.0));
            ui.weak(format!("{:.2} s of {:.2} s source · {} Hz", if e.end > 0.0 { e.end } else { dur } - e.start, dur, src.rate as u32));
        });
        if self.peaks.as_ref().map_or(true, |p| p.0 != id) {
            let n = 2048usize;
            let per = (src.data.len() / n).max(1);
            let pk = src.data.chunks(per).map(|c| c.iter().fold((0f32, 0f32), |(a, b), v| (a.min(*v), b.max(*v)))).collect();
            self.peaks = Some((id, String::new(), pk));
        }
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 170.0), Sense::click_and_drag());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 4.0, theme::BACKGROUND);
        let t2x = |t: f32| rect.min.x + t / dur.max(1e-4) * rect.width();
        let x2t = |x: f32| ((x - rect.min.x) / rect.width() * dur).clamp(0.0, dur);
        let end = if e.end > 0.0 { e.end } else { dur };
        let c = sound_color(id);
        if let Some((_, _, pk)) = &self.peaks {
            let n = pk.len() as f32;
            for (i, (lo, hi)) in pk.iter().enumerate() {
                let x = rect.min.x + i as f32 / n * rect.width();
                let t = i as f32 / n * dur;
                let inside = t >= e.start && t <= end;
                p.line_segment(
                    [pos2(x, rect.center().y - hi * rect.height() * 0.48), pos2(x, rect.center().y - lo * rect.height() * 0.48)],
                    Stroke::new(1.0, if inside { c } else { c.gamma_multiply(0.25) }),
                );
            }
        }
        let regions = if self.split {
            if self.use_slices {
                let w = (end - e.start) / self.slices.max(1) as f32;
                (0..self.slices.max(1)).map(|k| (e.start + k as f32 * w, e.start + (k + 1) as f32 * w)).collect()
            } else {
                super::bank::split(&src, self.thresh, self.gap, self.min_len, self.pad)
            }
        } else {
            vec![]
        };
        if self.split {
            for (k, (a, b)) in regions.iter().enumerate() {
                let r = Rect::from_x_y_ranges(t2x(*a)..=t2x(*b), rect.y_range());
                p.rect_filled(r, 0.0, sound_color(k as u32 + 7).gamma_multiply(0.18));
                p.rect_stroke(r, 0.0, Stroke::new(1.0, sound_color(k as u32 + 7)), egui::StrokeKind::Inside);
                p.text(
                    r.left_top() + vec2(4.0, 4.0),
                    egui::Align2::LEFT_TOP,
                    format!("{}", k + 1),
                    egui::FontId::proportional(crate::theme::text::SMALL),
                    theme::TEXT,
                );
            }
        } else {
            let hs = [
                (0u8, t2x(e.start), rect.min.y, "trim start"),
                (1, t2x(end), rect.min.y, "trim end"),
                (2, t2x(e.start + e.fade_in), rect.min.y + 8.0, "fade in"),
                (3, t2x(end - e.fade_out), rect.min.y + 8.0, "fade out"),
            ];
            p.add(egui::Shape::convex_polygon(
                vec![pos2(t2x(e.start), rect.max.y), pos2(t2x(e.start), rect.min.y), pos2(t2x(e.start + e.fade_in), rect.min.y)],
                theme::a(theme::BACKGROUND, 0),
                Stroke::new(1.0, theme::DECORATION),
            ));
            p.line_segment([pos2(t2x(end - e.fade_out), rect.min.y), pos2(t2x(end), rect.max.y)], Stroke::new(1.0, theme::DECORATION));
            for (k, x, y, _) in hs {
                if k < 2 {
                    p.line_segment([pos2(x, rect.min.y), pos2(x, rect.max.y)], Stroke::new(2.0, theme::TEXT));
                    p.rect_filled(Rect::from_center_size(pos2(x, rect.max.y - 8.0), vec2(8.0, 16.0)), 2.0, theme::TEXT);
                } else {
                    p.rect_filled(Rect::from_center_size(pos2(x, y), vec2(10.0, 10.0)), 2.0, theme::DECORATION);
                }
            }
            if resp.drag_started() {
                if let Some(pp) = resp.interact_pointer_pos() {
                    self.drag = hs
                        .iter()
                        .min_by(|a, b| {
                            ((a.1 - pp.x).abs()
                                + if pp.y < rect.min.y + 20.0 && a.0 >= 2 {
                                    0.0
                                } else if a.0 >= 2 {
                                    30.0
                                } else {
                                    0.0
                                })
                            .total_cmp(
                                &((b.1 - pp.x).abs()
                                    + if pp.y < rect.min.y + 20.0 && b.0 >= 2 {
                                        0.0
                                    } else if b.0 >= 2 {
                                        30.0
                                    } else {
                                        0.0
                                    }),
                            )
                        })
                        .filter(|h| (h.1 - pp.x).abs() < 14.0)
                        .map(|h| h.0);
                }
            }
            if let (Some(h), Some(pp)) = (self.drag, resp.interact_pointer_pos()) {
                if resp.dragged() {
                    let t = x2t(pp.x);
                    match h {
                        0 => e.start = t.min(end - 0.01),
                        1 => e.end = t.max(e.start + 0.01),
                        2 => e.fade_in = (t - e.start).clamp(0.0, end - e.start),
                        _ => e.fade_out = (end - t).clamp(0.0, end - e.start),
                    }
                }
            }
            if resp.drag_stopped() {
                self.drag = None;
            }
            if let Some(pp) = resp.hover_pos() {
                if hs.iter().any(|h| (h.1 - pp.x).abs() < 14.0) {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
            }
        }
        if let Some(t) = play::position(self.tag, src.rate) {
            let f = 2f32.powf(e.pitch / 12.0);
            let x = t2x(if e.reverse { end - t * f } else { e.start + t * f });
            if x <= rect.max.x {
                p.line_segment([pos2(x, rect.min.y), pos2(x, rect.max.y)], Stroke::new(1.5, theme::ACCENT));
                ui.ctx().request_repaint();
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::theme::kit::Button::new("Play").fill(theme::ACCENT_FILL)).on_hover_text("Space").clicked()
                || (ui.input(|i| i.key_pressed(egui::Key::Space)) && !ui.ctx().text_edit_focused())
            {
                self.tag += 1;
                if let Some(pc) = bank().rendered(id) {
                    play::pcm(pc, 1.0, 0.0, self.tag);
                }
            }
            if crate::theme::btn(ui, "Stop").clicked() {
                play::stop();
            }
            ui.separator();
            ui.label("gain");
            ui.add(crate::theme::drag_value(&mut e.gain_db).range(-36.0..=24.0).speed(0.1).suffix(" dB"));
            ui.label("pitch");
            ui.add(crate::theme::drag_value(&mut e.pitch).range(-24.0..=24.0).speed(0.05).suffix(" st"));
            crate::theme::kit::checkbox(ui, &mut e.normalize, "normalise");
            crate::theme::kit::checkbox(ui, &mut e.reverse, "reverse");
            if crate::theme::btn(ui, "Reset").on_hover_text("Back to the untouched source").clicked() {
                e = Edit::default();
            }
        });
        ui.horizontal(|ui| {
            if crate::theme::btn(ui, "Duplicate").clicked() {
                let nid = bank().derive(id, &format!("{name} copy"), e.clone());
                self.sel = nid;
            }
            if crate::theme::btn(ui, "Export WAV…").clicked() {
                if let Some(pc) = bank().rendered(id) {
                    let n = format!("{}.wav", super::slugify(&name));
                    crate::ui::files::save_bytes(
                        move || crate::ui::files::Dialog::new().set_file_name(&n).add_filter("WAV", &["wav"]),
                        super::bank::wav(&pc),
                    );
                }
            }
            if crate::theme::btn_any(ui, egui::RichText::new("Delete").color(theme::DANGER)).clicked() {
                bank().remove(id);
                self.sel = None;
                return;
            }
            ui.separator();
            crate::theme::kit::toggle_value(ui, &mut self.split, "Split into sounds…")
                .on_hover_text("Cut a long recording into separate sounds (by silence, or into equal slices)");
        });
        if self.split {
            crate::theme::group().show(ui, |ui| {
                ui.horizontal(|ui| {
                    crate::theme::kit::selectable_value(ui, &mut self.use_slices, false, "At silences");
                    crate::theme::kit::selectable_value(ui, &mut self.use_slices, true, "Equal slices");
                });
                if self.use_slices {
                    ui.add(crate::theme::slider(&mut self.slices, 2..=64).text("slices"));
                } else {
                    ui.add(crate::theme::slider(&mut self.thresh, -60.0..=-6.0).suffix(" dB").text("silence below peak"));
                    ui.add(crate::theme::slider(&mut self.gap, 0.02..=2.0).suffix(" s").text("min. gap"));
                    ui.add(crate::theme::slider(&mut self.min_len, 0.0..=2.0).suffix(" s").text("min. length"));
                    ui.add(crate::theme::slider(&mut self.pad, 0.0..=0.3).suffix(" s").text("padding"));
                }
                ui.horizontal(|ui| {
                    ui.label(format!("{} sound{} found", regions.len(), if regions.len() == 1 { "" } else { "s" }));
                    if ui
                        .add_enabled(
                            !regions.is_empty(),
                            crate::theme::kit::Button::new(egui::RichText::new(format!("Create {} sounds", regions.len())).strong())
                                .fill(theme::ACCENT_FILL),
                        )
                        .on_disabled_hover_text("There are no marked parts to split off yet")
                        .clicked()
                    {
                        let mut b = bank();
                        let mut first = None;
                        for (k, (a, z)) in regions.iter().enumerate() {
                            let ne = Edit { start: *a, end: *z, fade_in: e.fade_in.min(0.01), fade_out: 0.01, ..e.clone() };
                            let nid = b.derive(id, &format!("{name} {:02}", k + 1), ne);
                            first = first.or(nid);
                        }
                        drop(b);
                        self.status = format!("Created {} sounds from \"{name}\"", regions.len());
                        self.sel = first;
                        self.split = false;
                    }
                });
            });
        }
        if !self.status.is_empty() {
            ui.label(egui::RichText::new(&self.status).small().color(theme::TEXT_MUTED));
        }
        if name2 != name || e != edit {
            let mut b = bank();
            if let Some(s) = b.get_mut(id) {
                s.name = name2;
                s.edit = e;
            }
        }
    }
}
