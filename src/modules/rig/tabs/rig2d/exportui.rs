use super::*;
use crate::texgen::animenc::{Edge, GifOpts, VideoOpts};
use crate::theme::kit::{ComboBox, prop_row, selectable_label, selectable_value};
use crate::ui::export_card::{self, ExportCard};
use crate::util::text::pl;
use egui::RichText;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Saved {
    pub kind: u8,
    pub gif: GifOpts,
    pub vid: VideoOpts,
    pub fps: f32,
}
impl Default for Saved {
    fn default() -> Self {
        Saved { kind: 3, gif: GifOpts::default(), vid: VideoOpts::default(), fps: 0.0 }
    }
}

pub struct Job {
    label: String,
    prog: Arc<export::Progress>,
    picking: Arc<AtomicBool>,
    rx: mpsc::Receiver<anyhow::Result<String>>,
    /// Shows it at work in the top bar while the card is closed.
    _work: crate::modules::Working,
    /// Started by saving, not from the card: it leaves the card alone.
    after_save: bool,
}
impl Job {
    fn new(label: String, prog: Arc<export::Progress>, picking: Arc<AtomicBool>, rx: mpsc::Receiver<anyhow::Result<String>>) -> Self {
        let _work = crate::modules::working(format!("Exporting {label}"));
        Job { label, prog, picking, rx, _work, after_save: false }
    }
}
/// What an export was made with, so that saving can make it the same way again.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Used {
    clip: String,
    scale: f32,
    frame_rate: f32,
    asset: String,
    ppu: f32,
    cutout: bool,
}
/// What the files of a rig's Godot exports are called, by folder.
type Names = std::collections::BTreeMap<String, String>;
/// An export that is written: the kind, where to, and what a Godot export's files are called.
#[derive(Default)]
pub struct Wrote {
    kind: u8,
    to: std::path::PathBuf,
    model: String,
}
/// The last export of a rig file, as `rig_exports.json` keeps it.
#[derive(serde::Serialize, serde::Deserialize)]
struct Remembered {
    /// None once it is forgotten: only the names stay then, so that the next export still replaces its own files.
    #[serde(flatten)]
    to: Option<super::ext::ExportTo>,
    #[serde(flatten)]
    used: Used,
    #[serde(default)]
    names: Names,
}
impl Remembered {
    fn name_in(&self, folder: &str) -> Option<&str> {
        // Older versions called every rig rig2d, and did not write that down.
        let older = self.to.as_ref().is_some_and(|to| to.kind == 0 && to.dest == folder);
        self.names.get(folder).map(String::as_str).or(older.then_some("rig2d"))
    }
}

