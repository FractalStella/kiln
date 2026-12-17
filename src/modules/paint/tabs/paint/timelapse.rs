//! Timelapse (QA-0205): while recording is on for a canvas, every change that settles (the same moment the canvas is
//! published to the other modules) adds one small frame of the whole picture. The frames are replayed in the Game preview dock
//! and exported as MP4 (with ffmpeg), GIF or APNG through the shared encoder (`texgen::animenc`). Recording is per
//! canvas and off until turned on; the frames are saved with the project.

use super::*;
use crate::texgen::animenc::{self, Format};

/// The replay picture is never drawn wider than this in the dock.
const REPLAY_SIDE: f32 = 360.0;
/// A frame's longest side. Small canvases (pixel art) are scaled up by a whole number so their pixels stay sharp.
pub const MAX_SIDE: u32 = 512;
/// Past this many frames every other frame is dropped, so a long painting keeps a bounded recording (memory and
/// project size) and still covers the whole session.
pub const MAX_FRAMES: usize = 600;
pub const FPS: f32 = 30.0;
/// The finished picture is held this long at the end of an export.
pub const HOLD_SECS: f32 = 2.0;
/// Frames in a Short export.
pub const SHORT_FRAMES: usize = 300;
/// The export formats offered, in menu order.
pub const FORMATS: [Format; 3] = [Format::Mp4, Format::Gif, Format::Apng];

/// A recording needs at least two frames (the one taken when it starts, then a change) before it can be replayed or exported.
pub const MIN_FRAMES: usize = 2;

/// One canvas's recording. `frames` are PNG files of `w` x `h`; `seen` is the canvas revision last captured.
#[derive(Default)]
pub struct Rec {
    pub on: bool,
    pub w: u32,
    pub h: u32,
    pub frames: Vec<Vec<u8>>,
    pub seen: Option<u32>,
    /// Changes per frame (0 counts as 1): doubled each time the frames are thinned, so the old and the new part of
    /// a long recording stay evenly spaced and play at one speed (B10).
    pub every: u32,
    /// Changes since the last frame taken.
    pub skipped: u32,
    /// A frame being shrunk and encoded on a worker thread (B10).
    making: Option<std::thread::JoinHandle<Option<Vec<u8>>>>,
}

#[derive(Serialize, Deserialize)]
struct Meta {
    on: bool,
    w: u32,
    h: u32,
    #[serde(default)]
    every: u32,
}

/// What the Replay window shows.
pub struct Replay {
    pub id: u32,
    pub at: f32,
    pub playing: bool,
    pub tex: Option<(usize, egui::TextureHandle)>,
}

/// The frame size for a `cw` x `ch` canvas: at most `MAX_SIDE` on the long side, scaled up by a whole number when small.
pub fn frame_size(cw: u32, ch: u32) -> (u32, u32) {
    let (cw, ch) = (cw.max(1), ch.max(1));
    let long = cw.max(ch);
    if long <= MAX_SIDE {
        let k = MAX_SIDE / long;
        return (cw * k, ch * k);
    }
    let s = MAX_SIDE as f32 / long as f32;
    (((cw as f32 * s).round() as u32).max(1), ((ch as f32 * s).round() as u32).max(1))
}

