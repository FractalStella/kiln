//! Cut: a video editor for trailers and cutscenes. A media bin, one video track, two audio tracks and titles; trim, split, fade,
//! volume; a still preview under the playhead; export to MP4. Decoding and encoding are done by the `ffmpeg` program.
use crate::{tabs::{fd, notify, Level, Tab, TabCtx}, theme};
use eframe::egui::{self, pos2, vec2, Color32, Rect};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::mpsc};

#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
pub struct Media { path: String, dur: f32, video: bool, audio: bool, still: bool }
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
pub struct Clip { media: usize, /** 0 video, 1 and 2 audio */ track: u8, start: f32, /** where in the source it begins */ off: f32, len: f32, vol: f32, fade: f32, mute: bool }
#[derive(Serialize, Deserialize, Clone, PartialEq, Default, Debug)] #[serde(default)]
pub struct Title { text: String, start: f32, len: f32, size: f32, /** 0 top .. 1 bottom */ y: f32 }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)] #[serde(default)]
pub struct Doc { media: Vec<Media>, clips: Vec<Clip>, titles: Vec<Title>, w: u32, h: u32, fps: u32 }
impl Default for Doc { fn default() -> Self { Doc { media: vec![], clips: vec![], titles: vec![], w: 1920, h: 1080, fps: 30 } } }
const SIZES: [(&str, u32, u32); 4] = [("1080p", 1920, 1080), ("720p", 1280, 720), ("4K", 3840, 2160), ("Vertical", 1080, 1920)];