pub struct ExportUi {
    pub s: Saved,
    saved: Saved,
    job: Option<Job>,
    pub asset: String,
    pub forced: Option<std::path::PathBuf>,
    used: Used,
    /// Of this rig, also before it has a file to be remembered under.
    names: Names,
    rec: Arc<std::sync::Mutex<Option<Wrote>>>,
}
impl Default for ExportUi {
    fn default() -> Self {
        let s = load();
        ExportUi {
            s,
            saved: s,
            job: None,
            asset: String::new(),
            forced: None,
            used: Used::default(),
            names: Names::default(),
            rec: Default::default(),
        }
    }
}
impl ExportUi {
    /// Another rig is open: nothing of the last one's exports counts for it.
    pub fn new_rig(&mut self) {
        self.asset.clear();
        self.names.clear();
    }
}
fn load() -> Saved {
    qa::prefs_json().and_then(|v| v.get("export").cloned()).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

/// The Export card's id: the tab's.
const CARD: &str = "rig2d";
const LIST: [(&str, &[u8]); 5] =
    [("Game engine", &[0, 8]), ("Kiln", &[10]), ("Pictures", &[1, 2, 9]), ("Animated picture", &[3, 4]), ("Video", &[5, 6, 7])];
/// The kinds that show a clip: they need one.
fn needs_clip(k: u8) -> bool {
    !matches!(k, 0 | 8 | 9)
}
/// About how many rows a kind adds to the card, so it opens with room for the longest.
fn rows_of(k: u8) -> usize {
    match k {
        3 => 12,
        5..=7 => 6,
        1 | 10 => 5,
        0 | 8 | 2 | 4 => 3,
        _ => 0,
    }
}
const PRESETS_GIF: [(&str, [u8; 3]); 3] = [("White", [255, 255, 255]), ("Black", [0, 0, 0]), ("Discord dark", [49, 51, 56])];
const PRESETS_VIDEO: [(&str, [u8; 3]); 3] = [("Black", [0, 0, 0]), ("White", [255, 255, 255]), ("Green screen", [0, 177, 64])];
const SIZES: [(f32, &str, &str); 3] = [(0.25, "25%", "A quarter"), (0.5, "50%", "Half"), (1.0, "100%", "The rig's own size")];
const PROGRESS_W: f32 = 200.0;
fn fmt_of(k: u8) -> Option<Format> {
    match k {
        3 => Some(Format::Gif),
        4 => Some(Format::Apng),
        5 => Some(Format::Mp4),
        6 => Some(Format::Webm),
        7 => Some(Format::Mov),
        _ => None,
    }
}
fn name(k: u8) -> &'static str {
    match k {
        0 => "Godot scene and model",
        8 => "3D model for any program (.glb)",
        1 => "Sprite sheet",
        2 => "PNG frames",
        9 => "Layered PSD",
        10 => "Kiln asset",
        3 => "GIF",
        4 => "APNG",
        5 => "MP4 video",
        6 => "WebM video",
        _ => "MOV video (ProRes)",
    }
}
fn about(k: u8) -> &'static str {
    match k {
        0 => "Skeleton, mesh deforms, clips and sounds in one .glb, with a scene beside it that is ready to drag in.",
        8 => "A standard .glb for Blender, Unity, Unreal or three.js: meshes, skin, cameras and clips, no Godot extras.",
        1 => "A zip with every frame on one picture, a list of the frames, and a Godot SpriteFrames file to play it.",
        2 => "One PNG per frame in a zip, full transparency.",
        10 if !crate::suite::reachable("scenes") => {
            "Every clip baked into sprite sheets and saved inside Kiln: place it in Level as an animated Sprite3D (moving trees, flags, NPCs). Saving again with the same name updates it."
        }
        10 => {
            "Every clip baked into sprite sheets and saved inside Kiln: place it in Level as an animated Sprite3D (moving trees, flags, NPCs) or use it as a character in Scenes. Saving again with the same name updates it."
        }
        9 => {
            "The source layers and folders as a PSD (opens in Clip Studio, Photoshop, Krita) to repaint them; live source sync brings the changes back."
        }
        3 => "Plays everywhere (chats, forums, browsers). Only 256 colours and on / off transparency: pick how the edges look.",
        4 => "Like a GIF with full colour and soft transparency. Plays in browsers; most chat apps show only the first frame.",
        5 => "H.264: plays everywhere, no transparency (a background colour fills it).",
        6 => "VP9 with transparency: plays in browsers and video editors.",
        _ => "ProRes 4444 with transparency, for video editors. Large files.",
    }
}
fn tip(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).small().color(theme::TEXT_MUTED));
}
/// The colour behind the picture, and the ones used most.
fn colour_rows(ui: &mut egui::Ui, colour: &mut [u8; 3], presets: &[(&str, [u8; 3])]) {
    prop_row(ui, "Background", "", |ui| crate::ui::colour::button(ui, colour));
    ui.horizontal_wrapped(|ui| {
        for (name, c) in presets {
            if theme::small(ui, *name).clicked() {
                *colour = *c;
            }
        }
    });
}
impl Rig2d {
    fn anim_opts(&self) -> export::AnimOpts {
        export::AnimOpts { fps: (self.ex.s.fps > 0.0).then_some(self.ex.s.fps), gif: self.ex.s.gif, vid: self.ex.s.vid }
    }
    pub(super) fn save_prefs(&self) {
        let Some(p) = qa::prefs_path() else { return };
        let _ = std::fs::create_dir_all(p.parent().unwrap_or(&p));
        let _ = std::fs::write(p, serde_json::json!({ "simple": self.qa.simple, "export": self.ex.s }).to_string());
    }

    /// Export at the right end of the top bar (`Tab::bar_end`), with its card.
    pub(super) fn export_card(&mut self, ui: &mut egui::Ui) {
        let mut kind = self.ex.s.kind;
        let longest = LIST.iter().flat_map(|(_, kinds)| kinds.iter()).map(|k| rows_of(*k)).max().unwrap_or(0);
        let room = (longest - rows_of(kind)) as f32 * theme::ROW_H;
        let pressed = ExportCard::new(CARD, "A model for a game engine, a sprite sheet, PNG frames, a GIF or a video")
            .nothing_when(self.doc.is_none(), "Open or make a rig first")
            .room(room)
            .show(ui, |ui, end| kind = self.export_rows(ui, end));
        if self.ex.s != self.ex.saved {
            self.ex.saved = self.ex.s;
            self.save_prefs();
        }
        if pressed {
            self.start_export(kind);
        }
    }

