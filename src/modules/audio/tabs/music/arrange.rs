use super::*;
use crate::modules::audio::tabs::studio::rec::Recorder;
use crate::sfx::bank::{self, Edit};
use std::collections::HashMap;

enum ADrag {
    Move { grab: f32 },
    TrimR,
    TrimL { t0: f32, off0: f32, len0: f32 },
    Region { tr: usize, b0: f32 },
    Loop { b0: f32 },
}
#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Clip(usize, usize, u8),
    Lane(usize, f32),
    None,
}
pub struct ArrUi {
    ppb: f32,
    sx: f32,
    sy: f32,
    lane_h: f32,
    snap: f32,
    sel: Option<(usize, usize)>,
    pub(super) track: usize,
    drag: Option<ADrag>,
    region: Option<(usize, f32, f32)>,
    peaks: HashMap<u32, (Edit, Arc<Vec<(f32, f32)>>, f32, usize)>,
    pub(super) rec: Option<(Recorder, usize, f32, u64)>,
    q: String,
    folder: Option<String>,
}
impl Default for ArrUi {
    fn default() -> Self {
        ArrUi {
            ppb: 28.0,
            sx: 0.0,
            sy: 0.0,
            lane_h: 62.0,
            snap: 1.0,
            sel: None,
            track: 0,
            drag: None,
            region: None,
            peaks: HashMap::new(),
            rec: None,
            q: String::new(),
            folder: None,
        }
    }
}
const HEAD_W: f32 = 196.0;
const RULER_H: f32 = 22.0;
const PBLK: usize = 256;

fn snapv(b: f32, s: f32) -> f32 {
    if s > 0.0 { (b / s).round() * s } else { b }
}

impl ArrUi {
    fn peaks(&mut self, id: u32) -> Option<(Arc<Vec<(f32, f32)>>, f32, usize)> {
        let mut b = bank::bank();
        let e = b.get(id)?.edit.clone();
        if let Some((pe, p, r, n)) = self.peaks.get(&id) {
            if *pe == e {
                return Some((p.clone(), *r, *n));
            }
        }
        let pcm = b.rendered(id)?;
        drop(b);
        let pk: Vec<(f32, f32)> = pcm.data.chunks(PBLK).map(|c| c.iter().fold((0f32, 0f32), |(l, h), v| (l.min(*v), h.max(*v)))).collect();
        let v = (Arc::new(pk), pcm.rate, pcm.data.len());
        self.peaks.insert(id, (e, v.0.clone(), v.1, v.2));
        Some(v)
    }
}