/// The picture fitted into `fw` x `fh`, centred, keeping its shape; the rest is clear. Enlarging repeats pixels,
/// shrinking averages them (weighted by alpha, so clear pixels do not darken edges).
pub fn fit(cw: u32, ch: u32, rgba: &[u8], fw: u32, fh: u32) -> Vec<u8> {
    let (cw, ch, fw, fh) = (cw.max(1) as usize, ch.max(1) as usize, fw.max(1) as usize, fh.max(1) as usize);
    let mut out = vec![0u8; fw * fh * 4];
    let s = (fw as f32 / cw as f32).min(fh as f32 / ch as f32);
    let dw = ((cw as f32 * s).round() as usize).clamp(1, fw);
    let dh = ((ch as f32 * s).round() as usize).clamp(1, fh);
    let (ox, oy) = ((fw - dw) / 2, (fh - dh) / 2);
    let px = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * cw + x) * 4;
        rgba.get(i..i + 4).map_or([0; 4], |p| [p[0], p[1], p[2], p[3]])
    };
    for y in 0..dh {
        let (y0, y1) = (y * ch / dh, ((y + 1) * ch / dh).max(y * ch / dh + 1).min(ch));
        for x in 0..dw {
            let (x0, x1) = (x * cw / dw, ((x + 1) * cw / dw).max(x * cw / dw + 1).min(cw));
            let c = if x1 - x0 == 1 && y1 - y0 == 1 {
                px(x0, y0)
            } else {
                let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
                for sy in y0..y1 {
                    for sx in x0..x1 {
                        let p = px(sx, sy);
                        let pa = p[3] as u64;
                        r += p[0] as u64 * pa;
                        g += p[1] as u64 * pa;
                        b += p[2] as u64 * pa;
                        a += pa;
                        n += 1;
                    }
                }
                if a == 0 { [0; 4] } else { [(r / a) as u8, (g / a) as u8, (b / a) as u8, (a / n.max(1)) as u8] }
            };
            let o = ((oy + y) * fw + ox + x) * 4;
            out[o..o + 4].copy_from_slice(&c);
        }
    }
    out
}

/// Drops every other frame, always keeping the first and the last.
pub fn thin<T>(frames: &mut Vec<T>) {
    let n = frames.len();
    if n < 3 {
        return;
    }
    let mut k = 0;
    frames.retain(|_| {
        let keep = k % 2 == 0 || k == n - 1;
        k += 1;
        keep
    });
}

/// `want` frame indices spread evenly over `n` frames, first and last included; all of them when there are fewer.
pub fn pick(n: usize, want: usize) -> Vec<usize> {
    if n <= want || want < 2 {
        return (0..n).collect();
    }
    (0..want).map(|i| i * (n - 1) / (want - 1)).collect()
}

/// Seconds an export of `n` frames lasts, the held end included.
pub fn length_secs(n: usize, short: bool) -> f32 {
    if n == 0 {
        return 0.0;
    }
    let shown = if short { n.min(SHORT_FRAMES) } else { n };
    shown as f32 / FPS + HOLD_SECS
}

impl Rec {
    /// Adds a frame unless it is the same as the last one. Returns whether it was added.
    pub fn push(&mut self, png: Vec<u8>) -> bool {
        if self.frames.last() == Some(&png) {
            return false;
        }
        self.frames.push(png);
        if self.frames.len() > MAX_FRAMES {
            thin(&mut self.frames);
            self.every = self.every.max(1) * 2;
        }
        true
    }
    /// Counts a settled change; true when it is one to take a frame of (every `every`-th).
    pub fn due(&mut self) -> bool {
        self.skipped += 1;
        if self.skipped < self.every.max(1) {
            return false;
        }
        self.skipped = 0;
        true
    }
    /// Sets the recording's size from the first frame's canvas.
    fn size_for(&mut self, cw: u32, ch: u32) {
        if self.frames.is_empty() || self.w == 0 || self.h == 0 {
            (self.w, self.h) = frame_size(cw, ch);
        }
    }
    /// Adds the picture as a frame; the first frame sets the recording's size.
    pub fn capture(&mut self, cw: u32, ch: u32, rgba: &[u8]) -> bool {
        self.size_for(cw, ch);
        frame_png(cw, ch, rgba, self.w, self.h).is_some_and(|png| self.push(png))
    }
    /// Takes the picture as a frame on a worker thread; `take_made` adds it once done.
    pub fn capture_later(&mut self, cw: u32, ch: u32, rgba: std::sync::Arc<Vec<u8>>) {
        self.size_for(cw, ch);
        let (w, h) = (self.w, self.h);
        self.making = Some(std::thread::spawn(move || frame_png(cw, ch, &rgba, w, h)));
    }
    /// Adds the frame the worker finished, if it did; false while one is still being made.
    pub fn take_made(&mut self) -> bool {
        if let Some(job) = self.making.take_if(|j| j.is_finished())
            && let Ok(Some(png)) = job.join()
        {
            self.push(png);
        }
        self.making.is_none()
    }
    pub fn clear(&mut self) {
        self.frames.clear();
        (self.w, self.h) = (0, 0);
        (self.every, self.skipped) = (1, 0);
        self.making = None;
    }
}