    /// The rows of the card. The answer is the kind in use.
    fn export_rows(&mut self, ui: &mut egui::Ui, end: &mut export_card::End) -> u8 {
        let anims: Vec<(u32, String)> = self.doc.iter().flat_map(|d| &d.anims).map(|a| (a.id, a.name.clone())).collect();
        let list: Vec<export_card::Format<u8>> = LIST
            .iter()
            .flat_map(|(group, kinds)| kinds.iter().map(move |k| (*group, *k)))
            .map(|(group, k)| {
                export_card::Format::new(k, name(k), about(k))
                    .group(group)
                    .off_when(needs_clip(k) && anims.is_empty(), "Nothing is animated yet: switch to Animate (Tab) and move something")
            })
            .collect();
        let k = export_card::formats(ui, &mut self.ex.s.kind, &list);
        let fmt = fmt_of(k);
        if needs_clip(k) {
            self.clip_rows(ui, &anims, fmt);
        }
        match k {
            0 | 8 => self.model_rows(ui, k),
            10 => self.asset_rows(ui, anims.len()),
            3 => self.gif_options(ui),
            _ => {}
        }
        if let Some(f) = fmt.filter(|_| matches!(k, 5..=7)) {
            self.video_options(ui, f);
            end.off_when(!Format::video_available_ui(f), "Video needs ffmpeg first");
        }
        self.again_row(ui);
        self.job_row(ui);
        end.off_when(self.ex.job.is_some(), "Wait for the running export, or cancel it");
        match k {
            10 => {
                end.place("In this Kiln project, with its assets");
                end.main("Save Kiln asset");
            }
            0 => {
                end.place("Into a folder you choose next");
                end.main("Export for Godot…");
            }
            8 => end.main("Export .glb…"),
            _ => end.main(format!("Export {}…", name(k))),
        }
        // Drawn frame by frame, which takes a while: the card stays to show how far it is.
        if !matches!(k, 0 | 8) {
            end.stays();
        }
        k
    }

    /// Which clip, how big and how many frames a second.
    fn clip_rows(&mut self, ui: &mut egui::Ui, anims: &[(u32, String)], fmt: Option<Format>) {
        let Some(cur) = self.cur_anim().cloned().or_else(|| self.doc.as_ref().and_then(|d| d.anims.first().cloned())) else { return };
        prop_row(ui, "Clip", "", |ui| {
            ComboBox::from_id_salt("ex_clip").width(ui.available_width()).selected_text(&cur.name).show_ui(ui, |ui| {
                for (id, n) in anims {
                    if selectable_label(ui, cur.id == *id, n).clicked() {
                        self.anim = Some(*id);
                        self.t = 0.0;
                        self.dirty = true;
                    }
                }
            });
        });
        prop_row(ui, "Size", "Against the size of the rig. Smaller makes much smaller files that play more smoothly", |ui| {
            theme::segmented(ui, &mut self.sheet_scale, &SIZES)
        });
        prop_row(ui, "Other size", "", |ui| {
            // A preset's percentage is on its own button, so this field does not say it twice.
            let preset = |v: f64| SIZES.iter().any(|s| (v - f64::from(s.0)).abs() < 1e-3);
            ui.add_sized(
                [theme::size::NUMBER_W, theme::size::CONTROL],
                theme::drag_value(&mut self.sheet_scale)
                    .range(0.05..=4.0)
                    .speed(0.01)
                    .custom_formatter(move |v, _| if preset(v) { "None".into() } else { format!("{:.0}%", v * 100.0) })
                    .custom_parser(|s| s.trim_end_matches('%').trim().parse::<f64>().ok().map(|v| v / 100.0)),
            );
            if let Some((x0, y0, x1, y1)) = self.doc.as_ref().and_then(|d| export::anim_bounds(d, &cur)) {
                let (w, h) = (((x1 - x0) * self.sheet_scale).round(), ((y1 - y0) * self.sheet_scale).round());
                ui.label(RichText::new(format!("{w} × {h} px")).color(theme::TEXT_SECONDARY));
            }
        });
        let Some(f) = fmt else { return };
        let own = format!("As the clip ({:.0} fps)", cur.fps);
        prop_row(ui, "Frame rate", "Fewer frames a second make smaller files. The motion keeps its speed", |ui| {
            let shown = if self.ex.s.fps > 0.0 { format!("{:.0} fps", self.ex.s.fps) } else { own.clone() };
            ComboBox::from_id_salt("ex_fps").width(ui.available_width()).selected_text(shown).show_ui(ui, |ui| {
                selectable_value(ui, &mut self.ex.s.fps, 0.0, own.as_str());
                for r in [50.0f32, 30.0, 24.0, 15.0, 12.0, 10.0].into_iter().filter(|r| *r < cur.fps - 0.5) {
                    selectable_value(ui, &mut self.ex.s.fps, r, format!("{r:.0} fps"));
                }
            });
        });
        let (fps, frames) = export::anim_rate(&cur, f, &self.anim_opts());
        let most = f == Format::Gif && cur.fps > export::GIF_MAX_FPS && self.ex.s.fps <= 0.0;
        let most = if most { ", the most a GIF can show" } else { "" };
        tip(ui, &pl(format!("{frames} frame(s) at {fps:.0} fps{most}")));
    }

    fn model_rows(&mut self, ui: &mut egui::Ui, k: u8) {
        prop_row(
            ui,
            "Pixels per unit",
            "How many picture pixels make one engine unit: 100 means a 1000 px tall character is 10 units tall",
            |ui| ui.add(theme::drag_value(&mut self.ppu).range(1.0..=10000.0)),
        );
        let hard = "Hard edges instead of soft see-through ones: cheaper to draw, and no sorting trouble in the engine";
        theme::kit::switch(ui, &mut self.cutout, "Hard edges (cutout)", hard);
        if k == 0
            && let Some(other) = fx_layers::glb_warning(self, ui)
        {
            self.ex.s.kind = other;
        }
    }