impl Music {
    fn spb(&self, si: usize) -> f32 {
        60.0 / self.d.songs[si].bpm.max(1.0)
    }
    fn clip_secs(&mut self, c: &AClip) -> f32 {
        let full = self.arr.peaks(c.sound).map_or(0.0, |(_, r, n)| n as f32 / r.max(1.0));
        let rest = (full - c.off).max(0.0);
        if c.len > 0.0 { c.len.min(rest) } else { rest }
    }
    fn daw_song(&mut self) -> usize {
        if self.song_idx().is_none() || self.d.songs[self.song_idx().unwrap()].mode != Mode::Roll {
            self.new_song(Mode::Roll);
        }
        self.song_idx().unwrap()
    }
    fn add_audio_track(&mut self, si: usize) -> usize {
        let r = self.d.songs[si].roll.as_mut().unwrap();
        let n = r.tracks.iter().filter(|t| t.audio).count() + 1;
        let inst = r.tracks.first().map(|t| t.inst.clone()).unwrap_or_default();
        r.tracks.push(RollTrack {
            id: uid("t"),
            name: format!("Audio {n}"),
            inst,
            mix: Mix { vol: 0.9, ..Default::default() },
            notes: vec![],
            audio: true,
            clips: vec![],
        });
        r.tracks.len() - 1
    }
    fn add_midi_track(&mut self, si: usize) -> usize {
        let insts: Vec<String> = self.d.instruments.iter().map(|i| i.id.clone()).collect();
        let r = self.d.songs[si].roll.as_mut().unwrap();
        let n = r.tracks.len();
        r.tracks.push(RollTrack {
            id: uid("t"),
            name: format!("Track {}", n + 1),
            inst: insts[n % insts.len().max(1)].clone(),
            mix: Mix { send: 0.1, ..Default::default() },
            notes: vec![],
            audio: false,
            clips: vec![],
        });
        n
    }
    pub(super) fn place_clips(&mut self, ids: &[u32]) {
        if ids.is_empty() {
            return;
        }
        let si = self.daw_song();
        let spb = self.spb(si);
        let tr = {
            let r = self.d.songs[si].roll.as_ref().unwrap();
            if r.tracks.get(self.arr.track).is_some_and(|t| t.audio) { Some(self.arr.track) } else { r.tracks.iter().position(|t| t.audio) }
        };
        let tr = tr.unwrap_or_else(|| self.add_audio_track(si));
        let mut t = self.roll.start;
        for id in ids {
            let name = bank::bank().get(*id).map(|s| s.name.clone()).unwrap_or_default();
            let c = AClip { sound: *id, t, off: 0.0, len: 0.0, gain: 1.0, name };
            let secs = self.clip_secs(&c);
            self.d.songs[si].roll.as_mut().unwrap().tracks[tr].clips.push(c);
            t += (secs / spb * 4.0).ceil() / 4.0;
        }
        self.fit_bars(si);
        self.arr.track = tr;
        self.view = View::Arrange;
        self.commit();
        self.status = format!(
            "Placed {} clip{} on {}",
            ids.len(),
            if ids.len() == 1 { "" } else { "s" },
            self.d.songs[si].roll.as_ref().unwrap().tracks[tr].name
        );
    }
    fn fit_bars(&mut self, si: usize) {
        let spb = self.spb(si);
        let mut end = 0f32;
        let clips: Vec<AClip> =
            self.d.songs[si].roll.as_ref().map(|r| r.tracks.iter().flat_map(|t| t.clips.clone()).collect()).unwrap_or_default();
        for c in &clips {
            end = end.max(c.t + self.clip_secs(c) / spb);
        }
        let r = self.d.songs[si].roll.as_mut().unwrap();
        let bpb = r.ts[0] as f32 * 4.0 / r.ts[1].max(1) as f32;
        let need = (end / bpb).ceil() as u32;
        if need > r.bars {
            r.bars = need.min(512);
        }
    }
    pub(super) fn bank_insts(&mut self, ids: &[u32]) {
        let mut n = 0;
        for id in ids {
            let (name, p) = {
                let mut b = bank::bank();
                (b.get(*id).map(|s| s.name.clone()), b.rendered(*id))
            };
            let (Some(name), Some(p)) = (name, p) else { continue };
            self.import_sample_bytes(&format!("{name}.wav"), bank::wav_f32(&p));
            if let Some(i) = self.d.instruments.last_mut() {
                i.p.loop_end = 0.0;
            }
            n += 1;
        }
        if n > 0 {
            self.commit();
            self.status = format!("{n} sample instrument{} made from the sound bank", if n == 1 { "" } else { "s" });
        }
    }
    pub(super) fn bounce(&mut self) {
        let Some(si) = self.song_idx() else { return };
        let song = self.d.songs[si].clone();
        let (insts, rt, _) = self.render_inputs();
        let origin = if song.mode == Mode::Tracker { "tracker" } else { "daw" };
        self.spawn_job("Bouncing", move |pr| {
            let r = render_song(&song, &insts, &rt, &RenderOpts::default(), Some(pr));
            let n = r.channels.first().map_or(0, |c| c.len());
            let mono: Vec<f32> = (0..n).map(|i| r.channels.iter().map(|c| c[i]).sum::<f32>() / r.channels.len().max(1) as f32).collect();
            let id = bank::bank().add_take(
                &format!("{} (bounce)", song.name),
                &crate::sfx::Pcm { data: mono, rate: r.sr as f32 },
                origin,
                "Bounces",
            );
            if let Some(s) = bank::bank().get_mut(id) {
                s.tags = vec!["bounce".into()];
            }
            Ok(format!("\"{}\" bounced into the sound bank ({:.1} s)", song.name, r.seconds))
        });
    }
    fn hit(&mut self, si: usize, l: Rect, p: egui::Pos2) -> Hit {
        if !l.contains(p) {
            return Hit::None;
        }
        let spb = self.spb(si);
        let tr = ((p.y - l.top() + self.arr.sy) / self.arr.lane_h).floor() as isize;
        let beat = self.arr.sx + (p.x - l.left()) / self.arr.ppb;
        let n = self.d.songs[si].roll.as_ref().map_or(0, |r| r.tracks.len());
        if tr < 0 || tr as usize >= n {
            return Hit::None;
        }
        let tr = tr as usize;
        let clips = self.d.songs[si].roll.as_ref().unwrap().tracks[tr].clips.clone();
        for (ci, c) in clips.iter().enumerate().rev() {
            let d = self.clip_secs(c) / spb;
            if beat >= c.t && beat <= c.t + d {
                let (xa, xb) = (l.left() + (c.t - self.arr.sx) * self.arr.ppb, l.left() + (c.t + d - self.arr.sx) * self.arr.ppb);
                return Hit::Clip(
                    tr,
                    ci,
                    if p.x - xa < 7.0 && xb - xa > 20.0 {
                        1
                    } else if xb - p.x < 7.0 {
                        2
                    } else {
                        0
                    },
                );
            }
        }
        Hit::Lane(tr, beat)
    }

    pub(super) fn arrange_view(&mut self, ui: &mut egui::Ui) {
        let Some(si) = self.song_idx().filter(|&i| self.d.songs[i].mode == Mode::Roll) else {
            self.song_view(ui);
            return;
        };
        let mut commit = false;
        let ntr = self.d.songs[si].roll.as_ref().map_or(0, |r| r.tracks.len());
        if let Some((tr, ci)) = self.arr.sel {
            if self.d.songs[si].roll.as_ref().and_then(|r| r.tracks.get(tr)).is_none_or(|t| ci >= t.clips.len()) {
                self.arr.sel = None;
            }
        }
        if self.arr.region.is_some_and(|(tr, _, _)| tr >= ntr) {
            self.arr.region = None;
        }
        if self.arr.track >= ntr {
            self.arr.track = 0;
        }
        ui.horizontal_wrapped(|ui| {
            if crate::theme::btn(ui, "+ Instrument track").clicked() {
                let t = self.add_midi_track(si);
                self.arr.track = t;
                commit = true;
            }
            if crate::theme::btn(ui, "+ Audio track").clicked() {
                let t = self.add_audio_track(si);
                self.arr.track = t;
                commit = true;
            }
            ui.separator();
            ui.label("snap");
            crate::theme::kit::ComboBox::from_id_salt("arr_snap")
                .width(70.0)
                .selected_text(match self.arr.snap {
                    s if s == 0.0 => "off".into(),
                    s if s >= 4.0 => "bar".into(),
                    s if s >= 1.0 => "beat".into(),
                    s => format!("1/{}", (1.0 / s) as u32),
                })
                .show_ui(ui, |ui| {
                    for (v, l) in [(4.0, "bar"), (1.0, "beat"), (0.5, "1/2"), (0.25, "1/4"), (0.125, "1/8"), (0.0, "off")] {
                        crate::theme::kit::selectable_value(ui, &mut self.arr.snap, v, l);
                    }
                });
            ui.label("zoom");
            ui.add(crate::theme::slider(&mut self.arr.ppb, 6.0..=160.0).logarithmic(true).show_value(false));
            if let Some(r) = self.d.songs[si].roll.as_mut() {
                ui.label("bars");
                let a = ui.add(crate::theme::drag_value(&mut r.bars).range(1..=512));
                if a.drag_stopped() || a.lost_focus() {
                    commit = true;
                }
            }
            ui.separator();
            let has = self.arr.sel.is_some();
            if ui
                .add_enabled(has, crate::theme::kit::Button::new("Split at cursor"))
                .on_disabled_hover_text("Pick a clip first")
                .on_hover_text("S")
                .clicked()
            {
                commit |= self.split_sel(si);
            }
            if ui
                .add_enabled(has || self.arr.region.is_some(), crate::theme::kit::Button::new("Duplicate"))
                .on_disabled_hover_text("Pick a clip or drag over a region first")
                .on_hover_text("Ctrl+D - clip, or the selected bars of an instrument track")
                .clicked()
            {
                commit |= self.duplicate(si);
            }
            if crate::theme::btn_if(ui, has || self.arr.region.is_some(), crate::theme::danger("Delete"))
                .on_disabled_hover_text("Pick a clip or drag over a region first")
                .on_hover_text("Delete")
                .clicked()
            {
                commit |= self.delete_sel(si);
            }
            if let Some((tr, ci)) = self.arr.sel {
                if let Some(c) = self.d.songs[si].roll.as_mut().and_then(|r| r.tracks.get_mut(tr)).and_then(|t| t.clips.get_mut(ci)) {
                    ui.separator();
                    ui.label("clip gain");
                    let mut db = crate::sfx::fx::a2db(c.gain).max(-40.0);
                    let r = ui.add(crate::theme::drag_value(&mut db).range(-40.0..=12.0).suffix(" dB").speed(0.2));
                    if r.changed() {
                        c.gain = crate::sfx::fx::db2a(db);
                    }
                    if r.drag_stopped() || r.lost_focus() {
                        commit = true;
                    }
                    let sid = c.sound;
                    if crate::theme::small(ui, "Edit in Record")
                        .on_hover_text("Open the sound bank editor on this sound (processing, trim)")
                        .clicked()
                    {
                        request_tab("studio");
                        mailbox::post("studio", "view", format!("bank:{sid}"));
                    }
                }
            }
        });
        ui.add_space(2.0);
        commit |= self.timeline(ui, si);
        if commit {
            self.commit();
        }
    }

