//! Timelapse (QA-0205): while recording is on for a canvas, every change that settles (the same moment the canvas is
//! published to the other modules) adds one small frame of the whole picture. The Timelapse window records and replays them
//! and exports them as MP4 (with ffmpeg), GIF or APNG through the shared encoder (`texgen::animenc`). Recording is per
//! canvas and off until turned on; the frames are saved with the project.

use super::*;
use crate::texgen::animenc::{self, Format};
use rayon::prelude::*;

/// The replay picture is never drawn wider than this in the window.
const REPLAY_SIDE: f32 = 420.0;
/// The height the window's other rows need: on a low screen the picture gives way to them, down to `REPLAY_LEAST`.
const REPLAY_ROOM: f32 = 420.0;
const REPLAY_LEAST: f32 = 160.0;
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
const NOTHING_RECORDED: &str = "Nothing recorded on this canvas yet: paint something while recording";

/// One canvas's recording. `frames` are PNG files of `w` x `h`; `seen` is the canvas revision last captured.
#[derive(Default)]
pub struct Rec {
    pub on: bool,
    /// Turned on by "Record every new canvas", not by hand: it alone does not keep an undrawn blank canvas.
    pub auto: bool,
    pub w: u32,
    pub h: u32,
    pub frames: Vec<Arc<Vec<u8>>>,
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
    #[serde(default)]
    auto: bool,
}