    fn asset_rows(&mut self, ui: &mut egui::Ui, clips: usize) {
        if self.ex.asset.is_empty() {
            self.ex.asset = self.rig_name();
        }
        export_card::name_row(ui, &mut self.ex.asset, "rig");
        tip(ui, &format!("Every clip is saved ({clips}), at the size above. Rig assets saved so far: {}.", crate::rigasset::list().len()));
    }

    fn gif_options(&mut self, ui: &mut egui::Ui) {
        const EDGES: [(Edge, &str, &str); 4] = [
            (Edge::Hard, "Hard", "Crisp cut-out edges. Can look jaggy on soft lines"),
            (Edge::Dither, "Dithered", "Soft edges made of a fine dot pattern: looks smooth on any background"),
            (Edge::Matte, "Blended onto a colour", "The smoothest, when you know the background: a chat theme, a web page"),
            (Edge::Solid, "Solid background", "No see-through parts, everything over a colour. The smallest files"),
        ];
        let g = &mut self.ex.s.gif;
        let now = EDGES.iter().find(|e| e.0 == g.edge).unwrap_or(&EDGES[0]);
        prop_row(ui, "Edges", now.2, |ui| {
            ComboBox::from_id_salt("ex_edges").width(ui.available_width()).selected_text(now.1).show_ui(ui, |ui| {
                for (edge, name, what) in EDGES {
                    selectable_value(ui, &mut g.edge, edge, name).on_hover_text(what);
                }
            });
        });
        if matches!(g.edge, Edge::Hard | Edge::Matte) {
            let mut v = (f32::from(g.cut) / 255.0 * 100.0).round();
            let cut = theme::slider(&mut v, 1.0..=99.0).integer().suffix("%");
            if theme::slider_row(ui, "Cut at opacity", "Pixels less opaque than this become see-through", false, cut).changed() {
                g.cut = (v / 100.0 * 255.0).round() as u8;
            }
        }
        if matches!(g.edge, Edge::Matte | Edge::Solid) {
            colour_rows(ui, &mut g.matte, &PRESETS_GIF);
        }
        let mut n = f32::from(g.colours);
        let colours = theme::slider(&mut n, 8.0..=256.0).logarithmic(true).integer();
        if theme::slider_row(ui, "Colours", "Fewer colours make a smaller file", false, colours).changed() {
            g.colours = n.round() as u16;
        }
        let dither = "A fine dot pattern hides the steps in gradients, but makes the file bigger";
        theme::kit::switch(ui, &mut g.dither, "Dither colours", dither);
        theme::kit::switch(ui, &mut g.once, "Play once", "It stops at the end instead of starting again");
        tip(ui, "Big GIFs stutter in browsers and chats. Smaller ones: a lower size, 15 to 24 fps, fewer colours, no dither.");
    }

    fn video_options(&mut self, ui: &mut egui::Ui, f: Format) {
        if !Format::video_available_ui(f) {
            let found = crate::texgen::animenc::ffmpeg_found();
            ui.label(
                RichText::new(if found {
                    format!("Your ffmpeg has no {} encoder.", f.label())
                } else {
                    "Video export uses the free ffmpeg program, which is not installed.".into()
                })
                .color(crate::theme::WARNING),
            );
            tip(ui, crate::ffmpeg::install_hint());
            let (st, p, err) = crate::ffmpeg::download_state();
            ui.horizontal(|ui| {
                if crate::ffmpeg::CAN_DOWNLOAD {
                    match st { 1 => { ui.add(crate::theme::look::progress(p).desired_width(200.0).text(format!("Downloading ffmpeg {:.0}%", p * 100.0))); }
                        2 => { ui.spinner(); ui.label("Unpacking…"); }
                        _ => if crate::theme::btn(ui, "Download ffmpeg").on_hover_text("About 200 MB from github.com/BtbN/FFmpeg-Builds; only ffmpeg.exe and ffprobe.exe are kept, in Kiln's own folder").clicked() { crate::ffmpeg::download(ui.ctx()); } }
                }
                if crate::theme::btn(ui, "Check again").on_hover_text("Look for ffmpeg again after installing it").clicked() { crate::texgen::animenc::refresh_ffmpeg(); }
            });
            if st == 4 {
                crate::theme::failure(ui, "ffmpeg did not download.", &err);
            }
            if st == 3 {
                ui.label(RichText::new("ffmpeg is ready.").color(theme::SUCCESS));
            }
            return;
        }
        let v = &mut self.ex.s.vid;
        if f != Format::Mov {
            const QUALITY: [(u8, &str, &str); 3] = [
                (0, "Small", "Lower quality, a much smaller file"),
                (1, "Balanced", "Good for sharing"),
                (2, "Best", "Nearly no loss, big files"),
            ];
            prop_row(ui, "Quality", "", |ui| theme::segmented(ui, &mut v.quality, &QUALITY));
        }
        if f == Format::Mp4 {
            colour_rows(ui, &mut v.bg, &PRESETS_VIDEO);
        }
        if f == Format::Webm {
            tip(ui, "Some players, and Discord, show the see-through parts black.");
        }
    }