/// A frame of the `cw` x `ch` picture `rgba`: fitted into `w` x `h` and encoded as PNG.
pub fn frame_png(cw: u32, ch: u32, rgba: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    crate::imgfmt::png(w, h, &fit(cw, ch, rgba, w, h), image::ExtendedColorType::Rgba8).ok()
}

/// The recording as a clip at `FPS`: all frames or `SHORT_FRAMES` of them, then the last held for `HOLD_SECS`.
pub fn clip(frames: &[Vec<u8>], w: u32, h: u32, short: bool) -> anyhow::Result<animenc::Clip> {
    let want = if short { SHORT_FRAMES } else { frames.len() };
    let mut out = Vec::new();
    for i in pick(frames.len(), want) {
        let Some((fw, fh, px)) = crate::imgfmt::decode_rgba(&frames[i]) else { continue };
        out.push(if (fw, fh) == (w, h) { px } else { fit(fw, fh, &px, w, h) });
    }
    let Some(last) = out.last().cloned() else { anyhow::bail!("The recording has no frames") };
    out.extend(std::iter::repeat_n(last, (HOLD_SECS * FPS) as usize));
    Ok(animenc::Clip::fixed_fps(w, h, out, FPS))
}

impl Paint {
    /// Adds a frame to each recording canvas whose picture changed since its last frame.
    pub(super) fn timelapse_capture(&mut self, cx: &TabCtx) {
        for (id, rec) in self.timelapse.iter_mut().filter(|(_, r)| r.on) {
            // Shrinking and encoding a big canvas is a worker's job; a change made meanwhile is taken once it is done.
            if !rec.take_made() {
                continue;
            }
            let Some(t) = cx.shared.texture(*id) else { continue };
            if rec.seen == Some(t.rev) {
                continue;
            }
            rec.seen = Some(t.rev);
            if rec.due() {
                rec.capture_later(t.w, t.h, t.rgba.clone());
            }
        }
    }

