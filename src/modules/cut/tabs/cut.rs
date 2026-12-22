use crate::{
    modules::{Level, Tab, TabCtx, notify},
    theme,
};
use eframe::egui::{self, Color32, Rect, pos2, vec2};
use std::{collections::HashMap, sync::mpsc};

#[path = "cut/editing.rs"]
mod editing;
#[path = "cut/forge.rs"]
mod forge;
#[path = "cut/model.rs"]
mod model;
#[path = "cut/panels.rs"]
mod panels;
#[path = "cut/playback.rs"]
mod playback;
#[path = "cut/render.rs"]
mod render;
#[path = "cut/thumbs.rs"]
mod thumbs;
pub use model::*;
const SIZES: [(&str, u32, u32); 4] = [("1080p", 1920, 1080), ("720p", 1280, 720), ("4K", 3840, 2160), ("Vertical", 1080, 1920)];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Off,
    Move,
    Crop,
    Mask,
    Zoom,
    Pick,
}
#[derive(Clone)]
pub struct Item(pub String);

fn probe(path: &std::path::Path) -> anyhow::Result<Media> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let p = path.display().to_string();
    if crate::imgfmt::is_ext(&ext) {
        let (vw, vh) = image::image_dimensions(path).unwrap_or((0, 0));
        return Ok(Media { path: p, dur: 5.0, video: true, audio: false, still: true, vw, vh });
    }
    let o = crate::ffmpeg::command("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration:stream=codec_type,width,height", "-of", "default=nw=1"])
        .arg(path)
        .output()
        .map_err(|_| "ffprobe was not found. Install ffmpeg to bring in video and audio".to_string())
        .map_err(anyhow::Error::msg)?;
    let s = String::from_utf8_lossy(&o.stdout);
    let dur = s.lines().find_map(|l| l.strip_prefix("duration=")).and_then(|d| d.trim().parse::<f32>().ok()).unwrap_or(0.0);
    let num = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(0);
    let m = Media {
        path: p,
        dur,
        video: s.contains("codec_type=video"),
        audio: s.contains("codec_type=audio"),
        still: false,
        vw: num("width="),
        vh: num("height="),
    };
    if dur <= 0.0 || !(m.video || m.audio) {
        Err(anyhow::anyhow!("{} is not a video or audio file ffmpeg can read", path.display()))
    } else {
        Ok(m)
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Sel {
    None,
    Clip(usize),
    Title(usize),
    Adjust(usize),
}

type PreviewKey = (u64, i64, Option<(usize, u8)>);
struct VDrag {
    kind: usize,
    from: egui::Pos2,
    xf: Xf,
    pts: Vec<[f32; 2]>,
}
pub struct Cut {
    probing: Vec<mpsc::Receiver<(anyhow::Result<Media>, bool)>>,
    doc: Doc,
    seen: Doc,
    rev: u64,
    sel: Sel,
    head: f32,
    pps: f32,
    frame: Option<egui::TextureHandle>,
    frame_for: Option<PreviewKey>,
    job: Option<(mpsc::Receiver<Option<Vec<u8>>>, PreviewKey)>,
    todo: Vec<&'static str>,
    export_open: bool,
    px: Option<(usize, usize, Vec<u8>)>,
    tool: Tool,
    insp: u8,
    bin_tab: u8,
    mask_sel: Option<usize>,
    new_mask: Option<u8>,
    kb_start: Option<[f32; 4]>,
    vdrag: Option<VDrag>,
    draft: Vec<[f32; 2]>,
    playing: Option<playback::Playback>,
    thumbs: thumbs::Thumbs,
    hist: crate::ui::history::History<Doc>,
    snapping: bool,
    trimming: Option<(usize, bool)>,
    grabbed: Option<(Sel, f32)>,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Cut::fresh())
}
fn name(m: &Media) -> String {
    std::path::Path::new(&m.path).file_name().map_or_else(|| m.path.clone(), |n| n.to_string_lossy().to_string())
}
fn clock(t: f32) -> String {
    format!("{}:{:05.2}", (t / 60.0) as u32, t % 60.0)
}
impl Cut {
    fn fresh() -> Cut {
        Cut {
            probing: vec![],
            thumbs: Default::default(),
            hist: crate::ui::history::History::new(Doc::default(), 200),
            snapping: true,
            trimming: None,
            grabbed: None,
            doc: Doc::default(),
            seen: Doc::default(),
            rev: 0,
            sel: Sel::None,
            head: 0.0,
            pps: 60.0,
            frame: None,
            frame_for: None,
            job: None,
            todo: vec![],
            export_open: false,
            px: None,
            tool: Tool::Off,
            insp: 0,
            bin_tab: 0,
            mask_sel: None,
            new_mask: None,
            kb_start: None,
            vdrag: None,
            draft: vec![],
            playing: None,
        }
    }
    fn read_media(&mut self, path: std::path::PathBuf, place: bool) {
        let (tx, rx) = mpsc::channel();
        let slow =
            !cfg!(test) && !path.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(&e.to_ascii_lowercase()));
        if slow {
            std::thread::spawn(move || {
                let _ = tx.send((probe(&path), place));
            });
        } else {
            let _ = tx.send((probe(&path), place));
        }
        self.probing.push(rx);
        if !slow {
            self.take_media();
        }
    }
    fn take_media(&mut self) {
        while let Some(first) = self.probing.first() {
            let (result, place) = match first.try_recv() {
                Ok(done) => done,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.probing.remove(0);
                    continue;
                }
            };
            self.probing.remove(0);
            match result {
                Ok(m) => {
                    let at = self.doc.media.iter().position(|x| x.path == m.path).unwrap_or_else(|| {
                        self.doc.media.push(m);
                        self.doc.media.len() - 1
                    });
                    if place && self.doc.clips.is_empty() {
                        self.add_clip(at);
                    }
                }
                Err(e) => notify(Level::Warn, format!("{e:#}")),
            }
        }
    }
    fn add_clip(&mut self, mi: usize) {
        let Some(m) = self.doc.media.get(mi) else { return };
        let track = if m.video { 0 } else { 1 };
        let start = self.doc.clips.iter().filter(|c| c.track == track).map(|c| c.start + c.len).fold(0.0, f32::max);
        self.doc.clips.push(Clip { media: mi, track, start, len: m.dur, ..Clip::default() });
        self.sel = Sel::Clip(self.doc.clips.len() - 1);
    }
    fn split(&mut self) {
        let Sel::Clip(i) = self.sel else { return };
        let Some(c) = self.doc.clips.get(i).cloned() else { return };
        let at = self.head - c.start;
        if at <= 0.05 || at >= c.len - 0.05 {
            return;
        }
        self.doc.clips[i].len = at;
        let off = if c.reverse { c.off } else { c.off + at * c.speed() };
        if c.reverse {
            self.doc.clips[i].off = c.off + (c.len - at) * c.speed();
        }
        let keys = c.keys.iter().filter(|k| k.t >= at).map(|k| Key { t: k.t - at, ..k.clone() }).collect();
        self.doc.clips[i].keys.retain(|k| k.t <= at);
        self.doc.clips[i].fout = 0.0;
        self.doc.clips.insert(i + 1, Clip { start: self.head, off, len: c.len - at, keys, fin: 0.0, trans: None, ..c });
        self.sel = Sel::Clip(i + 1);
    }
    fn run(&mut self, what: &str) {
        match what {
            "import" => crate::ui::files::pick_many("cut_media", || {
                crate::ui::files::Dialog::new().set_title("Add video, audio or pictures").add_filter(
                    "Media",
                    &["mp4", "mov", "mkv", "webm", "avi", "wav", "mp3", "ogg", "flac", "m4a", "png", "jpg", "jpeg", "webp"],
                )
            }),
            "split" => self.split(),
            "delete" => {
                match self.sel {
                    Sel::Clip(i) if i < self.doc.clips.len() => {
                        self.doc.clips.remove(i);
                    }
                    Sel::Title(i) if i < self.doc.titles.len() => {
                        self.doc.titles.remove(i);
                    }
                    Sel::Adjust(i) if i < self.doc.adjust.len() => {
                        self.doc.adjust.remove(i);
                    }
                    _ => {}
                }
                self.sel = Sel::None;
            }
            "ripple" => self.ripple_delete(),
            "duplicate" => self.duplicate(),
            "undo" => self.history(true),
            "redo" => self.history(false),
            "title" => {
                self.doc.titles.push(Title { text: "Title".into(), start: self.head, len: 3.0, size: 72.0, y: 0.82 });
                self.sel = Sel::Title(self.doc.titles.len() - 1);
            }
            "pack" => {
                let order = self.doc.video_order();
                let mut t = 0.0;
                for (i, _) in order {
                    self.doc.clips[i].start = t;
                    t += self.doc.clips[i].len;
                }
            }
            "export" => {
                let doc = self.doc.clone();
                crate::ui::files::save(
                    || {
                        crate::ui::files::Dialog::new()
                            .set_title("Export video")
                            .add_filter("MP4 video", &["mp4"])
                            .set_file_name("video.mp4")
                    },
                    move |path| {
                        let dir = render::mask_dir("export");
                        let (args, masks) = doc.export_plan(&path.display().to_string(), &dir)?;
                        doc.write_masks(&masks)?;
                        let o = crate::ffmpeg::command("ffmpeg")
                            .args(&args)
                            .output()
                            .map_err(|_| "ffmpeg was not found. Install it to export video".to_string())
                            .map_err(anyhow::Error::msg)?;
                        let _ = std::fs::remove_dir_all(&dir);
                        if o.status.success() {
                            Ok(format!("Exported {}", path.display()))
                        } else {
                            let e = String::from_utf8_lossy(&o.stderr);
                            Err(anyhow::anyhow!(
                                "ffmpeg could not make the video: {}",
                                e.lines().rev().take(3).collect::<Vec<_>>().join(" | ")
                            ))
                        }
                    },
                );
                notify(Level::Info, "Exporting runs in the background once you pick a file; a message appears when it is done");
            }
            _ => {}
        }
    }
    fn raw(&self) -> Option<(usize, u8)> {
        let Sel::Clip(i) = self.sel else { return None };
        match self.tool {
            Tool::Zoom => Some((i, 1)),
            Tool::Pick => Some((i, 2)),
            _ => None,
        }
    }
    fn preview(&mut self, ctx: &egui::Context) {
        if let Some((rx, key)) = &self.job {
            match rx.try_recv() {
                Ok(png) => {
                    let key = key.clone();
                    self.job = None;
                    self.frame_for = Some(key);
                    if let Some((w, h, px)) = png.and_then(|b| crate::imgfmt::decode_rgba(&b)) {
                        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
                        self.px = Some((w as usize, h as usize, px));
                        match &mut self.frame {
                            Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                            None => self.frame = Some(ctx.load_texture("cut_frame", img, egui::TextureOptions::LINEAR)),
                        }
                    } else {
                        self.frame = None;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(60));
                    return;
                }
                Err(_) => self.job = None,
            }
        }
        if self.doc.top_at(self.head).is_none() {
            if self.frame_for.is_some() {
                self.frame = None;
                self.frame_for = None;
            }
            return;
        }
        let key = (self.rev, (self.head * self.doc.fps.max(1) as f32).round() as i64, self.raw());
        if self.frame_for.as_ref() == Some(&key) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx2 = ctx.clone();
        let (doc, t, raw) = (self.doc.clone(), self.head, key.2);
        self.job = Some((rx, key));
        std::thread::spawn(move || {
            let dir = render::mask_dir("preview");
            let o = doc
                .preview_plan(t, 640, raw, &dir)
                .ok()
                .and_then(|(a, m)| {
                    doc.write_masks(&m).ok()?;
                    crate::ffmpeg::command("ffmpeg").args(&a).output().ok()
                })
                .filter(|o| o.status.success())
                .map(|o| o.stdout);
            let _ = tx.send(o);
            ctx2.request_repaint();
        });
    }
}
impl Cut {
    fn export_sheet(&mut self, ctx: &egui::Context) {
        if !self.export_open {
            return;
        }
        let mut close = false;
        let mut go = false;
        let ready = self.doc.clips.iter().any(|c| c.track == 0);
        let m = egui::Modal::new(egui::Id::unique("cut_export")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(egui::RichText::new("Export video").size(crate::theme::text::HEADING).strong());
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!("MP4 (H.264 video, AAC sound), {} long.", clock(self.doc.end()))).color(theme::TEXT_SECONDARY),
            );
            theme::section(ui, "Format");
            ui.horizontal(|ui| {
                ui.add_sized([80.0, 20.0], egui::Label::new("Size"));
                crate::theme::kit::ComboBox::from_id_salt("cut_size")
                    .width(170.0)
                    .selected_text(
                        SIZES
                            .iter()
                            .find(|s| s.1 == self.doc.w && s.2 == self.doc.h)
                            .map_or_else(|| format!("Custom {}x{}", self.doc.w, self.doc.h), |s| format!("{}  {}x{}", s.0, s.1, s.2)),
                    )
                    .show_ui(ui, |ui| {
                        for (n, w, h) in SIZES {
                            if crate::theme::kit::selectable_label(ui, self.doc.w == w && self.doc.h == h, format!("{n}  {w}x{h}"))
                                .clicked()
                            {
                                self.doc.w = w;
                                self.doc.h = h;
                            }
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.add_sized([80.0, 20.0], egui::Label::new("Frame rate"));
                crate::theme::kit::ComboBox::from_id_salt("cut_fps").width(170.0).selected_text(format!("{} fps", self.doc.fps)).show_ui(
                    ui,
                    |ui| {
                        for f in [24, 30, 60] {
                            crate::theme::kit::selectable_value(ui, &mut self.doc.fps, f, format!("{f} fps"));
                        }
                    },
                );
            });
            ui.label(
                egui::RichText::new(
                    "The size also sets the shape of the viewer. Needs the ffmpeg program; exporting runs in the background.",
                )
                .small()
                .color(theme::TEXT_MUTED),
            );
            if !ready {
                ui.colored_label(theme::WARNING, "Put at least one clip on the video track first.");
            }
            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::enabled_group(ui, ready, "Put a clip on the timeline first", |ui| {
                    theme::primary_button(ui, "export", "Export MP4…", "Pick where to save the video")
                })
                .inner
                .clicked()
                {
                    go = true;
                }
                if theme::quiet_button(ui, "Close", "").clicked() {
                    close = true;
                }
            });
        });
        if m.should_close() || close {
            self.export_open = false;
        }
        if go {
            self.export_open = false;
            self.todo.push("export");
        }
    }
    fn sample(&mut self) {
        self.doc.media = vec![
            Media { path: "/footage/intro_flyover.mp4".into(), dur: 8.0, video: true, audio: true, still: false, ..Media::default() },
            Media { path: "/footage/boss_fight.mp4".into(), dur: 12.0, video: true, audio: true, still: false, ..Media::default() },
            Media { path: "/art/key_art.png".into(), dur: 5.0, video: true, audio: false, still: true, ..Media::default() },
            Media { path: "/music/theme.ogg".into(), dur: 40.0, video: false, audio: true, still: false, ..Media::default() },
        ];
        self.add_clip(0);
        self.add_clip(1);
        self.add_clip(2);
        self.add_clip(3);
        self.doc.clips[1].fx = vec![Fx::new("color"), Fx::new("vignette")];
        self.doc.clips[1].trans = Some(Trans::default());
        self.doc.clips[2].layer = 1;
        self.doc.clips[2].start = 10.0;
        self.doc.clips[2].len = 4.0;
        self.doc.clips[2].key.mode = 1;
        self.doc.clips[2].keys = vec![Key::default(), Key { t: 4.0, xf: Xf { s: 0.6, x: 0.25, y: -0.2, ..Xf::default() }, ease: 3 }];
        self.doc.titles.push(Title { text: "COMING SOON".into(), start: 21.0, len: 4.0, size: 96.0, y: 0.5 });
        self.head = 9.5;
        self.sel = Sel::Clip(1);
    }
}
impl Tab for Cut {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.todo.push(if redo { "redo" } else { "undo" });
        true
    }
    fn id(&self) -> &'static str {
        "cut"
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(paths) = crate::ui::files::take_many("cut_media") {
            for p in paths {
                self.read_media(p, false);
            }
        }
        self.take_media();
        if !self.probing.is_empty() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
        }
        if !self.export_open && !ctx.text_edit_focused() {
            let (s, del, shift) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::S) && i.modifiers.is_none(),
                    i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
                    i.modifiers.shift,
                )
            });
            if s {
                self.todo.push("split");
            }
            if del {
                self.todo.push(if shift { "ripple" } else { "delete" });
            }
            ctx.input_mut(|i| {
                use egui::{Key, Modifiers};
                if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y) {
                    self.todo.push("redo");
                } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                    self.todo.push("undo");
                }
                if i.consume_key(Modifiers::COMMAND, Key::D) {
                    self.todo.push("duplicate");
                }
            });
            let (up, down, j, l, n, plus, minus) = ctx.input(|i| {
                use egui::Key;
                let k = |key| i.key_pressed(key) && i.modifiers.is_none();
                (k(Key::ArrowUp), k(Key::ArrowDown), k(Key::J), k(Key::L), k(Key::N), k(Key::Plus) || k(Key::Equals), k(Key::Minus))
            });
            if up {
                self.jump(false);
            }
            if down {
                self.jump(true);
            }
            if j {
                self.head = (self.head - 1.0).max(0.0);
            }
            if l {
                self.head += 1.0;
            }
            if n {
                self.snapping = !self.snapping;
            }
            if plus {
                self.pps = (self.pps * 1.25).min(240.0);
            }
            if minus {
                self.pps = (self.pps / 1.25).max(8.0);
            }
            let (esc, k) = ctx.input(|i| (i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::K) && i.modifiers.is_none()));
            if esc {
                self.tool = Tool::Off;
                self.new_mask = None;
                self.kb_start = None;
            }
            if k {
                if let Some((i, s)) = self.sel_active() {
                    let snap = 0.5 / self.doc.fps.max(1) as f32;
                    self.doc.clips[i].add_key(self.head - s, snap);
                }
            }
        }
        let fps = self.doc.fps.max(1) as f32;
        if !self.export_open && !ctx.text_edit_focused() {
            let (l, r, home, end) = ctx.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowLeft),
                    i.key_pressed(egui::Key::ArrowRight),
                    i.key_pressed(egui::Key::Home),
                    i.key_pressed(egui::Key::End),
                )
            });
            if l {
                self.head = (self.head - 1.0 / fps).max(0.0);
            }
            if r {
                self.head += 1.0 / fps;
            }
            if home {
                self.head = 0.0;
            }
            if end {
                self.head = self.doc.end();
            }
        }
        if !self.export_open && !ctx.text_edit_focused() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
            self.toggle_play(&ctx);
        }
        self.play_tick(&ctx);
        if self.playing.is_none() {
            self.preview(&ctx);
        }
        let mut act: Option<&'static str> = None;
        let mut act_r: Option<&'static str> = None;
        theme::top_bar(
            ui,
            "cut_top",
            |ui| {
                if ui
                    .add(crate::theme::kit::Button::new("Add media…").min_size(vec2(0.0, 28.0)))
                    .on_hover_text("Video, audio or pictures (needs ffmpeg)")
                    .clicked()
                {
                    act = Some("import");
                }
                if ui
                    .add(crate::theme::kit::Button::new("+ Title").min_size(vec2(0.0, 28.0)))
                    .on_hover_text("Text over the video, starting at the playhead")
                    .clicked()
                {
                    act = Some("title");
                }
            },
            |ui| {
                if theme::primary_button(ui, "export", "Export", "Make an MP4 video (H.264 + AAC)").clicked() {
                    act_r = Some("export_sheet");
                }
                crate::ui::menu::more(ui, "More", |ui| {
                    if crate::ui::menu::item(ui, "merge", "Close gaps on the video track")
                        .on_hover_text("Move the video clips together so nothing black shows between them")
                        .clicked()
                    {
                        act_r = Some("pack");
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "fit", "Video size and frame rate…").clicked() {
                        act_r = Some("export_sheet");
                        ui.close();
                    }
                });
            },
        );
        match act.or(act_r) {
            Some("export_sheet") => self.export_open = true,
            Some(t) => self.todo.push(t),
            None => {}
        }
        self.timeline(ui);
        self.bin(ui);
        self.inspector(ui);
        self.viewer(ui);
        self.export_sheet(&ctx);
        for t in std::mem::take(&mut self.todo) {
            self.run(t);
        }
        let settled = !ctx.input(|i| i.pointer.any_down()) && !ctx.text_edit_focused();
        self.remember(settled);
        if self.doc != self.seen {
            self.rev += 1;
            self.seen = self.doc.clone();
        }
    }
    fn on_hide(&mut self, _ctx: &egui::Context) {
        self.playing = None;
    }
    fn exports_itself_on_save(&self) -> bool {
        true
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        forge::files(&self.doc, stem)
    }
    fn open_path(&mut self, path: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
        if !matches!(
            ext.as_str(),
            "mp4"
                | "mov"
                | "mkv"
                | "webm"
                | "avi"
                | "wav"
                | "mp3"
                | "ogg"
                | "flac"
                | "m4a"
                | "png"
                | "jpg"
                | "jpeg"
                | "webp"
                | "bmp"
                | "gif"
                | "tga"
                | "tif"
                | "tiff"
                | "ico"
                | "pnm"
                | "ppm"
                | "pgm"
        ) {
            return false;
        }
        self.read_media(path.to_path_buf(), true);
        true
    }
    fn help(&self) -> &'static str {
        "Add media or drop files onto the window, then press + next to a file to put it on the timeline\nSpace or the Play button plays the timeline from the playhead; J and L step a second, arrows a frame, up and down jump between cuts\nDrag a clip edge to trim it; clips snap to each other and the playhead (N turns snapping off)\nShift+Delete removes a clip and closes the hole; Ctrl+D duplicates; Ctrl+Z undoes; + and - zoom the timeline\nDrag an effect onto the FX row to apply it to everything for a stretch of time\nClick or drag in the ruler to move the playhead; the picture above shows that moment\nDrag a clip sideways to move it; S splits the selected clip at the playhead; Delete removes it\nThe inspector (right, only while something is selected) has Clip, Effects, Motion and Key & mask pages\nEffects and Transitions in the bin: drag one onto a clip (or click it to add it to the selected clip)\nViewer tools above the picture: Move, Crop, Mask and Zoom in on… work right on the picture; K adds a keyframe; Esc stops a tool\nV2 and up sit on top of V1: drag a clip up to layer it, key or mask it to see through\nClips on a track play one after another; a gap shows black, Close gaps removes them\nExport makes an MP4. Saving a file inside a project with a game also puts the video in the game (OGV)\nCut needs the ffmpeg program installed for adding media, the preview and exporting"
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        crate::modules::json_entry("cut.json", &self.doc, &Doc::default())
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Cut { rev, ..Cut::fresh() };
        self.doc = e.get("cut.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        self.doc.migrate();
        for m in self.doc.media.iter_mut().filter(|m| m.video && m.vw == 0).take(64) {
            if let Ok(p) = probe(std::path::Path::new(&m.path)) {
                m.vw = p.vw;
                m.vh = p.vh;
            }
        }
        self.seen = self.doc.clone();
        self.hist.sync(&self.doc);
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Cut { rev, ..Cut::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        self.sample();
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Add media", "import"),
            ("Add a title", "title"),
            ("Split clip at the playhead", "split"),
            ("Close gaps on the video track", "pack"),
            ("Export video", "export"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["import", "title", "split", "pack", "export"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/cut/tabs/cut/tests.rs"]
mod tests;