    /// How far the running export is.
    fn job_row(&mut self, ui: &mut egui::Ui) {
        let Some(j) = &self.ex.job else { return };
        ui.horizontal(|ui| {
            let (d, t) = (j.prog.done.load(Relaxed), j.prog.total.load(Relaxed));
            if j.picking.load(Relaxed) {
                ui.spinner();
                ui.label("Choose where to save…");
            } else if j.prog.encoding.load(Relaxed) {
                ui.spinner();
                ui.label(format!("Writing {}…", j.label));
            } else {
                let part = if t > 0 { d as f32 / t as f32 } else { 0.0 };
                ui.add(theme::look::progress(part).desired_width(PROGRESS_W).text(format!("Frame {d} of {t}")));
            }
            if theme::btn(ui, "Cancel").clicked() {
                j.prog.cancel.store(true, Relaxed);
            }
        });
    }

    /// The last export of this file, made again after each save when wanted.
    fn again_row(&mut self, ui: &mut egui::Ui) {
        let Some(t) = self.doc.as_ref().and_then(|d| d.ext.export_to.clone()) else { return };
        let file = std::path::Path::new(&t.dest).file_name().map(|f| f.to_string_lossy().to_string());
        let dest = if t.kind == 10 { "the Kiln asset".to_string() } else { file.unwrap_or_else(|| t.dest.clone()) };
        ui.horizontal_wrapped(|ui| {
            let mut on = t.on_save;
            let label = format!("Export {} to {dest} again after each save", name(t.kind));
            if theme::kit::checkbox(ui, &mut on, label).on_hover_text(&t.dest).changed() {
                if let Some(x) = self.doc.as_mut().and_then(|d| d.ext.export_to.as_mut()) {
                    x.on_save = on;
                }
                self.commit();
            }
            if theme::icon_btn(ui, "delete", "Forget this export").clicked() {
                if let Some(d) = self.doc.as_mut() {
                    d.ext.export_to = None;
                }
                forget_export();
                self.commit();
            }
        });
    }