    pub(super) fn timelapse_menu(&mut self, ui: &mut egui::Ui, d: &Doc, cx: &TabCtx) {
        use crate::theme::{DANGER, INFO, SUCCESS, TEXT_SECONDARY};
        let id = d.id;
        let on = self.timelapse.get(&id).is_some_and(|r| r.on);
        let n = self.timelapse.get(&id).map_or(0, |r| r.frames.len());
        let tip =
            if on { format!("Timelapse: recording this canvas ({n} frames)") } else { "Timelapse: record this canvas as you paint".into() };

        // The armed Clear goes back to safe when the menu was closed: this entry was not drawn last frame.
        let frame = ui.ctx().cumulative_frame_nr();
        let seen = egui::Id::unique("paint_timelapse_menu_seen");
        if ui.data(|m| m.get_temp::<u64>(seen)).is_none_or(|f| f + 1 < frame) {
            self.timelapse_clear_armed = false;
        }
        ui.data_mut(|m| m.insert_temp(seen, frame));
        crate::theme::sub_menu(ui, if on { "Timelapse (recording)" } else { "Timelapse" }, "record", |ui| {
            ui.set_min_width(200.0);
            let label = if on { "Stop recording" } else { "Record timelapse" };
            if crate::theme::menu_item_icon(ui, if on { "stop" } else { "record" }, DANGER, label)
                .on_hover_text("Adds a frame each time the picture changes")
                .clicked()
            {
                let rec = self.timelapse.entry(id).or_default();
                rec.on = !rec.on;
                // `seen` unset: the next frame's `timelapse_capture` takes the picture as recording starts.
                rec.seen = None;
                rec.skipped = rec.every;
                self.timelapse_clear_armed = false;
            }
            let secs = length_secs(n, false);
            ui.label(egui::RichText::new(format!("{n} frames · {secs:.0} s")).color(TEXT_SECONDARY));
            ui.separator();
            let has = n >= MIN_FRAMES;
            crate::theme::enabled_group(ui, has, "Nothing recorded on this canvas yet: paint something while recording", |ui| {
                if crate::theme::menu_item_icon(ui, "play", SUCCESS, "Replay")
                    .on_hover_text("Play the recording in the Timelapse tab of the Game preview dock")
                    .clicked()
                {
                    self.replay = Some(Replay { id, at: 0.0, playing: true, tex: None });
                    self.show_panel("timelapse");
                    ui.close();
                }
                ui.horizontal(|ui| {
                    let short = self.timelapse_short;
                    if crate::theme::icon_text_button(ui, "loop", "Full", !short, &format!("Every frame: {:.0} s", length_secs(n, false)))
                        .clicked()
                    {
                        self.timelapse_short = false;
                    }
                    let tip = format!("At most {SHORT_FRAMES} frames spread over the whole recording: {:.0} s", length_secs(n, true));
                    if crate::theme::icon_text_button(ui, "step_frame", "Short", short, &tip).clicked() {
                        self.timelapse_short = true;
                    }
                });
                for f in FORMATS {
                    let ok = animenc::video_available(f);
                    let why = format!("{} needs ffmpeg with its encoder. {}", f.label(), crate::ffmpeg::install_hint());
                    let clicked = crate::theme::enabled_group(ui, ok, &why, |ui| {
                        crate::theme::menu_item_icon(ui, "export", INFO, &format!("Export {}…", f.label()))
                            .on_hover_text(format!("Save the timelapse as a {} file", f.label()))
                            .clicked()
                    })
                    .inner;
                    if clicked {
                        let name = cx.shared.texture(id).map_or("canvas".to_string(), |t| t.name.clone());
                        self.timelapse_export(id, &name, f);
                        ui.close();
                    }
                }
                ui.separator();
                let label = if self.timelapse_clear_armed { "Click again to clear" } else { "Clear recording" };
                if crate::theme::enabled_group(ui, n > 0, "Nothing recorded on this canvas yet", |ui| {
                    crate::theme::menu_item_icon(ui, "delete", DANGER, label)
                        .on_hover_text("Delete every frame of this canvas's recording")
                        .clicked()
                })
                .inner
                {
                    if self.timelapse_clear_armed {
                        if let Some(r) = self.timelapse.get_mut(&id) {
                            r.clear();
                            r.seen = None;
                        }
                        if self.replay.as_ref().is_some_and(|p| p.id == id) {
                            self.replay = None;
                        }
                        self.timelapse_clear_armed = false;
                    } else {
                        self.timelapse_clear_armed = true;
                    }
                }
            });
        })
        .on_hover_text(tip);
    }

    /// Encodes the recording after the file is chosen, off the interface thread.
    fn timelapse_export(&mut self, id: u32, name: &str, f: Format) {
        let Some(rec) = self.timelapse.get(&id) else { return };
        let (frames, w, h, short) = (rec.frames.clone(), rec.w, rec.h, self.timelapse_short);
        let file = format!("{name}_timelapse.{}", f.ext());
        let (label, ext) = (f.label(), f.ext());
        crate::ui::files::save(
            move || crate::ui::files::Dialog::new().add_filter(label, &[ext]).set_file_name(&file),
            move |p| {
                let c = clip(&frames, w, h, short)?;
                let go = animenc::GifOpts::default();
                let vo = animenc::VideoOpts { quality: 2, bg: [255, 255, 255] };
                let bytes = animenc::encode_with(f, &c, &go, &vo)?;
                std::fs::write(p, bytes).map_err(|e| anyhow::anyhow!("Could not write {}: {e}", p.display()))?;
                Ok(format!("Saved {}", p.display()))
            },
        );
    }