impl Doc {
    fn end(&self) -> f32 { self.clips.iter().map(|c| c.start + c.len).chain(self.titles.iter().map(|t| t.start + t.len)).fold(0.0, f32::max) }
    /// Video clips in playing order with the time each really starts: a clip that overlaps the one before is pushed after it.
    fn video_order(&self) -> Vec<(usize, f32)> { let mut v: Vec<usize> = (0..self.clips.len()).filter(|i| self.clips[*i].track == 0).collect(); v.sort_by(|a, b| self.clips[*a].start.total_cmp(&self.clips[*b].start)); let mut t = 0.0f32; v.into_iter().map(|i| { let s = self.clips[i].start.max(t); t = s + self.clips[i].len; (i, s) }).collect() }
    /// The arguments for ffmpeg that render the timeline to `out`.
    pub fn ffmpeg_args(&self, out: &str) -> Result<Vec<String>, String> {
        let video = self.video_order(); if video.is_empty() { return Err("Put at least one clip on the video track first".into()); }
        let (w, h, fps) = (self.w, self.h, self.fps.max(1)); let mut args: Vec<String> = vec!["-y".into(), "-hide_banner".into(), "-loglevel".into(), "error".into()]; let mut filters: Vec<String> = vec![]; let (mut vcat, mut amix, mut t, mut gaps) = (String::new(), String::new(), 0.0f32, 0usize); let mut n_in = 0usize; let mut n_a = 0usize;
        let audio: Vec<(usize, f32)> = (0..self.clips.len()).filter(|i| self.clips[*i].track > 0).map(|i| (i, self.clips[i].start)).collect();
        for (i, start) in video.iter().chain(audio.iter()).copied() {
            let c = &self.clips[i]; let m = self.media.get(c.media).ok_or("A clip points at a file that is no longer in the bin")?; let k = n_in; n_in += 1;
            if m.still { args.extend(["-loop".into(), "1".into(), "-t".into(), format!("{:.3}", c.len), "-i".into(), m.path.clone()]); } else { args.extend(["-ss".into(), format!("{:.3}", c.off), "-t".into(), format!("{:.3}", c.len), "-i".into(), m.path.clone()]); }
            let fades = |kind: &str| if c.fade > 0.01 { format!(",{kind}=t=in:st=0:d={f:.3},{kind}=t=out:st={o:.3}:d={f:.3}", f = c.fade.min(c.len * 0.5), o = (c.len - c.fade.min(c.len * 0.5)).max(0.0)) } else { String::new() };
            if c.track == 0 {
                if start - t > 0.01 { filters.push(format!("color=c=black:s={w}x{h}:r={fps}:d={:.3},format=yuv420p[g{gaps}]", start - t)); vcat += &format!("[g{gaps}]"); gaps += 1; }
                filters.push(format!("[{k}:v]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={fps},format=yuv420p{}[v{k}]", fades("fade"))); vcat += &format!("[v{k}]"); t = start + c.len;
            }
            if m.audio && !c.mute { filters.push(format!("[{k}:a]volume={:.2}{},adelay={}:all=1[a{k}]", c.vol.max(0.0), fades("afade"), (start * 1000.0).round() as i64)); amix += &format!("[a{k}]"); n_a += 1; }
        }
        let mut last = "vc".to_string(); filters.push(format!("{vcat}concat=n={}:v=1:a=0[vc]", video.len() + gaps));
        for (k, ti) in self.titles.iter().enumerate().filter(|(_, t)| !t.text.trim().is_empty()) {
            let text = ti.text.replace('\\', "\\\\").replace('\'', "\u{2019}").replace(':', "\\:").replace('%', "\\%").replace('\n', " ");
            filters.push(format!("[{last}]drawtext=text='{text}':fontcolor=white:fontsize={:.0}:borderw=3:bordercolor=black@0.7:x=(w-text_w)/2:y=(h-text_h)*{:.3}:enable='between(t,{:.3},{:.3})'[t{k}]", ti.size * h as f32 / 1080.0, ti.y.clamp(0.0, 1.0), ti.start, ti.start + ti.len)); last = format!("t{k}");
        }
        if n_a > 0 { filters.push(format!("{amix}amix=inputs={n_a}:normalize=0:duration=longest[aout]")); }
        args.extend(["-filter_complex".into(), filters.join(";"), "-map".into(), format!("[{last}]")]);
        if n_a > 0 { args.extend(["-map".into(), "[aout]".into(), "-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()]); }
        args.extend(["-c:v".into(), "libx264".into(), "-crf".into(), "19".into(), "-pix_fmt".into(), "yuv420p".into(), "-movflags".into(), "+faststart".into(), "-t".into(), format!("{:.3}", t.max(self.end())), out.into()]);
        Ok(args)
    }
}
/// Ask ffprobe what a file holds.
fn probe(path: &std::path::Path) -> Result<Media, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase(); let p = path.display().to_string();
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") { return Ok(Media { path: p, dur: 5.0, video: true, audio: false, still: true }); }
    let o = crate::ffmpeg::command("ffprobe").args(["-v", "error", "-show_entries", "format=duration:stream=codec_type", "-of", "default=nw=1"]).arg(path).output().map_err(|_| "ffprobe was not found. Install ffmpeg to bring in video and audio".to_string())?;
    let s = String::from_utf8_lossy(&o.stdout); let dur = s.lines().find_map(|l| l.strip_prefix("duration=")).and_then(|d| d.trim().parse::<f32>().ok()).unwrap_or(0.0);
    let m = Media { path: p, dur, video: s.contains("codec_type=video"), audio: s.contains("codec_type=audio"), still: false }; if dur <= 0.0 || !(m.video || m.audio) { Err(format!("{} is not a video or audio file ffmpeg can read", path.display())) } else { Ok(m) }
}
#[derive(Clone, Copy, PartialEq)] enum Sel { None, Clip(usize), Title(usize) }

pub struct Cut { doc: Doc, seen: Doc, rev: u64, sel: Sel, head: f32, pps: f32, frame: Option<egui::TextureHandle>, frame_for: Option<(usize, i32)>, job: Option<(mpsc::Receiver<Option<Vec<u8>>>, (usize, i32))>, todo: Vec<&'static str> }
pub fn new() -> Box<dyn Tab> { Box::new(Cut::fresh()) }
fn name(m: &Media) -> String { std::path::Path::new(&m.path).file_name().map_or_else(|| m.path.clone(), |n| n.to_string_lossy().to_string()) }
fn clock(t: f32) -> String { format!("{}:{:05.2}", (t / 60.0) as u32, t % 60.0) }
impl Cut {
    fn fresh() -> Cut { Cut { doc: Doc::default(), seen: Doc::default(), rev: 0, sel: Sel::None, head: 0.0, pps: 60.0, frame: None, frame_for: None, job: None, todo: vec![] } }
    fn add_clip(&mut self, mi: usize) { let Some(m) = self.doc.media.get(mi) else { return }; let track = if m.video { 0 } else { 1 }; let start = self.doc.clips.iter().filter(|c| c.track == track).map(|c| c.start + c.len).fold(0.0, f32::max); self.doc.clips.push(Clip { media: mi, track, start, off: 0.0, len: m.dur, vol: 1.0, fade: 0.0, mute: false }); self.sel = Sel::Clip(self.doc.clips.len() - 1); }
    /// Cut the selected clip in two at the playhead.
    fn split(&mut self) { let Sel::Clip(i) = self.sel else { return }; let Some(c) = self.doc.clips.get(i).cloned() else { return }; let at = self.head - c.start; if at <= 0.05 || at >= c.len - 0.05 { return; } self.doc.clips[i].len = at; self.doc.clips.insert(i + 1, Clip { start: self.head, off: c.off + at, len: c.len - at, ..c }); self.sel = Sel::Clip(i + 1); }
    fn run(&mut self, what: &str) {
        match what {
            "import" => fd::pick_many("cut_media", || rfd::FileDialog::new().set_title("Add video, audio or pictures").add_filter("Media", &["mp4", "mov", "mkv", "webm", "avi", "wav", "mp3", "ogg", "flac", "m4a", "png", "jpg", "jpeg", "webp"])),
            "split" => self.split(),
            "delete" => { match self.sel { Sel::Clip(i) if i < self.doc.clips.len() => { self.doc.clips.remove(i); } Sel::Title(i) if i < self.doc.titles.len() => { self.doc.titles.remove(i); } _ => {} } self.sel = Sel::None; }
            "title" => { self.doc.titles.push(Title { text: "Title".into(), start: self.head, len: 3.0, size: 72.0, y: 0.82 }); self.sel = Sel::Title(self.doc.titles.len() - 1); }
            "pack" => { let order = self.doc.video_order(); let mut t = 0.0; for (i, _) in order { self.doc.clips[i].start = t; t += self.doc.clips[i].len; } }
            "export" => { let doc = self.doc.clone(); fd::save(|| rfd::FileDialog::new().set_title("Export video").add_filter("MP4 video", &["mp4"]).set_file_name("video.mp4"), move |path| {
                let args = doc.ffmpeg_args(&path.display().to_string())?; let o = crate::ffmpeg::command("ffmpeg").args(&args).output().map_err(|_| "ffmpeg was not found. Install it to export video".to_string())?;
                if o.status.success() { Ok(format!("Exported {}", path.display())) } else { let e = String::from_utf8_lossy(&o.stderr); Err(format!("ffmpeg could not make the video: {}", e.lines().rev().take(3).collect::<Vec<_>>().join(" | "))) } }); notify(Level::Info, "Exporting runs in the background once you pick a file; a message appears when it is done"); }
            _ => {}
        }
    }
    /// Fetch the picture under the playhead (one ffmpeg call at a time, in the background).
    fn preview(&mut self, ctx: &egui::Context) {
        if let Some((rx, key)) = &self.job { match rx.try_recv() { Ok(png) => { let key = *key; self.job = None; self.frame_for = Some(key); if let Some((w, h, px)) = png.and_then(|b| crate::project::decode_rgba(&b)) { let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px); match &mut self.frame { Some(t) => t.set(img, egui::TextureOptions::LINEAR), None => self.frame = Some(ctx.load_texture("cut_frame", img, egui::TextureOptions::LINEAR)) } } else { self.frame = None; } } Err(mpsc::TryRecvError::Empty) => { ctx.request_repaint_after(std::time::Duration::from_millis(60)); return; } Err(_) => self.job = None } }
        let Some((i, start)) = self.doc.video_order().into_iter().find(|(i, s)| self.head >= *s && self.head < *s + self.doc.clips[*i].len) else { if self.frame_for.is_some() { self.frame = None; self.frame_for = None; } return };
        let c = &self.doc.clips[i]; let Some(m) = self.doc.media.get(c.media).cloned() else { return }; let src = if m.still { 0.0 } else { c.off + self.head - start }; let key = (c.media, (src * 10.0) as i32); if self.frame_for == Some(key) { return; }
        let (tx, rx) = mpsc::channel(); let ctx2 = ctx.clone(); self.job = Some((rx, key));
        std::thread::spawn(move || { let o = crate::ffmpeg::command("ffmpeg").args(["-v", "error", "-ss", &format!("{src:.3}"), "-i", &m.path, "-frames:v", "1", "-vf", "scale=640:-2", "-f", "image2pipe", "-vcodec", "png", "-"]).output().ok().filter(|o| o.status.success()).map(|o| o.stdout); let _ = tx.send(o); ctx2.request_repaint(); });
    }
}
impl Tab for Cut {
    fn id(&self) -> &'static str { "cut" }
    fn title(&self) -> &'static str { "CUT" }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(paths) = fd::take_many("cut_media") { for p in paths { match probe(&p) { Ok(m) => { if !self.doc.media.contains(&m) { self.doc.media.push(m); } } Err(e) => notify(Level::Warn, e) } } }
        if ctx.memory(|m| m.focused().is_none()) { let (s, del) = ctx.input(|i| (i.key_pressed(egui::Key::S) && i.modifiers.is_none(), i.key_pressed(egui::Key::Delete))); if s { self.todo.push("split"); } if del { self.todo.push("delete"); } }
        self.preview(&ctx);
        egui::Panel::top("cut_top").frame(theme::bar_card()).show(ui, |ui| { ui.horizontal_wrapped(|ui| {
            if ui.button("Add media…").clicked() { self.todo.push("import"); } if ui.button("+ Title").on_hover_text("Text over the video, starting at the playhead").clicked() { self.todo.push("title"); }
            ui.separator(); if ui.button("Split").on_hover_text("S: cut the selected clip at the playhead").clicked() { self.todo.push("split"); } if ui.button("Delete").clicked() { self.todo.push("delete"); } if ui.button("Close gaps").on_hover_text("Move the video clips together so nothing black shows between them").clicked() { self.todo.push("pack"); }
            ui.separator(); egui::ComboBox::from_id_salt("cut_size").width(96.0).selected_text(SIZES.iter().find(|s| s.1 == self.doc.w && s.2 == self.doc.h).map_or("Custom", |s| s.0)).show_ui(ui, |ui| { for (n, w, h) in SIZES { if ui.selectable_label(self.doc.w == w && self.doc.h == h, format!("{n}  {w}x{h}")).clicked() { self.doc.w = w; self.doc.h = h; } } });
            egui::ComboBox::from_id_salt("cut_fps").width(70.0).selected_text(format!("{} fps", self.doc.fps)).show_ui(ui, |ui| { for f in [24, 30, 60] { ui.selectable_value(&mut self.doc.fps, f, format!("{f} fps")); } });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.add(egui::Button::new(egui::RichText::new("Export…").color(theme::INK0)).fill(theme::EMBER)).on_hover_text("MP4 (H.264 + AAC)").clicked() { self.todo.push("export"); } ui.label(egui::RichText::new(format!("{} / {}", clock(self.head), clock(self.doc.end()))).monospace().color(theme::BONE2)); });
        }); });
        egui::Panel::left("cut_bin").default_size(220.0).size_range(170.0..=360.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            ui.label(egui::RichText::new("Media").font(egui::FontId::new(13.0, theme::semibold())).color(theme::BONE));
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if self.doc.media.is_empty() { ui.label(egui::RichText::new("Add video, audio or pictures, then press + to put one on the timeline.").color(theme::BONE2)); }
                let mut add = None; for (i, m) in self.doc.media.iter().enumerate() { ui.horizontal(|ui| { if ui.small_button("+").on_hover_text("Put at the end of the timeline").clicked() { add = Some(i); } ui.vertical(|ui| { ui.label(name(m)); ui.label(egui::RichText::new(format!("{}  {}", if m.still { "picture".to_string() } else { clock(m.dur) }, match (m.video, m.audio) { (true, true) => "video + sound", (true, false) => "video", _ => "sound" })).small().color(theme::BONE3)); }); }); }
                if let Some(i) = add { self.add_clip(i); }
            });
        }));
        egui::Panel::right("cut_props").default_size(230.0).size_range(190.0..=340.0).frame(theme::card()).show(ui, |ui| theme::fixed_panel(ui, |ui| {
            fn num(ui: &mut egui::Ui, l: &str, v: &mut f32, lo: f32, hi: f32, sp: f32, suf: &str) { ui.horizontal(|ui| { ui.label(egui::RichText::new(l).color(theme::BONE2)); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(theme::drag_value(v).range(lo..=hi).speed(sp).suffix(suf).max_decimals(2)); }); }); }
            match self.sel {
                Sel::Clip(i) if i < self.doc.clips.len() => { let m = self.doc.media.get(self.doc.clips[i].media).cloned().unwrap_or_default(); let c = &mut self.doc.clips[i]; ui.label(egui::RichText::new(name(&m)).font(egui::FontId::new(13.0, theme::semibold())).color(theme::BONE));
                    num(ui, "Starts at", &mut c.start, 0.0, 36000.0, 0.05, " s"); let room = if m.still { 3600.0 } else { m.dur };
                    if !m.still { num(ui, "Begins in the file at", &mut c.off, 0.0, (room - 0.1).max(0.0), 0.05, " s"); } num(ui, "Length", &mut c.len, 0.1, if m.still { 3600.0 } else { (room - c.off).max(0.1) }, 0.05, " s");
                    num(ui, "Fade in and out", &mut c.fade, 0.0, 10.0, 0.02, " s"); if m.audio { num(ui, "Volume", &mut c.vol, 0.0, 4.0, 0.01, "x"); ui.checkbox(&mut c.mute, "Mute its sound"); } }
                Sel::Title(i) if i < self.doc.titles.len() => { let t = &mut self.doc.titles[i]; ui.label(egui::RichText::new("Title").font(egui::FontId::new(13.0, theme::semibold())).color(theme::BONE)); ui.add(egui::TextEdit::multiline(&mut t.text).desired_rows(2).desired_width(f32::INFINITY));
                    num(ui, "Starts at", &mut t.start, 0.0, 36000.0, 0.05, " s"); num(ui, "Length", &mut t.len, 0.2, 600.0, 0.05, " s"); num(ui, "Text size", &mut t.size, 12.0, 300.0, 0.5, ""); num(ui, "Height on screen", &mut t.y, 0.0, 1.0, 0.005, ""); }
                _ => { ui.label(egui::RichText::new("Click a clip or a title on the timeline to change it here.").color(theme::BONE2)); }
            }
        }));
        egui::Panel::bottom("cut_timeline").default_size(230.0).size_range(170.0..=420.0).resizable(true).frame(theme::card()).show(ui, |ui| {
            ui.horizontal(|ui| { ui.label(egui::RichText::new("Zoom").color(theme::BONE2)); ui.add(theme::slider(&mut self.pps, 8.0..=240.0).show_value(false)); });
            egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
                let (lab, row, ruler) = (56.0, 34.0, 20.0); let width = (lab + (self.doc.end() + 20.0) * self.pps).max(ui.available_width()); let (rect, bg) = ui.allocate_exact_size(vec2(width, ruler + row * 4.0 + 8.0), egui::Sense::click_and_drag()); let p = ui.painter_at(rect); let x0 = rect.left() + lab; let pps = self.pps;
                let step = [0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0].into_iter().find(|s| s * pps >= 56.0).unwrap_or(120.0); let mut t = 0.0; while x0 + t * pps < rect.right() { let x = x0 + t * pps; p.line_segment([pos2(x, rect.top()), pos2(x, rect.top() + ruler)], egui::Stroke::new(1.0, theme::LINE)); p.text(pos2(x + 4.0, rect.top() + 2.0), egui::Align2::LEFT_TOP, clock(t), egui::FontId::proportional(10.5), theme::BONE3); t += step; }
                let row_y = |k: usize| rect.top() + ruler + 4.0 + k as f32 * row; for (k, n) in ["Video", "Sound 1", "Sound 2", "Titles"].iter().enumerate() { let r = Rect::from_min_size(pos2(rect.left(), row_y(k)), vec2(rect.width(), row - 3.0)); p.rect_filled(r, 3.0, theme::INK2); p.text(pos2(rect.left() + 6.0, r.center().y), egui::Align2::LEFT_CENTER, *n, egui::FontId::proportional(11.5), theme::BONE3); }
                if (bg.clicked() || bg.dragged()) && bg.interact_pointer_pos().is_some_and(|q| q.y < rect.top() + ruler + 4.0 || bg.clicked()) { if let Some(q) = bg.interact_pointer_pos() { self.head = ((q.x - x0) / pps).max(0.0); if bg.clicked() && q.y > rect.top() + ruler { self.sel = Sel::None; } } }
                let (mut pick, mut moved): (Option<Sel>, Option<(Sel, f32)>) = (None, None);
                for (i, c) in self.doc.clips.iter().enumerate() { let r = Rect::from_min_size(pos2(x0 + c.start * pps, row_y(c.track.min(2) as usize)), vec2((c.len * pps).max(4.0), row - 3.0)); let resp = ui.interact(r, ui.scope_id().with(("cut_clip", i)), egui::Sense::click_and_drag()); let on = self.sel == Sel::Clip(i);
                    p.rect_filled(r, 4.0, if c.track == 0 { Color32::from_rgb(64, 96, 150) } else { Color32::from_rgb(64, 128, 96) }.gamma_multiply(if c.mute && c.track > 0 { 0.5 } else { 1.0 })); if on { p.rect_stroke(r, 4.0, egui::Stroke::new(1.5, theme::EMBER_HI), egui::StrokeKind::Inside); }
                    p.with_clip_rect(r.shrink(3.0)).text(r.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, self.doc.media.get(c.media).map_or_else(|| "missing".to_string(), name), egui::FontId::proportional(11.5), theme::BONE);
                    if resp.clicked() { pick = Some(Sel::Clip(i)); } if resp.dragged() { pick = Some(Sel::Clip(i)); moved = Some((Sel::Clip(i), resp.drag_delta().x / pps)); } }
                for (i, t) in self.doc.titles.iter().enumerate() { let r = Rect::from_min_size(pos2(x0 + t.start * pps, row_y(3)), vec2((t.len * pps).max(4.0), row - 3.0)); let resp = ui.interact(r, ui.scope_id().with(("cut_title", i)), egui::Sense::click_and_drag());
                    p.rect_filled(r, 4.0, Color32::from_rgb(150, 110, 56)); if self.sel == Sel::Title(i) { p.rect_stroke(r, 4.0, egui::Stroke::new(1.5, theme::EMBER_HI), egui::StrokeKind::Inside); } p.with_clip_rect(r.shrink(3.0)).text(r.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, &t.text, egui::FontId::proportional(11.5), theme::BONE);
                    if resp.clicked() { pick = Some(Sel::Title(i)); } if resp.dragged() { pick = Some(Sel::Title(i)); moved = Some((Sel::Title(i), resp.drag_delta().x / pps)); } }
                if let Some(s) = pick { self.sel = s; } match moved { Some((Sel::Clip(i), d)) => self.doc.clips[i].start = (self.doc.clips[i].start + d).max(0.0), Some((Sel::Title(i), d)) => self.doc.titles[i].start = (self.doc.titles[i].start + d).max(0.0), _ => {} }
                let hx = x0 + self.head * pps; p.line_segment([pos2(hx, rect.top()), pos2(hx, rect.bottom())], egui::Stroke::new(1.5, theme::EMBER_HI));
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK0)).show(ui, |ui| {
            let all = ui.max_rect().shrink(14.0); let ar = self.doc.w as f32 / self.doc.h.max(1) as f32; let w = all.width().min(all.height() * ar); let r = Rect::from_center_size(all.center(), vec2(w, w / ar)); ui.painter().rect_filled(r, 2.0, Color32::BLACK);
            match &self.frame { Some(t) => { let s = t.size_vec2(); let k = (r.width() / s.x).min(r.height() / s.y); ui.painter().image(t.id(), Rect::from_center_size(r.center(), s * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
                None => { ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, if self.doc.clips.is_empty() { "Add media, then put clips on the timeline" } else { "Nothing on the video track here" }, egui::FontId::proportional(13.0), theme::BONE3); } }
            for t in self.doc.titles.iter().filter(|t| self.head >= t.start && self.head < t.start + t.len) { ui.painter().text(pos2(r.center().x, r.top() + r.height() * t.y.clamp(0.0, 1.0)), egui::Align2::CENTER_CENTER, &t.text, egui::FontId::new(t.size * r.height() / 1080.0, theme::semibold()), Color32::WHITE); }
        });
        for t in std::mem::take(&mut self.todo) { self.run(t); }
        if self.doc != self.seen { self.rev += 1; self.seen = self.doc.clone(); }
    }
    fn help(&self) -> &'static str { "Add media, then press + next to a file to put it on the timeline\nClick or drag in the ruler to move the playhead; the picture above shows that moment\nDrag a clip sideways to move it; S splits the selected clip at the playhead; Delete removes it\nThe right panel sets where a clip starts, which part of the file it uses, its length, fade and volume\nVideo clips play one after another; a gap shows black, Close gaps removes them\nExport makes an MP4. Cut needs the ffmpeg program installed for adding media, the preview and exporting" }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> { if self.doc == Doc::default() { vec![] } else { vec![("cut.json".to_string(), serde_json::to_vec(&self.doc).unwrap_or_default())] } }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) { let rev = self.rev + 1; *self = Cut { rev, ..Cut::fresh() }; self.doc = e.get("cut.json").and_then(|b| crate::project::parse(b)).unwrap_or_default(); self.seen = self.doc.clone(); }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool { let rev = self.rev + 1; *self = Cut { rev, ..Cut::fresh() }; true }
    fn revision(&self) -> Option<u64> { Some(self.rev) }
    fn commands(&self) -> Vec<(String, String)> { [("Add media", "import"), ("Add a title", "title"), ("Split clip at the playhead", "split"), ("Close gaps on the video track", "pack"), ("Export video", "export")].iter().map(|(l, i)| (l.to_string(), i.to_string())).collect() }
    fn run_command(&mut self, id: &str) { if let Some(t) = ["import", "title", "split", "pack", "export"].iter().find(|t| **t == id) { self.todo.push(t); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn split_pack_and_the_ffmpeg_graph() {
        let mut c = Cut::fresh(); c.doc.media = vec![Media { path: "a.mp4".into(), dur: 10.0, video: true, audio: true, still: false }, Media { path: "b.png".into(), dur: 5.0, video: true, audio: false, still: true }, Media { path: "m.ogg".into(), dur: 30.0, video: false, audio: true, still: false }];
        c.add_clip(0); c.add_clip(1); c.add_clip(2); assert_eq!(c.doc.clips.iter().map(|x| (x.track, x.start)).collect::<Vec<_>>(), vec![(0, 0.0), (0, 10.0), (1, 0.0)]);
        c.sel = Sel::Clip(0); c.head = 4.0; c.split(); assert_eq!((c.doc.clips[0].len, c.doc.clips[1].off, c.doc.clips[1].len, c.doc.clips[1].start), (4.0, 4.0, 6.0, 4.0));
        c.doc.clips[1].start = 6.0; c.doc.clips[1].fade = 1.0; c.doc.titles.push(Title { text: "It's 5:00".into(), start: 1.0, len: 2.0, size: 72.0, y: 0.8 });
        let a = c.doc.ffmpeg_args("out.mp4").unwrap(); let f = &a[a.iter().position(|x| x == "-filter_complex").unwrap() + 1];
        assert!(f.contains("color=c=black:s=1920x1080:r=30:d=2.000") && f.contains("[v0][g0][v1][v2]concat=n=4:v=1:a=0[vc]") && f.contains("fade=t=out:st=5.000:d=1.000") && f.contains("adelay=6000:all=1[a1]") && f.contains("amix=inputs=3") && f.contains("text='It\u{2019}s 5\\:00'"), "{f}");
        assert!(a.windows(4).any(|w| w == ["-loop", "1", "-t", "5.000"]) && a.last().unwrap() == "out.mp4" && a.contains(&"[t0]".to_string()));
        c.run("pack"); assert_eq!(c.doc.clips.iter().filter(|x| x.track == 0).map(|x| x.start).collect::<Vec<_>>(), vec![0.0, 4.0, 10.0]); assert!(Doc::default().ffmpeg_args("x").is_err());
    }
}