    pub(super) fn start_export(&mut self, kind: u8) {
        if self.ex.job.is_some() {
            self.status = "An export is already running".into();
            return;
        }
        let Some(doc) = &self.doc else { return };
        let clip = self.cur_anim().or_else(|| doc.anims.first()).map(|a| a.name.clone()).unwrap_or_default();
        self.ex.used = Used {
            clip,
            scale: self.sheet_scale,
            frame_rate: self.ex.s.fps,
            asset: self.ex.asset.clone(),
            ppu: self.ppu,
            cutout: self.cutout,
        };
        if kind == 0 || kind == 8 {
            self.start_model_export(kind);
            return;
        }
        if kind == 10 {
            let snap = Arc::new(RigSnap::new(&self.gpu, doc));
            let rec = self.ex.rec.clone();
            let name = Some(self.ex.asset.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| self.rig_name());
            let scale = self.sheet_scale;
            let prog = Arc::new(export::Progress::default());
            let picking = Arc::new(AtomicBool::new(false));
            let (tx, rx) = mpsc::channel();
            let (p2, ctx) = (prog.clone(), self.ectx.clone());
            self.ex.job = Some(Job::new(name.clone(), prog, picking, rx));
            if cfg!(test) {
                self.ex.job = None;
                return;
            }
            std::thread::spawn(move || {
                let r = snap.with(|_, d, c| crate::rigasset::bake(c, d, &name, scale, Some(&p2))).map(|a| {
                    if let Ok(mut r) = rec.lock() {
                        *r = Some(Wrote { kind: 10, ..Default::default() });
                    }
                    crate::util::text::pl(format!(
                        "Saved the Kiln asset '{}' ({} clip(s), {} × {} px frame(s)): add it in Level (Add > Rig sprite){}",
                        a.name,
                        a.clips.len(),
                        a.fw,
                        a.fh,
                        if crate::suite::reachable("scenes") { " or Scenes" } else { "" }
                    ))
                });
                let _ = tx.send(r);
                if let Some(c) = &ctx {
                    c.request_repaint();
                }
            });
            return;
        }
        if kind == 9 {
            let snap = Arc::new(RigSnap::new(&self.gpu, doc));
            let file = format!("{}.psd", export::slug(&self.rig_name()));
            let (forced, rec) = (self.ex.forced.take(), self.ex.rec.clone());
            let prog = Arc::new(export::Progress::default());
            let picking = Arc::new(AtomicBool::new(true));
            let (tx, rx) = mpsc::channel();
            let (pk2, ctx) = (picking.clone(), self.ectx.clone());
            self.ex.job = Some(Job::new(name(kind).to_string(), prog, picking, rx));
            if cfg!(test) {
                self.ex.job = None;
                return;
            }
            std::thread::spawn(move || {
                let r = (|| -> anyhow::Result<String> {
                    let Some(path) = forced.or_else(|| {
                        crate::ui::files::Dialog::new().set_title("Export").set_file_name(&file).add_filter("PSD", &["psd"]).save_file()
                    }) else {
                        return Err(anyhow::anyhow!(""));
                    };
                    pk2.store(false, Relaxed);
                    if let Some(c) = &ctx {
                        c.request_repaint();
                    }
                    let (bytes, note) = snap.with(|g, d, _| export::psd_layers(g, d))?;
                    crate::util::files::save_file(&path, &bytes).map_err(|e| anyhow::anyhow!("Write failed: {e}"))?;
                    if let Ok(mut r) = rec.lock() {
                        *r = Some(Wrote { kind: 9, to: path.clone(), ..Default::default() });
                    }
                    Ok(format!("Exported {}{}", path.display(), if note.is_empty() { String::new() } else { format!(" - {note}") }))
                })();
                let _ = tx.send(r);
                if let Some(c) = &ctx {
                    c.request_repaint();
                }
            });
            return;
        }
        let Some(a) = self.cur_anim().cloned().or_else(|| doc.anims.first().cloned()) else {
            self.status = "Create an animation first (Animate mode, then move something)".into();
            return;
        };
        let base = export::slug(&a.name);
        let (file, ext) = match kind {
            1 => (format!("{base}_sheet.zip"), "zip"),
            2 => (format!("{base}_frames.zip"), "zip"),
            4 => (format!("{base}.apng"), "apng"),
            k => {
                let f = fmt_of(k).unwrap_or(Format::Gif);
                (format!("{base}.{}", f.ext()), f.ext())
            }
        };
        let snap = Arc::new(RigSnap::new(&self.gpu, doc));
        let (scale, o, aid) = (self.sheet_scale, self.anim_opts(), a.id);
        let prog = Arc::new(export::Progress::default());
        let picking = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::channel();
        let (p2, pk2, ctx) = (prog.clone(), picking.clone(), self.ectx.clone());
        let (forced, rec) = (self.ex.forced.take(), self.ex.rec.clone());
        self.ex.job = Some(Job::new(name(kind).to_string(), prog, picking, rx));
        if cfg!(test) {
            self.ex.job = None;
            return;
        }
        std::thread::spawn(move || {
            let r = (|| -> anyhow::Result<String> {
                let Some(path) = forced.or_else(|| {
                    crate::ui::files::Dialog::new()
                        .set_title("Export")
                        .set_file_name(&file)
                        .add_filter(ext.to_uppercase(), &[ext])
                        .save_file()
                }) else {
                    return Err(anyhow::anyhow!(""));
                };
                pk2.store(false, Relaxed);
                if let Some(c) = &ctx {
                    c.request_repaint();
                }
                let (_, bytes, note) = snap.with(|g, d, c| {
                    let an = d.anims.iter().find(|x| x.id == aid).cloned();
                    match kind {
                        1 | 2 => export::sheet_p(g, c, d, an.as_ref(), scale, kind == 2, Some(&p2)),
                        k => export::anim_image_with(c, d, an.as_ref(), scale, fmt_of(k).unwrap_or(Format::Gif), &o, Some(&p2)),
                    }
                })?;
                crate::util::files::save_file(&path, &bytes).map_err(|e| anyhow::anyhow!("Write failed: {e}"))?;
                if let Ok(mut r) = rec.lock() {
                    *r = Some(Wrote { kind, to: path.clone(), ..Default::default() });
                }
                Ok(format!("Exported {} - {note}", path.display()))
            })();
            let _ = tx.send(r);
            if let Some(c) = &ctx {
                c.request_repaint();
            }
        });
    }
    /// The model for a game engine: `.glb` alone (8), or with the Godot scene and sounds into a folder (0).
    fn start_model_export(&mut self, kind: u8) {
        let Some(doc) = &self.doc else { return };
        let snap = Arc::new(RigSnap::new(&self.gpu, doc));
        let (ppu, cutout) = (self.ppu, self.cutout);
        let (forced, rec) = (self.ex.forced.take(), self.ex.rec.clone());
        let (own, me) = (export::slug(&self.rig_name()), crate::modules::project_path().map(|p| p.display().to_string()));
        let written = self.ex.names.clone();
        let prog = Arc::new(export::Progress::default());
        prog.encoding.store(true, Relaxed);
        let picking = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::channel();
        let (p2, pk2, ctx) = (prog.clone(), picking.clone(), self.ectx.clone());
        self.ex.job = Some(Job::new(name(kind).to_string(), prog, picking, rx));
        if cfg!(test) {
            self.ex.job = None;
            return;
        }
        std::thread::spawn(move || {
            let r = (|| -> anyhow::Result<String> {
                let stopped = || p2.cancel.load(Relaxed);
                let dialog = crate::ui::files::Dialog::new();
                let picked = forced.or_else(|| {
                    if kind == 0 {
                        dialog.set_title("Save the Godot export into this folder").export_folder()
                    } else {
                        dialog.set_title("Export").set_file_name(format!("{own}.glb")).add_filter("GLB", &["glb"]).save_file()
                    }
                });
                let Some(to) = picked else {
                    return Err(anyhow::anyhow!(""));
                };
                pk2.store(false, Relaxed);
                if let Some(c) = &ctx {
                    c.request_repaint();
                }
                // The folder says what the files are called: another rig can have taken the name there.
                let model = if kind == 0 {
                    let (all, folder) = (known_exports(), to.display().to_string());
                    let others: Vec<&str> =
                        all.iter().filter(|(rig, _)| Some(*rig) != me.as_ref()).filter_map(|(_, r)| r.name_in(&folder)).collect();
                    let before = me.as_ref().and_then(|rig| all.get(rig)).and_then(|r| r.name_in(&folder));
                    let mine = written.get(&folder).map(String::as_str).or(before);
                    let exists = |name: &str| ["glb", "tscn"].iter().any(|ext| to.join(format!("{name}.{ext}")).exists());
                    model_name(&others, mine, &own, exists)
                } else {
                    own
                };
                let ((name, bytes, note), sounds) = snap.with(|g, d, _| {
                    let glb = if kind == 0 { export::glb } else { export::glb_plain };
                    Ok((glb(g, d, &model, ppu, cutout)?, export::sfx_files(d, &model)))
                })?;
                if stopped() {
                    return Err(anyhow::anyhow!("cancelled"));
                }
                let failed = |what: &str, e: std::io::Error| anyhow::anyhow!("Write failed for {what}: {e}");
                let done = if kind == 0 {
                    let scene = export::godot_scene(&name, &export::res_path(&to)).into_bytes();
                    let imp = format!("{name}.import");
                    let cleared = export::rig_import_cleared(std::fs::read_to_string(to.join(&imp)).ok().as_deref());
                    let mut files = vec![(name.clone(), bytes), (format!("{model}.tscn"), scene)];
                    files.extend(sounds);
                    files.extend(cleared.map(|t| (imp, t.into_bytes())));
                    let mut done = vec![];
                    for (n, b) in &files {
                        let path = to.join(n);
                        if let Some(d) = path.parent() {
                            let _ = std::fs::create_dir_all(d);
                        }
                        crate::util::files::save_file(&path, b).map_err(|e| failed(n, e))?;
                        done.push(n.clone());
                    }
                    format!("Exported {} to {} - {note}", done.join(" + "), to.display())
                } else {
                    crate::util::files::save_file(&to, &bytes).map_err(|e| failed(&name, e))?;
                    format!("Exported {} - {note}", to.display())
                };
                if let Ok(mut r) = rec.lock() {
                    *r = Some(Wrote { kind, to, model });
                }
                Ok(done)
            })();
            let _ = tx.send(r);
            if let Some(c) = &ctx {
                c.request_repaint();
            }
        });
    }
    pub(super) fn record_export(&mut self) {
        let Some(Wrote { kind, to: p, model }) = self.ex.rec.lock().ok().and_then(|mut r| r.take()) else { return };
        if crate::ui::files::inbox::holds(&p) {
            return;
        }
        let Some(d) = self.doc.as_mut() else { return };
        let on = d.ext.export_to.as_ref().is_none_or(|t| t.on_save);
        let t = super::ext::ExportTo { kind, dest: p.display().to_string(), on_save: on };
        if kind == 0 {
            self.ex.names.insert(t.dest.clone(), model);
        }
        remember_export(&t, &self.ex.used, &self.ex.names);
        if d.ext.export_to.as_ref() != Some(&t) {
            d.ext.export_to = Some(t);
            self.commit();
        }
    }
    pub(super) fn reexport_after_save(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            if d.ext.export_to.is_none() {
                d.ext.export_to = remembered_export().and_then(|r| r.to);
            }
        }
        let Some(t) = self.doc.as_ref().and_then(|d| d.ext.export_to.clone()).filter(|t| t.on_save) else { return };
        if self.ex.job.is_some() {
            return;
        }
        if t.kind != 10 {
            let p = std::path::PathBuf::from(&t.dest);
            if !(if t.kind == 0 { p.is_dir() } else { p.parent().is_some_and(|d| d.is_dir()) }) {
                crate::modules::notify(crate::modules::Level::Warn, format!("Not re-exported: {} no longer exists", t.dest));
                return;
            }
            self.ex.forced = Some(p);
        }
        // Made as it was the last time, whatever the tab shows now.
        let back = (self.anim, self.sheet_scale, self.ex.s.fps, self.ex.asset.clone(), self.ppu, self.cutout);
        if let Some(u) =
            remembered_export().filter(|r| r.to.as_ref().is_some_and(|to| to.kind == t.kind && to.dest == t.dest)).map(|r| r.used)
        {
            let clip = self.doc.as_ref().and_then(|d| d.anims.iter().find(|a| a.name == u.clip)).map(|a| a.id);
            // Another clip must not be written over the one that was exported.
            if (1..=7).contains(&t.kind) && clip.is_none() && !u.clip.is_empty() {
                self.ex.forced = None;
                let text = format!("Not re-exported: this rig has no clip \"{}\" any more. Export again to pick another", u.clip);
                crate::modules::notify(crate::modules::Level::Warn, text);
                return;
            }
            self.anim = clip.or(self.anim);
            if u.scale > 0.0 {
                (self.sheet_scale, self.ex.s.fps) = (u.scale, u.frame_rate);
                (self.ppu, self.cutout) = (u.ppu, u.cutout);
                self.ex.asset = u.asset;
            }
        }
        self.start_export(t.kind);
        if let Some(job) = &mut self.ex.job {
            job.after_save = true;
        }
        self.ex.forced = None;
        (self.anim, self.sheet_scale, self.ex.s.fps, self.ex.asset, self.ppu, self.cutout) = back;
    }
    pub(super) fn poll_export(&mut self) {
        let Some(j) = &self.ex.job else { return };
        match j.rx.try_recv() {
            Ok(r) => {
                let from_card = !j.after_save;
                self.ex.job = None;
                match r {
                    Ok(m) => {
                        if let Some(ctx) = self.ectx.as_ref().filter(|_| from_card) {
                            export_card::close(ctx, CARD);
                        }
                        crate::modules::notify(crate::modules::Level::Success, m.clone());
                        self.status = m;
                    }
                    Err(e) if e.to_string().is_empty() => {}
                    Err(e) if e.to_string().contains("cancelled") => self.status = "Export cancelled".into(),
                    Err(e) => {
                        let m = format!("Export failed: {e}");
                        crate::modules::notify(crate::modules::Level::Error, m.clone());
                        self.status = m;
                    }
                }
            }
            Err(mpsc::TryRecvError::Empty) => {
                if let Some(c) = &self.ectx {
                    c.request_repaint_after(std::time::Duration::from_millis(120));
                }
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.ex.job = None;
                self.status = "Export stopped unexpectedly".into();
            }
        }
    }
}