    /// The Timelapse tab of the Game preview dock: the recording played at `FPS`, with play/pause and a frame slider.
    pub(super) fn timelapse_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let Some(mut rp) = self.replay.take() else {
            super::docks::dock_hint(ui, "Nothing is playing. Pick Replay in the Timelapse menu.");
            return;
        };
        let Some(rec) = self.timelapse.get(&rp.id).filter(|r| !r.frames.is_empty()) else { return };
        let n = rec.frames.len();
        if rp.playing {
            rp.at += ctx.input(|i| i.stable_dt).min(0.1) * FPS;
            if rp.at >= (n - 1) as f32 {
                rp.at = (n - 1) as f32;
                rp.playing = false;
            }
            ctx.request_repaint();
        }
        let k = (rp.at as usize).min(n - 1);
        if rp.tex.as_ref().is_none_or(|(i, _)| *i != k)
            && let Some((w, h, px)) = crate::imgfmt::decode_rgba(&rec.frames[k])
        {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
            rp.tex = Some((k, ctx.load_texture("paint_timelapse_replay", img, egui::TextureOptions::NEAREST)));
        }
        let (fw, fh) = (rec.w.max(1) as f32, rec.h.max(1) as f32);
        let mut close = false;
        super::docks::dock_form(ui, |ui| {
            let side = ui.available_width().min(REPLAY_SIDE);
            let s = (side / fw).min(side / fh);
            let (r, _) = ui.allocate_exact_size(vec2(fw * s, fh * s), Sense::hover());
            crate::ui::canvas2d::checker(ui.painter(), r, 12.0);
            if let Some((_, t)) = &rp.tex {
                ui.painter().image(t.id(), r, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
            }
            ui.horizontal(|ui| {
                let (icon, tint, title) =
                    if rp.playing { ("pause", crate::theme::WARNING, "Pause") } else { ("play", crate::theme::SUCCESS, "Play") };
                if crate::theme::tinted_icon_button(ui, icon, tint, title, "").clicked() {
                    if !rp.playing && k + 1 >= n {
                        rp.at = 0.0;
                    }
                    rp.playing = !rp.playing;
                }
                let (mut f, of) = ((k + 1) as f32, format!(" / {n}"));
                let moved = ui.add(
                    crate::theme::BarSlider::new(&mut f, 1.0..=n.max(2) as f32, "Frame").icon("animate", crate::theme::GROUP_5).suffix(&of),
                );
                if moved.changed() {
                    rp.at = (f.round().max(1.0) - 1.0).min((n - 1) as f32);
                    rp.playing = false;
                }
            });
            close = crate::theme::quiet_button(ui, "Close", "Stop the replay").clicked();
        });
        if !close {
            self.replay = Some(rp);
        }
    }

    /// The recordings as project files: `timelapse/<canvas>.json` and its frames `timelapse/<canvas>_<k>.png`.
    pub(super) fn timelapse_files(&self) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        for (id, r) in &self.timelapse {
            if !r.on && r.frames.is_empty() {
                continue;
            }
            let meta = Meta { on: r.on, w: r.w, h: r.h, every: r.every };
            out.push((format!("timelapse/{id}.json"), serde_json::to_vec(&meta).unwrap_or_default()));
            for (k, f) in r.frames.iter().enumerate() {
                out.push((format!("timelapse/{id}_{k}.png"), f.clone()));
            }
        }
        out
    }

    pub(super) fn load_timelapse(&mut self, e: &HashMap<String, Vec<u8>>) {
        self.timelapse.clear();
        self.replay = None;
        for (name, bytes) in e {
            let Some(id) = name.strip_prefix("timelapse/").and_then(|n| n.strip_suffix(".json")).and_then(|n| n.parse::<u32>().ok()) else {
                continue;
            };
            let Some(m) = crate::project::parse::<Meta>(bytes) else { continue };
            let frames: Vec<Vec<u8>> = (0..).map_while(|k| e.get(&format!("timelapse/{id}_{k}.png")).cloned()).collect();
            self.timelapse.insert(id, Rec { on: m.on, w: m.w, h: m.h, frames, every: m.every, ..Default::default() });
        }
    }

    /// What the unsaved check counts of the recordings.
    pub(super) fn timelapse_revision(&self, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        let mut ids: Vec<_> =
            self.timelapse.iter().map(|(id, r)| (*id, r.on, r.w, r.h, r.frames.len(), r.frames.last().map(Vec::len))).collect();
        ids.sort();
        ids.hash(h);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/timelapse/tests.rs"]
mod tests;