/// What the replay shows.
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
    if rgba.len() < cw * ch * 4 {
        return out;
    }
    let s = (fw as f32 / cw as f32).min(fh as f32 / ch as f32);
    let dw = ((cw as f32 * s).round() as usize).clamp(1, fw);
    let dh = ((ch as f32 * s).round() as usize).clamp(1, fh);
    let (ox, oy) = ((fw - dw) / 2, (fh - dh) / 2);
    let px = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * cw + x) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    };
    // Rows in parallel: a big canvas is millions of pixels for every frame.
    out.par_chunks_mut(fw * 4).skip(oy).take(dh).enumerate().for_each(|(y, row)| {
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
            let o = (ox + x) * 4;
            row[o..o + 4].copy_from_slice(&c);
        }
    });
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
        let png = Arc::new(png);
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
    /// Takes the picture as a frame on a worker thread; `take_made` adds it once done.
    pub fn capture_later(&mut self, cw: u32, ch: u32, rgba: std::sync::Arc<Vec<u8>>) {
        self.size_for(cw, ch);
        let (w, h) = (self.w, self.h);
        self.making = Some(std::thread::spawn(move || crate::ui::background::aside(|| frame_png(cw, ch, &rgba, w, h))));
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
pub fn clip(frames: &[Arc<Vec<u8>>], w: u32, h: u32, short: bool) -> anyhow::Result<animenc::Clip> {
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
    /// Whether the canvas `id` is being recorded: its tab, board name tab, list row and the status bar mark it.
    pub(super) fn recording(&self, id: u32) -> bool {
        self.lapse.timelapse.get(&id).is_some_and(|r| r.on)
    }

    /// The status bar's word on the current canvas's recording; a click opens the Timelapse window.
    pub(super) fn timelapse_status(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.canvases.cur else { return };
        let (ink, text, tip) = if self.recording(id) {
            (crate::theme::DANGER, "Timelapse on", "This canvas is being recorded. Click for the Timelapse window")
        } else {
            (crate::theme::TEXT_MUTED, "Timelapse off", "This canvas is not being recorded. Click for the Timelapse window")
        };
        let r = crate::theme::status_item(ui, "record", ink, text);
        let click = ui.interact(r.rect, r.id.with("open"), Sense::click());
        if crate::theme::kit::name(ui, click, text).on_hover_text(tip).clicked() {
            self.open_timelapse();
        }
    }

    /// Starts recording a canvas just made, when every new canvas is to be recorded.
    pub(super) fn timelapse_new(&mut self, id: u32) {
        if self.opts.record_new {
            self.lapse.timelapse.insert(id, Rec { on: true, auto: true, ..Default::default() });
        }
    }

    /// Adds a frame to each recording canvas whose picture changed since its last frame.
    pub(super) fn timelapse_capture(&mut self, cx: &TabCtx) {
        for (id, rec) in &mut self.lapse.timelapse {
            // Shrinking and encoding a big canvas is a worker's job; a change made meanwhile is taken once it is done.
            // A frame still being made when the recording stops belongs to it all the same.
            if !rec.take_made() || !rec.on {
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

    /// Opens the Timelapse window, with Clear back to safe.
    pub(super) fn open_timelapse(&mut self) {
        self.lapse.timelapse_clear_armed = None;
        self.dialog = Some(Dialog::Timelapse);
    }

    /// The Timelapse window: record the canvas, play the recording, export it.
    pub(super) fn timelapse_window(&mut self, ui: &mut egui::Ui, id: u32, cx: &TabCtx) {
        self.timelapse_which(ui, id, cx);
        self.timelapse_record(ui, id);
        self.timelapse_player(ui, id);
        self.timelapse_exports(ui, id, cx);
    }

    /// The canvas the window is about, and the others being recorded, each a click away.
    fn timelapse_which(&mut self, ui: &mut egui::Ui, id: u32, cx: &TabCtx) {
        let name = |id: u32| cx.shared.texture(id).map(|t| t.name.clone());
        let state = if self.recording(id) { "Recording" } else { "Not recording" };
        ui.label(egui::RichText::new(format!("{state}: {}", name(id).unwrap_or_default())).strong());
        let mut others: Vec<(u32, String)> = self
            .lapse
            .timelapse
            .iter()
            .filter(|(other, r)| r.on && **other != id)
            .filter_map(|(other, _)| Some((*other, name(*other)?)))
            .collect();
        others.sort();
        if others.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Also recording").color(crate::theme::TEXT_SECONDARY));
            for (other, name) in others {
                if crate::theme::btn_icon(ui, "record", &name).on_hover_text("Open this canvas").clicked() {
                    self.open_tab(other);
                    self.select_tex(other);
                }
            }
        });
    }

    fn timelapse_record(&mut self, ui: &mut egui::Ui, id: u32) {
        let (on, n) = self.lapse.timelapse.get(&id).map_or((false, 0), |r| (r.on, r.frames.len()));
        ui.horizontal_wrapped(|ui| {
            let (icon, label) = if on { ("stop", "Stop recording") } else { ("record", "Record timelapse") };
            if crate::theme::btn_icon(ui, icon, label).on_hover_text("Adds a frame each time the picture changes").clicked() {
                let rec = self.lapse.timelapse.entry(id).or_default();
                rec.on = !rec.on;
                rec.auto = false;
                // `seen` unset: the next frame's `timelapse_capture` takes the picture as recording starts.
                rec.seen = None;
                rec.skipped = rec.every;
                self.lapse.timelapse_clear_armed = None;
            }
            let label = if self.lapse.timelapse_clear_armed == Some(id) { "Click again to clear" } else { "Clear recording" };
            if crate::theme::enabled_group(ui, n > 0, "Nothing recorded on this canvas yet", |ui| {
                crate::theme::btn_icon(ui, "delete", label).on_hover_text("Delete every frame of this canvas's recording").clicked()
            })
            .inner
            {
                self.timelapse_clear(id);
            }
        });
        crate::theme::kit::switch(ui, &mut self.opts.record_new, "Record every new canvas", "")
            .on_hover_text("Every canvas Paint makes in this project from now on starts recording (off by default)");
        let secs = length_secs(n, false);
        ui.label(egui::RichText::new(crate::util::text::pl(format!("{n} frame(s) · {secs:.0} s"))).color(crate::theme::TEXT_SECONDARY));
    }

    /// The first click arms it, the second clears.
    fn timelapse_clear(&mut self, id: u32) {
        if self.lapse.timelapse_clear_armed.replace(id) != Some(id) {
            return;
        }
        if let Some(r) = self.lapse.timelapse.get_mut(&id) {
            r.clear();
            r.seen = None;
        }
        self.lapse.replay.take_if(|p| p.id == id);
        self.lapse.timelapse_clear_armed = None;
    }

    fn timelapse_exports(&mut self, ui: &mut egui::Ui, id: u32, cx: &TabCtx) {
        let n = self.lapse.timelapse.get(&id).map_or(0, |r| r.frames.len());
        crate::theme::section(ui, "Export");
        crate::theme::enabled_group(ui, n >= MIN_FRAMES, NOTHING_RECORDED, |ui| {
            let full = format!("Every frame: {:.0} s", length_secs(n, false));
            let short = crate::util::text::pl(format!(
                "At most {SHORT_FRAMES} frame(s) spread over the whole recording: {:.0} s",
                length_secs(n, true)
            ));
            crate::theme::segmented(ui, &mut self.lapse.timelapse_short, &[(false, "Full", &full), (true, "Short", &short)]);
            ui.horizontal_wrapped(|ui| {
                for f in FORMATS {
                    let ok = animenc::video_available(f);
                    let why = format!("{} needs ffmpeg with its encoder. {}", f.label(), crate::ffmpeg::install_hint());
                    let tip = format!("Save the timelapse as a {} file", f.label());
                    let clicked = crate::theme::enabled_group(ui, ok, &why, |ui| {
                        crate::theme::btn_icon(ui, "export", &format!("{}…", f.label())).on_hover_text(tip).clicked()
                    });
                    if clicked.inner {
                        let name = cx.shared.texture(id).map_or("canvas".to_string(), |t| t.name.clone());
                        self.timelapse_export(id, &name, f);
                    }
                }
            });
        });
    }

    /// Encodes the recording after the file is chosen, off the interface thread.
    pub(super) fn timelapse_export(&mut self, id: u32, name: &str, f: Format) {
        let Some(rec) = self.lapse.timelapse.get(&id) else { return };
        let (frames, w, h, short) = (rec.frames.clone(), rec.w, rec.h, self.lapse.timelapse_short);
        let file = format!("{name}_timelapse.{}", f.ext());
        let (label, ext) = (f.label(), f.ext());
        crate::ui::files::save(
            move || crate::ui::files::Dialog::new().add_filter(label, &[ext]).set_file_name(&file),
            move |p| {
                let c = clip(&frames, w, h, short)?;
                let go = animenc::GifOpts::default();
                let vo = animenc::VideoOpts { quality: 2, bg: [255, 255, 255] };
                let bytes = animenc::encode_with(f, &c, &go, &vo)?;
                crate::util::files::save_file(p, bytes).map_err(|e| anyhow::anyhow!("Could not write {}: {e}", p.display()))?;
                Ok(format!("Saved {}", p.display()))
            },
        );
    }

    /// The recording played at `FPS` in a picture of fixed room: Replay until it was pressed, then play or pause and a slider.
    fn timelapse_player(&mut self, ui: &mut egui::Ui, id: u32) {
        let ctx = ui.ctx().clone();
        self.lapse.replay.take_if(|r| r.id != id);
        let recorded = self.lapse.timelapse.get(&id).filter(|r| r.frames.len() >= MIN_FRAMES);
        let mut replay = self.lapse.replay.take().filter(|_| recorded.is_some());
        // The picture's room is always there, so the window neither grows nor cuts anything off when a replay starts.
        let side = ui.available_width().min(REPLAY_SIDE).min(ctx.content_rect().height() - REPLAY_ROOM).max(REPLAY_LEAST);
        let (area, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        let (Some(rp), Some(rec)) = (replay.as_mut(), recorded) else {
            crate::ui::canvas2d::checker(ui.painter(), area, 12.0);
            if crate::theme::enabled_group(ui, recorded.is_some(), NOTHING_RECORDED, |ui| crate::theme::btn_icon(ui, "play", "Replay"))
                .inner
                .clicked()
            {
                self.lapse.replay = Some(Replay { id, at: 0.0, playing: true, tex: None });
            }
            return;
        };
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
        let s = (side / fw).min(side / fh);
        let r = ERect::from_center_size(area.center(), vec2(fw * s, fh * s));
        crate::ui::canvas2d::checker(ui.painter(), r, 12.0);
        if let Some((_, t)) = &rp.tex {
            ui.painter().image(t.id(), r, ERect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
        }
        let mut close = false;
        ui.horizontal(|ui| {
            let (icon, title) = if rp.playing { ("pause", "Pause") } else { ("play", "Play") };
            if crate::theme::icon_btn(ui, icon, title).clicked() {
                if !rp.playing && k + 1 >= n {
                    rp.at = 0.0;
                }
                rp.playing = !rp.playing;
            }
            close = crate::theme::icon_btn(ui, "close", "Close: stop the replay").clicked();
            let (mut f, of) = ((k + 1) as f32, format!(" / {n}"));
            let moved = ui.add(
                crate::theme::BarSlider::new(&mut f, 1.0..=n.max(2) as f32, "Frame").icon("animate", crate::theme::GROUP_5).suffix(&of),
            );
            if moved.changed() {
                rp.at = (f.round().max(1.0) - 1.0).min((n - 1) as f32);
                rp.playing = false;
            }
        });
        if !close {
            self.lapse.replay = replay;
        }
    }

    /// The recordings as project files: `timelapse/<canvas>.json` and its frames `timelapse/<canvas>_<k>.png`.
    pub(super) fn timelapse_files(&self) -> LaterEntries {
        let mut out = Vec::new();
        let deleted = self.canvases.trash.iter().filter(|(_, t)| !t.blank).filter_map(|(id, t)| Some((id, t.rec.as_ref()?)));
        for (id, r) in self.lapse.timelapse.iter().chain(deleted) {
            if !r.on && r.frames.is_empty() {
                continue;
            }
            let meta = Meta { on: r.on, w: r.w, h: r.h, every: r.every, auto: r.auto };
            out.push((format!("timelapse/{id}.json"), Arc::new(serde_json::to_vec(&meta).unwrap_or_default())));
            for (k, f) in r.frames.iter().enumerate() {
                out.push((format!("timelapse/{id}_{k}.png"), f.clone()));
            }
        }
        Box::new(move || out.into_iter().map(|(name, bytes)| (name, bytes.to_vec())).collect())
    }

    pub(super) fn load_timelapse(&mut self, e: &HashMap<String, Vec<u8>>) {
        self.lapse.timelapse.clear();
        self.lapse.replay = None;
        for (name, bytes) in e {
            let Some(id) = name.strip_prefix("timelapse/").and_then(|n| n.strip_suffix(".json")).and_then(|n| n.parse::<u32>().ok()) else {
                continue;
            };
            let Some(m) = crate::project::parse::<Meta>(bytes) else { continue };
            let frames = (0..).map_while(|k| e.get(&format!("timelapse/{id}_{k}.png")).cloned().map(Arc::new)).collect();
            self.lapse.timelapse.insert(id, Rec { on: m.on, w: m.w, h: m.h, frames, every: m.every, auto: m.auto, ..Default::default() });
        }
    }

    /// What the unsaved check counts of the recordings.
    pub(super) fn timelapse_revision(&self, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        let mut ids: Vec<_> = self
            .lapse
            .timelapse
            .iter()
            .map(|(id, r)| (*id, r.on, r.w, r.h, r.frames.len(), r.frames.last().map(|png| png.len())))
            .collect();
        ids.sort();
        ids.hash(h);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/timelapse/tests.rs"]
mod tests;