    pub(super) fn sound_browser(&mut self, ui: &mut egui::Ui, si: usize) {
        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.arr.q).hint_text("search").desired_width(f32::INFINITY));
        let folders = bank::bank().folders();
        crate::theme::kit::ComboBox::from_id_salt("arr_fold")
            .width(ui.available_width() - 8.0)
            .selected_text(self.arr.folder.clone().unwrap_or_else(|| "All folders".into()))
            .show_ui(ui, |ui| {
                if crate::theme::kit::selectable_label(ui, self.arr.folder.is_none(), "All folders").clicked() {
                    self.arr.folder = None;
                }
                for f in folders {
                    if crate::theme::kit::selectable_label(ui, self.arr.folder.as_ref() == Some(&f), &f).clicked() {
                        self.arr.folder = Some(f);
                    }
                }
            });
        let q = self.arr.q.to_lowercase();
        let list: Vec<(u32, String, String)> = {
            let b = bank::bank();
            b.sounds
                .iter()
                .filter(|s| {
                    (q.is_empty() || s.name.to_lowercase().contains(&q) || s.tags.iter().any(|t| t.contains(&q)))
                        && self.arr.folder.as_ref().is_none_or(|f| s.folder.starts_with(f.as_str()))
                })
                .map(|s| (s.id, s.name.clone(), s.origin.clone()))
                .collect()
        };
        let mut place = None;
        egui::ScrollArea::vertical().id_salt("arr_snd_l").auto_shrink([false, false]).show(ui, |ui| {
            for (id, name, origin) in &list {
                let r = ui
                    .dnd_drag_source(egui::Id::unique(("arr_dnd", *id)), *id, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let (rc, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                            ui.painter().rect_filled(rc, 2.0, crate::sfx::ui::sound_color(*id));
                            ui.label(name);
                        });
                    })
                    .response;
                let r = r.on_hover_text(format!("{name}{}", if origin.is_empty() { String::new() } else { format!("\nfrom {origin}") }));
                if r.double_clicked() {
                    place = Some(*id);
                }
                if ui.input(|i| i.pointer.any_released()) && r.hovered() && !r.dragged() {}
            }
            if list.is_empty() {
                crate::forge_ui::empty(ui, "plus", "Nothing here yet", "Record or add sounds first.");
            }
        });
        let _ = si;
        if let Some(id) = place {
            self.place_clips(&[id]);
        }
    }

    fn timeline(&mut self, ui: &mut egui::Ui, si: usize) -> bool {
        let mut commit = false;
        let rect = ui.available_rect_before_wrap();
        let spb = self.spb(si);
        let lanes = Rect::from_min_max(pos2(rect.left() + HEAD_W, rect.top() + RULER_H), rect.max);
        let ruler = Rect::from_min_max(pos2(lanes.left(), rect.top()), pos2(rect.right(), lanes.top()));
        let resp = ui.interact(lanes, ui.scope_id().with("arr_lanes"), Sense::click_and_drag());
        let rresp = ui.interact(ruler, ui.scope_id().with("arr_ruler"), Sense::click_and_drag());
        let (ntr, bpb, beats, loop_) = {
            let r = self.d.songs[si].roll.as_ref().unwrap();
            let bpb = r.ts[0] as f32 * 4.0 / r.ts[1].max(1) as f32;
            (r.tracks.len(), bpb, r.bars as f32 * bpb, r.loop_.clone())
        };
        if let Some(hp) = resp.hover_pos().or(rresp.hover_pos()) {
            let (sc, zd, shift) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers.shift));
            if zd != 1.0 {
                let b = self.arr.sx + (hp.x - lanes.left()) / self.arr.ppb;
                self.arr.ppb = (self.arr.ppb * zd).clamp(6.0, 160.0);
                self.arr.sx = (b - (hp.x - lanes.left()) / self.arr.ppb).max(0.0);
            } else if shift || sc.x != 0.0 {
                let d = if sc.x != 0.0 { sc.x } else { sc.y };
                self.arr.sx = (self.arr.sx - d / self.arr.ppb).max(0.0);
            } else if sc.y != 0.0 {
                self.arr.sy = (self.arr.sy - sc.y).clamp(0.0, (ntr as f32 * self.arr.lane_h - lanes.height() + 20.0).max(0.0));
            }
        }
        let b2x = |b: f32, s: &ArrUi| lanes.left() + (b - s.sx) * s.ppb;
        let x2b = |x: f32, s: &ArrUi| s.sx + (x - lanes.left()) / s.ppb;
        let p = ui.painter_at(rect);
        p.rect_filled(ruler, 0.0, FIELD);
        let bars_vis = ((lanes.width() / self.arr.ppb) / bpb).ceil() as i32 + 1;
        let step = if self.arr.ppb * bpb < 30.0 { 4 } else { 1 };
        if loop_.on {
            p.rect_filled(
                Rect::from_x_y_ranges(
                    b2x(loop_.start, &self.arr).max(ruler.left())..=b2x(loop_.end, &self.arr).min(ruler.right()),
                    ruler.y_range(),
                ),
                0.0,
                INFO.gamma_multiply(0.35),
            );
        }
        let b0 = (self.arr.sx / bpb).floor() as i32;
        for bar in b0..b0 + bars_vis {
            if bar % step != 0 {
                continue;
            }
            let x = b2x(bar as f32 * bpb, &self.arr);
            p.line_segment([pos2(x, ruler.top()), pos2(x, ruler.bottom())], egui::Stroke::new(1.0, crate::theme::TEXT_MUTED));
            p.text(
                pos2(x + 3.0, ruler.center().y),
                Align2::LEFT_CENTER,
                format!("{}", bar + 1),
                FontId::monospace(crate::theme::text::SMALL),
                crate::theme::TEXT_SECONDARY,
            );
        }
        p.rect_filled(lanes, 0.0, crate::theme::BACKGROUND);
        let end_x = b2x(beats, &self.arr);
        if end_x < lanes.right() {
            p.rect_filled(
                Rect::from_x_y_ranges(end_x..=lanes.right(), lanes.y_range()),
                0.0,
                crate::theme::a(crate::theme::BACKGROUND, 90),
            );
        }
        let bstep = if self.arr.ppb >= 14.0 { 1.0 } else { bpb };
        let mut b = (self.arr.sx / bstep).floor() * bstep;
        while b2x(b, &self.arr) < lanes.right() {
            let x = b2x(b, &self.arr);
            let bar = (b / bpb).fract().abs() < 1e-4;
            p.line_segment(
                [pos2(x, lanes.top()), pos2(x, lanes.bottom())],
                egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, if bar { 22 } else { 8 })),
            );
            b += bstep;
        }
        let tracks = self.d.songs[si].roll.as_ref().unwrap().tracks.clone();
        for (ti, t) in tracks.iter().enumerate() {
            let y0 = lanes.top() + ti as f32 * self.arr.lane_h - self.arr.sy;
            if y0 + self.arr.lane_h < lanes.top() || y0 > lanes.bottom() {
                continue;
            }
            let lane = Rect::from_min_size(pos2(lanes.left(), y0), vec2(lanes.width(), self.arr.lane_h));
            let col = roll::TRACK_COLORS[ti % 8];
            if ti == self.arr.track {
                p.rect_filled(lane, 0.0, crate::theme::a(crate::theme::TEXT, 6));
            }
            p.line_segment([lane.left_bottom(), lane.right_bottom()], egui::Stroke::new(1.0, crate::theme::SEPARATOR));
            if let Some((rt, a, bb)) = self.arr.region {
                if rt == ti {
                    p.rect_filled(
                        Rect::from_x_y_ranges(b2x(a.min(bb), &self.arr)..=b2x(a.max(bb), &self.arr), lane.y_range()),
                        0.0,
                        ACCENT.gamma_multiply(0.2),
                    );
                }
            }
            if !t.audio {
                let (lo, hi) = t.notes.iter().fold((127, 0), |(l, h), n| (l.min(n.p), h.max(n.p)));
                let span = (hi - lo).max(11) as f32 + 1.0;
                for n in &t.notes {
                    let (xa, xb) = (b2x(n.t, &self.arr), b2x(n.t + n.d, &self.arr));
                    if xb < lanes.left() || xa > lanes.right() {
                        continue;
                    }
                    let y = y0 + 5.0 + (1.0 - (n.p - lo) as f32 / span) * (self.arr.lane_h - 12.0);
                    p.rect_filled(Rect::from_min_max(pos2(xa, y - 1.5), pos2(xb.max(xa + 1.5), y + 1.5)), 0.0, col);
                }
                if t.notes.is_empty() {
                    p.text(
                        lane.left_center() + vec2(8.0, 0.0),
                        Align2::LEFT_CENTER,
                        "instrument track - double-click to write notes",
                        FontId::proportional(crate::theme::text::SMALL),
                        crate::theme::TEXT_MUTED,
                    );
                }
            } else {
                for (ci, c) in t.clips.iter().enumerate() {
                    let secs = self.clip_secs(c);
                    let (xa, xb) = (b2x(c.t, &self.arr), b2x(c.t + secs / spb, &self.arr));
                    if xb < lanes.left() || xa > lanes.right() {
                        continue;
                    }
                    let cr = Rect::from_min_max(pos2(xa, y0 + 2.0), pos2(xb.max(xa + 3.0), y0 + self.arr.lane_h - 3.0));
                    let sel = self.arr.sel == Some((ti, ci));
                    let cc = crate::sfx::ui::sound_color(c.sound);
                    p.rect_filled(cr, 3.0, cc.gamma_multiply(if sel { 0.45 } else { 0.25 }));
                    p.rect_stroke(
                        cr,
                        3.0,
                        egui::Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { ACCENT } else { cc }),
                        egui::StrokeKind::Inside,
                    );
                    if let Some((pk, rate, _)) = self.arr.peaks(c.sound) {
                        let mid = cr.center().y + 6.0;
                        let h = (cr.height() - 16.0) * 0.5;
                        let x0 = cr.left().max(lanes.left()) as i32;
                        let x1 = cr.right().min(lanes.right()) as i32;
                        for x in x0..x1 {
                            let tb = x2b(x as f32, &self.arr) - c.t;
                            let tb2 = x2b(x as f32 + 1.0, &self.arr) - c.t;
                            let (s0, s1) = (
                                ((c.off + tb * spb) * rate) as usize / PBLK,
                                (((c.off + tb2 * spb) * rate) as usize / PBLK).max(((c.off + tb * spb) * rate) as usize / PBLK + 1),
                            );
                            let (lo, hi) =
                                pk[s0.min(pk.len())..s1.min(pk.len())].iter().fold((0f32, 0f32), |(l, h), v| (l.min(v.0), h.max(v.1)));
                            let g = c.gain.min(2.0);
                            p.line_segment(
                                [pos2(x as f32 + 0.5, mid - hi * g * h), pos2(x as f32 + 0.5, mid - lo * g * h + 0.5)],
                                egui::Stroke::new(1.0, cc),
                            );
                        }
                    }
                    p.text(
                        cr.left_top() + vec2(4.0, 1.0),
                        Align2::LEFT_TOP,
                        &c.name,
                        FontId::proportional(crate::theme::text::SMALL),
                        crate::theme::TEXT,
                    );
                }
                if t.clips.is_empty() {
                    p.text(
                        lane.left_center() + vec2(8.0, 0.0),
                        Align2::LEFT_CENTER,
                        "audio track - drag sounds here, or press ● to record",
                        FontId::proportional(crate::theme::text::SMALL),
                        crate::theme::TEXT_MUTED,
                    );
                }
            }
        }
        let cx = b2x(self.roll.start, &self.arr);
        if cx >= lanes.left() {
            p.line_segment([pos2(cx, ruler.top()), pos2(cx, lanes.bottom())], egui::Stroke::new(1.0, DECORATION));
        }
        if self.playing() {
            let x = b2x((self.position() as f32) / spb, &self.arr);
            if x >= lanes.left() && x <= lanes.right() {
                p.line_segment([pos2(x, ruler.top()), pos2(x, lanes.bottom())], egui::Stroke::new(2.0, crate::theme::TEXT));
            }
            ui.ctx().request_repaint();
        }
        let mut del = None;
        let mut rec_click = None;
        for (ti, _t) in tracks.iter().enumerate() {
            let y0 = lanes.top() + ti as f32 * self.arr.lane_h - self.arr.sy;
            if y0 + self.arr.lane_h < lanes.top() || y0 > lanes.bottom() {
                continue;
            }
            let hr = Rect::from_min_size(pos2(rect.left(), y0), vec2(HEAD_W - 4.0, self.arr.lane_h - 2.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(hr.shrink(3.0)));
            child.spacing_mut().item_spacing = vec2(4.0, 3.0);
            child.spacing_mut().interact_size.y = 24.0;
            child.set_clip_rect(Rect::from_min_max(pos2(rect.left(), lanes.top()), pos2(lanes.left(), lanes.bottom())));
            child.painter().rect_filled(hr, 3.0, if ti == self.arr.track { crate::theme::SELECTED } else { crate::theme::DOCK });
            child.painter().rect_filled(Rect::from_min_size(hr.min, vec2(4.0, hr.height())), 0.0, roll::TRACK_COLORS[ti % 8]);
            child.painter().line_segment(
                [hr.left_top() + vec2(6.0, 0.5), hr.right_top() + vec2(-3.0, 0.5)],
                egui::Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 18)),
            );
            child.painter().line_segment(
                [hr.left_bottom() + vec2(6.0, -0.5), hr.right_bottom() + vec2(-3.0, -0.5)],
                egui::Stroke::new(1.0, crate::theme::a(crate::theme::BACKGROUND, 150)),
            );
            let insts: Vec<(String, String)> = self.d.instruments.iter().map(|i| (i.id.clone(), i.name.clone())).collect();
            let rec_on = self.arr.rec.as_ref().is_some_and(|r| r.1 == ti);
            let song = &mut self.d.songs[si];
            let tm = &mut song.roll.as_mut().unwrap().tracks[ti];
            child.horizontal(|ui| {
                ui.add_space(4.0);
                let mut field = crate::theme::kit::TextEdit::singleline(&mut tm.name).desired_width(78.0);
                if self.arr.track == ti {
                    field = field.id(egui::Id::unique("music_track_name"));
                }
                let te = ui.add(field);
                if te.lost_focus() {
                    commit = true;
                }
                mute_solo(ui, &mut tm.mix, &mut commit);
                if crate::theme::icon_btn(ui, "close", "").on_hover_text("delete track").clicked() {
                    del = Some(ti);
                }
            });
            child.horizontal(|ui| {
                ui.add_space(4.0);
                if tm.audio {
                    if ui
                        .add(
                            crate::theme::kit::Button::new(egui::RichText::new(if rec_on { "■ stop" } else { "● rec" }).color(if rec_on {
                                crate::theme::TEXT
                            } else {
                                DANGER
                            }))
                            .fill(if rec_on { DANGER } else { FIELD })
                            .small(),
                        )
                        .on_hover_text(
                            "Record from the Studio's microphone onto this track, starting at the cursor (plays the song while you record)",
                        )
                        .clicked()
                    {
                        rec_click = Some(ti);
                    }
                    let mut v = tm.mix.vol;
                    if ui.add(crate::theme::slider(&mut v, 0.0..=1.2).show_value(false)).on_hover_text("volume").changed() {
                        tm.mix.vol = v;
                        commit = true;
                    }
                } else {
                    let cur = insts.iter().find(|x| x.0 == tm.inst).map_or("?".to_string(), |x| x.1.clone());
                    let wide = (ui.available_width() - 10.0).max(90.0);
                    ui.spacing_mut().interact_size.x = wide;
                    crate::theme::kit::ComboBox::from_id_salt(("arr_inst", ti)).width(wide).truncate().selected_text(cur).show_ui(
                        ui,
                        |ui| {
                            for (id, nm) in &insts {
                                if crate::theme::kit::selectable_label(ui, &tm.inst == id, nm).clicked() {
                                    tm.inst = id.clone();
                                    commit = true;
                                }
                            }
                        },
                    );
                }
            });
            if crate::theme::kit::name(&child, child.interact(hr, egui::Id::unique(("arr_head", ti)), Sense::click()), "Track header")
                .clicked()
            {
                self.arr.track = ti;
                self.roll.track = ti;
            }
        }
        if let Some(ti) = rec_click {
            self.toggle_track_rec(si, ti);
        }
        if let Some(ti) = del {
            if let Some(r) = self.d.songs[si].roll.as_mut() {
                if r.tracks.len() > 1 {
                    r.tracks.remove(ti);
                    self.arr.sel = None;
                    self.arr.region = None;
                    self.arr.track = 0;
                    self.roll.track = 0;
                    commit = true;
                }
            }
        }
        if rresp.drag_started() {
            if let Some(pp) = rresp.interact_pointer_pos() {
                self.arr.drag = Some(ADrag::Loop { b0: snapv(x2b(pp.x, &self.arr), self.arr.snap.max(1.0)) });
            }
        }
        if rresp.dragged() {
            if let (Some(ADrag::Loop { b0 }), Some(pp)) = (&self.arr.drag, rresp.interact_pointer_pos()) {
                let b1 = snapv(x2b(pp.x, &self.arr), self.arr.snap.max(1.0));
                let r = self.d.songs[si].roll.as_mut().unwrap();
                r.loop_ = LoopRegion { on: true, start: b0.min(b1).max(0.0), end: b0.max(b1).max(b0.min(b1) + 1.0) };
            }
        }
        if rresp.drag_stopped() {
            self.arr.drag = None;
            self.loop_on = true;
            commit = true;
        }
        if rresp.clicked() {
            if let Some(pp) = rresp.interact_pointer_pos() {
                self.roll.start = snapv(x2b(pp.x, &self.arr), self.arr.snap).max(0.0);
                if self.playing() {
                    let s = self.roll.start as f64 * spb as f64;
                    self.play(Some(s), None);
                }
            }
        }
        rresp.on_hover_text("Click: move the cursor (Play starts here). Drag: set the loop region.");
        let snap = self.arr.snap;
        if resp.drag_started() {
            if let Some(pp) = resp.interact_pointer_pos() {
                match self.hit(si, lanes, pp) {
                    Hit::Clip(tr, ci, edge) => {
                        self.arr.sel = Some((tr, ci));
                        self.arr.track = tr;
                        self.arr.region = None;
                        let c = self.d.songs[si].roll.as_ref().unwrap().tracks[tr].clips[ci].clone();
                        self.arr.drag = Some(match edge {
                            1 => ADrag::TrimL { t0: c.t, off0: c.off, len0: if c.len > 0.0 { c.len } else { self.clip_secs(&c) } },
                            2 => ADrag::TrimR,
                            _ => ADrag::Move { grab: x2b(pp.x, &self.arr) - c.t },
                        });
                    }
                    Hit::Lane(tr, b) if !tracks[tr].audio => {
                        self.arr.drag = Some(ADrag::Region { tr, b0: snapv(b, snap.max(0.25)) });
                        self.arr.sel = None;
                        self.arr.track = tr;
                    }
                    _ => {
                        self.arr.sel = None;
                    }
                }
            }
        }
        if resp.dragged() {
            if let Some(pp) = resp.interact_pointer_pos() {
                let b = x2b(pp.x, &self.arr);
                match &self.arr.drag {
                    Some(ADrag::Move { grab }) => {
                        let grab = *grab;
                        if let Some((tr, ci)) = self.arr.sel {
                            let nt = snapv(b - grab, snap).max(0.0);
                            let over = ((pp.y - lanes.top() + self.arr.sy) / self.arr.lane_h).floor() as isize;
                            let r = self.d.songs[si].roll.as_mut().unwrap();
                            r.tracks[tr].clips[ci].t = nt;
                            if over >= 0 && (over as usize) < r.tracks.len() && over as usize != tr && r.tracks[over as usize].audio {
                                let c = r.tracks[tr].clips.remove(ci);
                                r.tracks[over as usize].clips.push(c);
                                let nci = r.tracks[over as usize].clips.len() - 1;
                                self.arr.sel = Some((over as usize, nci));
                                self.arr.track = over as usize;
                            }
                        }
                    }
                    Some(ADrag::TrimR) => {
                        if let Some((tr, ci)) = self.arr.sel {
                            let c = self.d.songs[si].roll.as_ref().unwrap().tracks[tr].clips[ci].clone();
                            let full = self.clip_secs(&AClip { len: 0.0, ..c.clone() });
                            let nl = ((snapv(b, snap) - c.t) * spb).clamp(0.05, full.max(0.05));
                            self.d.songs[si].roll.as_mut().unwrap().tracks[tr].clips[ci].len = nl;
                        }
                    }
                    Some(ADrag::TrimL { t0, off0, len0 }) => {
                        let (t0, off0, len0) = (*t0, *off0, *len0);
                        if let Some((tr, ci)) = self.arr.sel {
                            let d = (snapv(b, snap) - t0).max(-off0 / spb).min(len0 / spb - 0.05 / spb);
                            let c = &mut self.d.songs[si].roll.as_mut().unwrap().tracks[tr].clips[ci];
                            c.t = (t0 + d).max(0.0);
                            c.off = off0 + d * spb;
                            c.len = len0 - d * spb;
                        }
                    }
                    Some(ADrag::Region { tr, b0 }) => {
                        self.arr.region = Some((*tr, *b0, snapv(b, snap.max(0.25))));
                    }
                    _ => {}
                }
            }
        }
        if resp.drag_stopped() {
            if self.arr.drag.take().is_some_and(|d| !matches!(d, ADrag::Region { .. })) {
                commit = true;
            }
        }
        if resp.clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                match self.hit(si, lanes, pp) {
                    Hit::Clip(tr, ci, _) => {
                        self.arr.sel = Some((tr, ci));
                        self.arr.track = tr;
                        self.arr.region = None;
                    }
                    Hit::Lane(tr, b) => {
                        self.arr.sel = None;
                        self.arr.region = None;
                        self.arr.track = tr;
                        self.roll.track = tr;
                        self.roll.start = snapv(b, snap).max(0.0);
                    }
                    Hit::None => {
                        self.arr.sel = None;
                    }
                }
            }
        }
        if resp.double_clicked() {
            if let Some(pp) = resp.interact_pointer_pos() {
                match self.hit(si, lanes, pp) {
                    Hit::Lane(tr, _) if !tracks[tr].audio => {
                        self.roll.track = tr;
                        self.roll.sel.clear();
                        self.view = View::Song;
                    }
                    Hit::Clip(tr, ci, _) => {
                        let s = self.d.songs[si].roll.as_ref().unwrap().tracks[tr].clips[ci].sound;
                        crate::sfx::play::sound(s, 1.0, 0.0);
                    }
                    _ => {}
                }
            }
        }
        if let Some(id) = resp.dnd_release_payload::<u32>() {
            if let Some(pp) = ui.input(|i| i.pointer.hover_pos()) {
                let id = *id;
                let b = snapv(x2b(pp.x, &self.arr), snap).max(0.0);
                let over = ((pp.y - lanes.top() + self.arr.sy) / self.arr.lane_h).floor() as isize;
                let n = self.d.songs[si].roll.as_ref().unwrap().tracks.len();
                let tr = if over >= 0 && (over as usize) < n && self.d.songs[si].roll.as_ref().unwrap().tracks[over as usize].audio {
                    over as usize
                } else {
                    self.add_audio_track(si)
                };
                let name = bank::bank().get(id).map(|s| s.name.clone()).unwrap_or_default();
                let r = self.d.songs[si].roll.as_mut().unwrap();
                r.tracks[tr].clips.push(AClip { sound: id, t: b, off: 0.0, len: 0.0, gain: 1.0, name });
                let ci = r.tracks[tr].clips.len() - 1;
                self.arr.sel = Some((tr, ci));
                self.arr.track = tr;
                self.fit_bars(si);
                commit = true;
            }
        }
        if resp.dnd_hover_payload::<u32>().is_some() {
            p.rect_stroke(lanes, 0.0, egui::Stroke::new(2.0, ACCENT), egui::StrokeKind::Inside);
        }
        if !ui.ctx().egui_wants_keyboard_input() {
            if ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
                commit |= self.delete_sel(si);
            }
            if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::D)) {
                commit |= self.duplicate(si);
            }
            if ui.input(|i| i.key_pressed(egui::Key::S) && !i.modifiers.command) {
                commit |= self.split_sel(si);
            }
        }
        if let Some((r, ..)) = &self.arr.rec {
            ui.ctx().request_repaint();
            let _ = r;
        }
        commit
    }

    fn split_sel(&mut self, si: usize) -> bool {
        let Some((tr, ci)) = self.arr.sel else { return false };
        let spb = self.spb(si);
        let c = self.d.songs[si].roll.as_ref().unwrap().tracks[tr].clips[ci].clone();
        let secs = self.clip_secs(&c);
        let at = (self.roll.start - c.t) * spb;
        if at <= 0.02 || at >= secs - 0.02 {
            self.status = "Put the cursor inside the clip to split it".into();
            return false;
        }
        let r = self.d.songs[si].roll.as_mut().unwrap();
        let t = &mut r.tracks[tr];
        t.clips[ci].len = at;
        t.clips.push(AClip { t: self.roll.start, off: c.off + at, len: secs - at, ..c });
        true
    }
    fn duplicate(&mut self, si: usize) -> bool {
        let spb = self.spb(si);
        if let Some((tr, ci)) = self.arr.sel {
            let c = self.d.songs[si].roll.as_ref().unwrap().tracks[tr].clips[ci].clone();
            let d = self.clip_secs(&c) / spb;
            let snap = self.arr.snap;
            let nt = if snap > 0.0 { ((c.t + d) / snap).ceil() * snap } else { c.t + d };
            let t = &mut self.d.songs[si].roll.as_mut().unwrap().tracks[tr];
            t.clips.push(AClip { t: nt, ..c });
            self.arr.sel = Some((tr, t.clips.len() - 1));
            self.fit_bars(si);
            return true;
        }
        if let Some((tr, a, b)) = self.arr.region {
            let (a, b) = (a.min(b), a.max(b));
            if b - a < 0.01 {
                return false;
            }
            let len = b - a;
            let t = &mut self.d.songs[si].roll.as_mut().unwrap().tracks[tr];
            let copy: Vec<Note> = t.notes.iter().filter(|n| n.t >= a && n.t < b).map(|n| Note { t: n.t + len, ..*n }).collect();
            t.notes.retain(|n| !(n.t >= b && n.t < b + len));
            t.notes.extend(copy);
            self.arr.region = Some((tr, b, b + len));
            let r = self.d.songs[si].roll.as_mut().unwrap();
            let bpb = r.ts[0] as f32 * 4.0 / r.ts[1].max(1) as f32;
            let need = ((b + len) / bpb).ceil() as u32;
            if need > r.bars {
                r.bars = need;
            }
            return true;
        }
        false
    }
    fn delete_sel(&mut self, si: usize) -> bool {
        if let Some((tr, ci)) = self.arr.sel.take() {
            let t = &mut self.d.songs[si].roll.as_mut().unwrap().tracks[tr];
            if ci < t.clips.len() {
                t.clips.remove(ci);
                return true;
            }
        }
        if let Some((tr, a, b)) = self.arr.region.take() {
            let (a, b) = (a.min(b), a.max(b));
            self.d.songs[si].roll.as_mut().unwrap().tracks[tr].notes.retain(|n| !(n.t >= a && n.t < b));
            return true;
        }
        false
    }
    pub(super) fn toggle_track_rec(&mut self, si: usize, ti: usize) {
        if let Some((rec, tr, beat, seq0)) = self.arr.rec.take() {
            self.stop();
            let t0 = rec.take_t0_ns();
            let mut data = rec.stop();
            let rate = rec.rate as f32;
            drop(rec);
            let bpm = self.d.songs[si].bpm.max(1.0) as f64;
            let mut beat = beat;
            let mut note = String::new();
            let (q, apos, ans) = self.eng.as_ref().map_or((0, 0.0, 0), |e| e.shared.anchor());
            if let (Some(t0), true) = (t0, q > seq0) {
                let extra = crate::modules::audio::tabs::studio::mic_prefs().3 as f64 / 1000.0;
                let song_t = apos + (t0 as f64 - ans as f64) / 1e9 - extra;
                let want = beat as f64 * 60.0 / bpm;
                let lead = want - song_t;
                if lead > 0.0 {
                    let cut = ((lead * rate as f64) as usize).min(data.len());
                    data.drain(..cut);
                } else {
                    beat = (song_t * bpm / 60.0) as f32;
                }
                note = format!(" (latency compensated: {:.0} ms)", lead.abs() * 1000.0);
            }
            if data.len() < (rate * 0.1) as usize {
                self.status = "Recording too short".into();
                return;
            }
            let tr =
                if self.d.songs[si].roll.as_ref().unwrap().tracks.get(tr).is_some_and(|t| t.audio) { tr } else { self.add_audio_track(si) };
            let sname = self.d.songs[si].name.clone();
            let tname = self.d.songs[si].roll.as_ref().unwrap().tracks[tr].name.clone();
            let k = self.d.songs[si].roll.as_ref().unwrap().tracks[tr].clips.len() + 1;
            let name = format!("{tname} rec {k}");
            let id = bank::bank().add_take(&name, &crate::sfx::Pcm { data, rate }, "daw", &format!("DAW/{sname}/Recordings"));
            self.d.songs[si].roll.as_mut().unwrap().tracks[tr].clips.push(AClip {
                sound: id,
                t: beat,
                off: 0.0,
                len: 0.0,
                gain: 1.0,
                name,
            });
            self.fit_bars(si);
            self.commit();
            self.status = format!("Recording placed on the track{note}");
            return;
        }
        let (dev, chan, gain, _) = crate::modules::audio::tabs::studio::mic_prefs();
        match Recorder::open(dev.as_deref(), chan, gain, 0.0) {
            Ok(r) => {
                let beat = self.roll.start;
                let seq0 = self.eng.as_ref().map_or(0, |e| e.shared.anchor().0);
                r.start();
                self.play(None, None);
                self.arr.rec = Some((r, ti, beat, seq0));
                self.arr.track = ti;
                self.status = "Recording - press ■ on the track to stop".into();
            }
            Err(e) => self.status = format!("Could not open the microphone: {e}"),
        }
    }

    pub(super) fn mixer_view(&mut self, ui: &mut egui::Ui) {
        let Some(si) = self.song_idx() else {
            self.song_view(ui);
            return;
        };
        let mut commit = false;
        fn strip(ui: &mut egui::Ui, i: usize, name: &str, kind: &str, mix: &mut Mix, commit: &mut bool) {
            egui::Frame::new().fill(crate::theme::DOCK).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
                ui.set_width(196.0);
                ui.set_max_width(196.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().slider_width = 150.0;
                    ui.horizontal(|ui| {
                        let (rc, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                        ui.painter().rect_filled(rc, 2.0, roll::TRACK_COLORS[i % 8]);
                        ui.add(egui::Label::new(egui::RichText::new(name).strong()).truncate());
                    });
                    ui.weak(kind);
                    let r = ui.add(crate::theme::slider(&mut mix.vol, 0.0..=1.2).vertical().show_value(false));
                    if r.drag_stopped() || r.changed() {
                        *commit |= r.drag_stopped();
                    }
                    ui.monospace(format!("{:+.1} dB", crate::sfx::fx::a2db(mix.vol)));
                    ui.horizontal(|ui| mute_solo(ui, mix, commit));
                    ui.spacing_mut().slider_width = 64.0;
                    mix_sliders(ui, mix, commit);
                });
            });
        }
        egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let song = &mut self.d.songs[si];
                if let Some(t) = song.tr.as_mut().filter(|_| song.mode == Mode::Tracker) {
                    for (i, c) in t.chan.iter_mut().enumerate() {
                        strip(ui, i, &format!("Channel {}", i + 1), "tracker channel", c, &mut commit);
                    }
                } else if let Some(r) = song.roll.as_mut() {
                    for (i, t) in r.tracks.iter_mut().enumerate() {
                        strip(ui, i, &t.name.clone(), if t.audio { "audio track" } else { "instrument track" }, &mut t.mix, &mut commit);
                    }
                }
                egui::Frame::new().fill(crate::theme::SELECTED).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
                    ui.set_width(210.0);
                    ui.set_max_width(210.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().slider_width = 150.0;
                        ui.strong("Master");
                        let m = &mut song.master;
                        let mut f = Flags::default();
                        let r = ui.add(crate::theme::slider(&mut m.vol, 0.0..=1.0).vertical().show_value(false));
                        if r.drag_stopped() {
                            f.commit = true;
                        }
                        ui.spacing_mut().slider_width = 70.0;
                        if crate::forge_ui::toggle(ui, &mut m.reverb.on, "Reverb", "") {
                            f.commit = true;
                        }
                        slider_row(ui, "amount", &mut m.reverb.mix, 0.0..=1.0, &mut f);
                        if crate::forge_ui::toggle(ui, &mut m.delay.on, "Delay", "") {
                            f.commit = true;
                        }
                        slider_row(ui, "time", &mut m.delay.time, 0.05..=1.0, &mut f);
                        slider_row(ui, "feedback", &mut m.delay.fb, 0.0..=0.9, &mut f);
                        commit |= f.commit;
                    });
                });
            });
        });
        if commit {
            self.commit();
        }
    }
}