impl Remembered {
    /// The names it has in all folders, with the one an older version did not write down.
    fn all_names(&self) -> Names {
        let folder = self.to.as_ref().map(|to| to.dest.clone());
        let older = folder.and_then(|folder| Some((folder.clone(), self.name_in(&folder)?.to_string())));
        older.into_iter().chain(self.names.clone()).collect()
    }
}
fn exports_file() -> Option<std::path::PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("rig_exports.json"))
}
fn exports() -> std::collections::BTreeMap<String, Remembered> {
    exports_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn write_exports(m: &std::collections::BTreeMap<String, Remembered>) {
    if let (Some(f), Ok(b)) = (exports_file(), serde_json::to_vec_pretty(m)) {
        let _ = crate::util::files::save_file(f, b);
    }
}
/// The remembered exports of the rigs that are still there.
fn known_exports() -> std::collections::BTreeMap<String, Remembered> {
    let mut all = exports();
    all.retain(|rig, _| std::path::Path::new(rig).is_file());
    all
}
/// What the files of a Godot export into a folder are called. A rig keeps the name it has there (`mine`), so that scenes
/// with it go on working. A new one is called `own`, with a number when that is another rig's (`others`) or a file there
/// that this rig did not write (`exists`).
fn model_name(others: &[&str], mine: Option<&str>, own: &str, exists: impl Fn(&str) -> bool) -> String {
    // As Windows sees file names: Hero and hero are one.
    let free = |name: &str| !others.iter().any(|t| t.to_lowercase() == name.to_lowercase());
    if let Some(name) = mine.filter(|name| free(name)) {
        return name.to_string();
    }
    let numbered = (2..).map(|n| format!("{own}_{n}"));
    std::iter::once(own.to_string()).chain(numbered).find(|name| free(name) && !exists(name)).unwrap_or_default()
}
fn remember_export(t: &super::ext::ExportTo, used: &Used, names: &Names) {
    let Some(p) = crate::modules::project_path() else { return };
    let mut m = exports();
    let rig = p.display().to_string();
    let mut all = m.remove(&rig).map(|r| r.all_names()).unwrap_or_default();
    all.extend(names.clone());
    m.insert(rig, Remembered { to: Some(t.clone()), used: used.clone(), names: all });
    write_exports(&m);
}
fn forget_export() {
    let Some(p) = crate::modules::project_path() else { return };
    let mut m = exports();
    if let Some(r) = m.get_mut(&p.display().to_string()) {
        *r = Remembered { to: None, used: Used::default(), names: r.all_names() };
        write_exports(&m);
    }
}
fn remembered_export() -> Option<Remembered> {
    exports().remove(&crate::modules::project_path()?.display().to_string())
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/rig/tabs/rig2d/exportui/tests.rs"]
mod tests;
