use super::*;
use crate::texgen::animenc::{Edge, GifOpts, VideoOpts};
use egui::{Align2, FontId, RichText, Sense};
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
}
pub struct ExportUi {
    pub open: bool,
    pub s: Saved,
    saved: Saved,
    job: Option<Job>,
    pub asset: String,
    pub forced: Option<std::path::PathBuf>,
    pub rec: Arc<std::sync::Mutex<Option<(u8, std::path::PathBuf)>>>,
}
impl Default for ExportUi {
    fn default() -> Self {
        let s = load();
        ExportUi { open: false, s, saved: s, job: None, asset: String::new(), forced: None, rec: Default::default() }
    }
}
fn load() -> Saved {
    qa::prefs_json().and_then(|v| v.get("export").cloned()).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

const LIST: [(&str, &[(u8, &str)]); 5] = [
    ("Game engine", &[(0, "export"), (8, "export")]),
    ("Kiln", &[(10, "assets")]),
    ("Images", &[(1, "dope"), (2, "layers"), (9, "layers")]),
    ("Animated", &[(3, "play"), (4, "play")]),
    ("Video", &[(5, "play"), (6, "play"), (7, "play")]),
];
const SIZES: [f32; 3] = [0.25, 0.5, 1.0];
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
fn name(k: u8) -> String {
    match k {
        0 => "Godot model (.glb)".into(),
        8 => "glTF model (.glb)".into(),
        1 => "Sprite sheet + .tres".into(),
        2 => "PNG frames".into(),
        9 => "Layered PSD".into(),
        10 if crate::suite::reachable("scenes") => "Kiln asset (Level, Scenes)".into(),
        10 => "Kiln asset (Level)".into(),
        3 => "GIF".into(),
        4 => "APNG".into(),
        5 => "MP4 video".into(),
        6 => "WebM video".into(),
        _ => "MOV video (ProRes)".into(),
    }
}
fn about(k: u8) -> &'static str {
    match k {
        0 => "Skeleton, mesh deforms, clips and sounds in one .glb, saved into a folder with a ready-to-drag scene.",
        8 => "A standard .glb for Blender, Unity, Unreal or three.js: meshes, skin, cameras and clips, no Godot extras.",
        1 => "Every frame on one sheet image, plus the data to play it (Godot SpriteFrames .tres).",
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
        3 => "Plays everywhere (chats, forums, browsers). Only 256 colours and on / off transparency: pick how the edges look below.",
        4 => "Like a GIF with full colour and soft transparency. Plays in browsers; most chat apps show only the first frame.",
        5 => "H.264: plays everywhere, no transparency (a background colour fills it).",
        6 => "VP9 with transparency: plays in browsers and video editors.",
        _ => "ProRes 4444 with transparency, for video editors. Large files.",
    }
}
fn row(ui: &mut egui::Ui, glyph: &str, text: &str, on: bool, enabled: bool) -> egui::Response {
    let (rect, resp) = crate::theme::kit::hand_drawn(
        ui,
        vec2(ui.available_width(), 26.0),
        if enabled { Sense::click() } else { Sense::hover() },
        "Export option",
    );
    let p = ui.painter();
    let hot = resp.hovered() && enabled;
    if on {
        p.rect_filled(rect, 3.0, theme::ACCENT_FILL);
        p.rect_stroke(rect, 3.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
    } else if hot {
        p.rect_filled(rect, 3.0, theme::CONTROL);
    }
    let col = if !enabled {
        theme::TEXT_MUTED
    } else if on || hot {
        crate::theme::TEXT
    } else {
        theme::TEXT
    };
    theme::glyph(p, glyph, pos2(rect.min.x + 14.0, rect.center().y), col);
    p.text(pos2(rect.min.x + 30.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(crate::theme::text::BODY), col);
    resp
}
fn head(ui: &mut egui::Ui, t: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(t).size(crate::theme::text::BODY).strong().color(theme::TEXT_SECONDARY));
}
fn tip(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).small().color(theme::TEXT_MUTED));
}
fn colour(ui: &mut egui::Ui, c: &mut [u8; 3]) -> bool {
    let mut x = Color32::from_rgb(c[0], c[1], c[2]);
    let r = crate::theme::kit::color_edit_button_srgba(ui, &mut x).changed();
    if r {
        *c = [x.r(), x.g(), x.b()];
    }
    r
}

impl Rig2d {
    pub(super) fn open_export(&mut self) {
        self.ex.open = !self.ex.open;
    }
    fn anim_opts(&self) -> export::AnimOpts {
        export::AnimOpts { fps: (self.ex.s.fps > 0.0).then_some(self.ex.s.fps), gif: self.ex.s.gif, vid: self.ex.s.vid }
    }
    pub(super) fn save_prefs(&self) {
        let Some(p) = qa::prefs_path() else { return };
        let _ = std::fs::create_dir_all(p.parent().unwrap_or(&p));
        let _ = std::fs::write(p, serde_json::json!({ "simple": self.qa.simple, "export": self.ex.s }).to_string());
    }

    pub(super) fn export_window(&mut self, ctx: &egui::Context) {
        self.poll_export();
        if !self.ex.open {
            return;
        }
        let mut open = true;
        // Keep the whole window on screen: a long page scrolls inside it.
        let room = ctx.content_rect().shrink(crate::theme::size::GAP_L);
        egui::Window::new(RichText::new("Export").font(FontId::new(crate::theme::text::HEADING, theme::semibold())))
            .id(egui::Id::unique("rig2d_export"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(room.center())
            .constrain_to(room)
            .show(ctx, |ui| {
                // Not the window's own vscroll: that opens at egui's default height instead of the content's.
                let tallest = room.height() - 48.0; // less the title bar and frame
                egui::ScrollArea::vertical().max_height(tallest).min_scrolled_height(tallest).auto_shrink([true, true]).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(190.0);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for (g, items) in LIST {
                                head(ui, g);
                                for (k, gl) in items.iter() {
                                    let vid_missing = matches!(k, 5..=7) && !fmt_of(*k).is_some_and(Format::video_available_ui);
                                    let label = if vid_missing { format!("{}  ·  needs ffmpeg", name(*k)) } else { name(*k) };
                                    if row(ui, gl, &label, self.ex.s.kind == *k, true).clicked() {
                                        self.ex.s.kind = *k;
                                    }
                                }
                            }
                        });
                        // Space, not `ui.separator`: that one takes all the height there is and stretches the window with it.
                        ui.add_space(crate::theme::size::GAP_L);
                        ui.vertical(|ui| {
                            ui.set_width(380.0);
                            self.export_options(ui);
                        });
                    })
                });
            });
        if !open {
            self.ex.open = false;
        }
        if self.ex.s != self.ex.saved {
            self.ex.saved = self.ex.s;
            self.save_prefs();
        }
    }

    fn export_options(&mut self, ui: &mut egui::Ui) {
        let k = self.ex.s.kind;
        let fmt = fmt_of(k);
        ui.label(RichText::new(name(k)).font(FontId::new(crate::theme::text::HEADING, theme::semibold())).color(theme::TEXT));
        ui.label(RichText::new(about(k)).color(theme::TEXT_SECONDARY));
        ui.add_space(4.0);
        let Some(doc) = &self.doc else {
            tip(ui, "Open a file first.");
            return;
        };
        let anims: Vec<(u32, String)> = doc.anims.iter().map(|a| (a.id, a.name.clone())).collect();
        if !matches!(k, 0 | 8) {
            if anims.is_empty() {
                tip(ui, "No animation yet: switch to Animate (Tab) and move something first.");
                return;
            }
            let cur = self.cur_anim().cloned().or_else(|| self.doc.as_ref().and_then(|d| d.anims.first().cloned())).unwrap();
            egui::Grid::new("ex_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Clip");
                crate::theme::kit::ComboBox::from_id_salt("ex_clip").width(200.0).selected_text(&cur.name).show_ui(ui, |ui| {
                    for (id, n) in &anims {
                        if crate::theme::kit::selectable_label(ui, cur.id == *id, n).clicked() {
                            self.anim = Some(*id);
                            self.t = 0.0;
                            self.dirty = true;
                        }
                    }
                });
                ui.end_row();
                let b = self.doc.as_ref().and_then(|d| export::anim_bounds(d, &cur));
                ui.label("Size").on_hover_text("Output size relative to the document. Smaller = much smaller files and smoother playback");
                ui.horizontal(|ui| {
                    for v in SIZES {
                        if crate::theme::kit::selectable_label(ui, (self.sheet_scale - v).abs() < 1e-3, format!("{:.0}%", v * 100.0))
                            .clicked()
                        {
                            self.sheet_scale = v;
                        }
                    }
                    // A preset's percentage is on its own button, so the field beside them reads "Other" instead of
                    // saying it twice. Its width is fixed, so nothing shifts as the text changes.
                    ui.add_sized(
                        [crate::theme::size::NUMBER_W, crate::theme::size::CONTROL],
                        crate::theme::drag_value(&mut self.sheet_scale)
                            .range(0.05..=4.0)
                            .speed(0.01)
                            .custom_formatter(|v, _| {
                                if SIZES.iter().any(|s| (v - f64::from(*s)).abs() < 1e-3) {
                                    "Other".into()
                                } else {
                                    format!("{:.0}%", v * 100.0)
                                }
                            })
                            .custom_parser(|s| s.trim_end_matches('%').trim().parse::<f64>().ok().map(|v| v / 100.0)),
                    );
                    if let Some((x0, y0, x1, y1)) = b {
                        ui.label(
                            RichText::new(format!(
                                "{} x {} px",
                                ((x1 - x0) * self.sheet_scale).round(),
                                ((y1 - y0) * self.sheet_scale).round()
                            ))
                            .color(theme::ACCENT),
                        );
                    }
                });
                ui.end_row();
                if let Some(f) = fmt {
                    ui.label("Frame rate").on_hover_text("Fewer frames per second = smaller files. The motion keeps its real speed");
                    let (fps, nf) = export::anim_rate(&cur, f, &self.anim_opts());
                    ui.horizontal(|ui| {
                        crate::theme::kit::ComboBox::from_id_salt("ex_fps")
                            .width(120.0)
                            .selected_text(if self.ex.s.fps > 0.0 {
                                format!("{:.0} fps", self.ex.s.fps)
                            } else {
                                format!("Clip ({:.0} fps)", cur.fps)
                            })
                            .show_ui(ui, |ui| {
                                crate::theme::kit::selectable_value(ui, &mut self.ex.s.fps, 0.0, format!("Clip ({:.0} fps)", cur.fps));
                                for r in [50.0f32, 30.0, 24.0, 15.0, 12.0, 10.0] {
                                    if r < cur.fps - 0.5 {
                                        crate::theme::kit::selectable_value(ui, &mut self.ex.s.fps, r, format!("{r:.0} fps"));
                                    }
                                }
                            });
                        ui.label(RichText::new(format!("{nf} frames at {fps:.0} fps")).color(theme::TEXT_SECONDARY));
                    });
                    ui.end_row();
                    if f == Format::Gif && cur.fps > export::GIF_MAX_FPS && self.ex.s.fps <= 0.0 {
                        ui.label("");
                        tip(ui, "GIFs top out at 50 fps (viewers slow faster ones down), so this exports at 50.");
                        ui.end_row();
                    }
                }
            });
        }
        match k {
            0 | 8 => {
                head(ui, "MODEL");
                ui.horizontal(|ui| {
                    ui.label("Pixels per unit")
                        .on_hover_text("How many image pixels make one engine unit: 100 means a 1000 px tall character is 10 units tall");
                    ui.add(crate::theme::drag_value(&mut self.ppu).range(1.0..=10000.0));
                });
                crate::forge_ui::toggle(
                    ui,
                    &mut self.cutout,
                    "Hard edges (cutout)",
                    "Alpha-tested hard edges instead of smooth blended transparency (cheaper, no sorting issues in the engine)",
                );
                if k == 0 {
                    if let Some(r) = fx_layers::glb_warning(self, ui) {
                        self.ex.s.kind = r;
                    }
                }
            }
            10 => {
                head(ui, "ASSET");
                let nclips = self.doc.as_ref().map_or(0, |d| d.anims.len());
                if self.ex.asset.is_empty() {
                    self.ex.asset = self
                        .doc
                        .as_ref()
                        .and_then(|d| d.ext.source.as_ref())
                        .and_then(|p| std::path::Path::new(&p.path).file_stem().and_then(|s| s.to_str()).map(String::from))
                        .unwrap_or_else(|| "rig".into());
                }
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut self.ex.asset).desired_width(200.0));
                });
                let n = crate::rigasset::list().len();
                tip(ui, &format!("Every clip is saved ({nclips} clips), at the size above. {n} rig asset(s) saved so far."));
            }
            1 => tip(ui, "A zip with the sheet PNG, a JSON frame list and a Godot SpriteFrames .tres."),
            3 => self.gif_options(ui),
            5..=7 => self.video_options(ui, fmt.unwrap()),
            _ => {}
        }
        ui.add_space(10.0);
        ui.separator();
        self.export_footer(ui);
    }

    fn gif_options(&mut self, ui: &mut egui::Ui) {
        let g = &mut self.ex.s.gif;
        head(ui, "EDGES");
        for (e, t, d) in [
            (Edge::Hard, "Hard", "Crisp cut-out edges. Can look jaggy on soft lines"),
            (Edge::Dither, "Dithered", "Soft edges made of a fine dot pattern: looks smooth on any background"),
            (
                Edge::Matte,
                "Matte colour",
                "Soft edges blended onto a colour: smoothest, when you know the background (a chat theme, a web page)",
            ),
            (Edge::Solid, "Solid background", "No transparency, everything over a colour. Smallest files"),
        ] {
            ui.horizontal(|ui| {
                crate::theme::kit::radio_value(ui, &mut g.edge, e, t);
                ui.label(RichText::new(d).small().color(theme::TEXT_MUTED));
            });
        }
        if matches!(g.edge, Edge::Hard | Edge::Matte) {
            let mut v = g.cut as f32 / 255.0 * 100.0;
            ui.horizontal(|ui| {
                ui.label("Cut at").on_hover_text("Pixels less opaque than this become transparent");
                if ui.add(crate::theme::slider(&mut v, 1.0..=99.0).suffix("% opacity")).changed() {
                    g.cut = (v / 100.0 * 255.0).round() as u8;
                }
            });
        }
        if matches!(g.edge, Edge::Matte | Edge::Solid) {
            ui.horizontal(|ui| {
                ui.label(if g.edge == Edge::Solid { "Background" } else { "Matte colour" });
                colour(ui, &mut g.matte);
                for (n, c) in [("White", [255u8, 255, 255]), ("Black", [0, 0, 0]), ("Discord dark", [49, 51, 56])] {
                    if crate::theme::small(ui, n).clicked() {
                        g.matte = c;
                    }
                }
            });
        }
        head(ui, "COLOURS");
        ui.horizontal(|ui| {
            let mut n = g.colours as f32;
            if ui
                .add(crate::theme::slider(&mut n, 8.0..=256.0).logarithmic(true).integer().suffix(" colours"))
                .on_hover_text("Fewer colours = smaller file")
                .changed()
            {
                g.colours = n.round() as u16;
            }
        });
        crate::forge_ui::toggle(
            ui,
            &mut g.dither,
            "Dither colours",
            "A fine dot pattern hides colour banding in gradients, but makes the file bigger",
        );
        crate::forge_ui::toggle(ui, &mut g.once, "Play once (no loop)", "");
        ui.add_space(4.0);
        tip(
            ui,
            "Big GIFs stutter in browsers and chat apps. To shrink one: lower the size, use 15-24 fps, fewer colours, Dither off, or a solid background.",
        );
    }

    fn video_options(&mut self, ui: &mut egui::Ui, f: Format) {
        if !Format::video_available_ui(f) {
            head(ui, "FFmpeg needed");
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
                    match st { 1 => { ui.add(egui::ProgressBar::new(p).desired_width(200.0).text(format!("Downloading ffmpeg {:.0}%", p * 100.0))); }
                        2 => { ui.spinner(); ui.label("Unpacking…"); }
                        _ => if ui.add(crate::theme::kit::Button::new(RichText::new("Download ffmpeg").strong().color(crate::theme::TEXT)).fill(theme::ACCENT_FILL).stroke(Stroke::new(1.0, theme::ACCENT))).on_hover_text("About 200 MB from github.com/BtbN/FFmpeg-Builds; only ffmpeg.exe and ffprobe.exe are kept, in Kiln's own folder").clicked() { crate::ffmpeg::download(ui.ctx()); } }
                }
                if crate::theme::btn(ui, "Check again").on_hover_text("Look for ffmpeg again after installing it").clicked() { crate::texgen::animenc::refresh_ffmpeg(); }
            });
            if st == 4 {
                ui.label(RichText::new(format!("Download failed: {err}")).color(crate::theme::DANGER));
            }
            if st == 3 {
                ui.label(RichText::new("ffmpeg is ready.").color(theme::ACCENT));
            }
            return;
        }
        head(ui, "VIDEO");
        let v = &mut self.ex.s.vid;
        if f != Format::Mov {
            ui.horizontal(|ui| {
                ui.label("Quality");
                for (q, t, d) in [
                    (0u8, "Small file", "Lower quality, much smaller"),
                    (1, "Balanced", "Good for sharing"),
                    (2, "Best", "Near lossless, big files"),
                ] {
                    crate::theme::kit::selectable_value(ui, &mut v.quality, q, t).on_hover_text(d);
                }
            });
        }
        if f == Format::Mp4 {
            ui.horizontal(|ui| {
                ui.label("Background");
                colour(ui, &mut v.bg);
                for (n, c) in [("Black", [0u8, 0, 0]), ("White", [255, 255, 255]), ("Green screen", [0, 177, 64])] {
                    if crate::theme::small(ui, n).clicked() {
                        v.bg = c;
                    }
                }
            });
        }
        if f == Format::Webm {
            tip(ui, "Keeps transparency. Some players (and Discord) show the transparent parts black.");
        }
    }

    fn export_footer(&mut self, ui: &mut egui::Ui) {
        if let Some(j) = &self.ex.job {
            ui.horizontal(|ui| {
                let (d, t) = (j.prog.done.load(Relaxed), j.prog.total.load(Relaxed));
                if j.picking.load(Relaxed) {
                    ui.spinner();
                    ui.label("Choose where to save…");
                } else if j.prog.encoding.load(Relaxed) {
                    ui.spinner();
                    ui.label(format!("Encoding {}…", j.label));
                } else {
                    ui.add(
                        egui::ProgressBar::new(if t > 0 { d as f32 / t as f32 } else { 0.0 })
                            .desired_width(250.0)
                            .text(format!("Rendering {d} / {t} frames")),
                    );
                }
                if crate::theme::btn(ui, "Cancel").clicked() {
                    j.prog.cancel.store(true, Relaxed);
                }
            });
            return;
        }
        let k = self.ex.s.kind;
        let ok = self.doc.is_some() && (!matches!(k, 5..=7) || fmt_of(k).is_some_and(Format::video_available_ui));
        if let Some(t) = self.doc.as_ref().and_then(|d| d.ext.export_to.clone()) {
            ui.horizontal_wrapped(|ui| {
                let mut on = t.on_save;
                let dest = if t.kind == 10 {
                    "the Kiln asset".to_string()
                } else {
                    std::path::Path::new(&t.dest).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| t.dest.clone())
                };
                if crate::theme::kit::checkbox(ui, &mut on, format!("Export {} to {dest} again after each save", name(t.kind)))
                    .on_hover_text(&t.dest)
                    .changed()
                {
                    if let Some(d) = self.doc.as_mut() {
                        if let Some(x) = d.ext.export_to.as_mut() {
                            x.on_save = on;
                        }
                    }
                    self.commit();
                }
                if theme::icon_btn(ui, "close", "Forget this export").clicked() {
                    if let Some(d) = self.doc.as_mut() {
                        d.ext.export_to = None;
                    }
                    self.commit();
                }
            });
        }
        if ui
            .add_enabled(
                ok,
                crate::theme::kit::Button::new(RichText::new(format!("Export {}…", name(k))).strong().color(crate::theme::TEXT))
                    .fill(theme::ACCENT_FILL)
                    .stroke(Stroke::new(1.0, theme::ACCENT))
                    .min_size(vec2(200.0, 30.0)),
            )
            .on_disabled_hover_text("Open a file first. Video formats also need ffmpeg")
            .clicked()
        {
            self.run_export(k);
        }
    }

    pub(super) fn start_export(&mut self, kind: u8) {
        if self.ex.job.is_some() {
            self.status = "An export is already running".into();
            self.ex.open = true;
            return;
        }
        let Some(doc) = &self.doc else { return };
        if kind == 10 {
            let snap = Arc::new(RigSnap::new(&self.gpu, doc));
            let rec = self.ex.rec.clone();
            let (name, scale) =
                (if self.ex.asset.trim().is_empty() { "rig".to_string() } else { self.ex.asset.trim().to_string() }, self.sheet_scale);
            let prog = Arc::new(export::Progress::default());
            let picking = Arc::new(AtomicBool::new(false));
            let (tx, rx) = mpsc::channel();
            let (p2, ctx) = (prog.clone(), self.ectx.clone());
            self.ex.job = Some(Job { label: name.clone(), prog, picking, rx });
            self.ex.open = true;
            if cfg!(test) {
                self.ex.job = None;
                return;
            }
            std::thread::spawn(move || {
                let r = snap.with(|_, d, c| crate::rigasset::bake(c, d, &name, scale, Some(&p2))).map(|a| {
                    if let Ok(mut r) = rec.lock() {
                        *r = Some((10, std::path::PathBuf::new()));
                    }
                    format!(
                        "Saved the Kiln asset '{}' ({} clips, {}x{} px frames): add it in Level (Add > Rig sprite){}",
                        a.name,
                        a.clips.len(),
                        a.fw,
                        a.fh,
                        if crate::suite::reachable("scenes") { " or Scenes" } else { "" }
                    )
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
            let file = format!(
                "{}.psd",
                export::slug(
                    doc.ext
                        .source
                        .as_ref()
                        .and_then(|p| std::path::Path::new(&p.path).file_stem().and_then(|s| s.to_str()).map(String::from))
                        .as_deref()
                        .unwrap_or("rig")
                )
            );
            let (forced, rec) = (self.ex.forced.take(), self.ex.rec.clone());
            let prog = Arc::new(export::Progress::default());
            let picking = Arc::new(AtomicBool::new(true));
            let (tx, rx) = mpsc::channel();
            let (pk2, ctx) = (picking.clone(), self.ectx.clone());
            self.ex.job = Some(Job { label: name(kind), prog, picking, rx });
            self.ex.open = true;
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
                    std::fs::write(&path, &bytes).map_err(|e| anyhow::anyhow!("Write failed: {e}"))?;
                    if let Ok(mut r) = rec.lock() {
                        *r = Some((9, path.clone()));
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
        self.ex.job = Some(Job { label: name(kind), prog, picking, rx });
        self.ex.open = true;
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
                std::fs::write(&path, &bytes).map_err(|e| anyhow::anyhow!("Write failed: {e}"))?;
                if let Ok(mut r) = rec.lock() {
                    *r = Some((kind, path.clone()));
                }
                Ok(format!("Exported {} - {note}", path.display()))
            })();
            let _ = tx.send(r);
            if let Some(c) = &ctx {
                c.request_repaint();
            }
        });
    }
    pub(super) fn record_export(&mut self) {
        let Some((kind, p)) = self.ex.rec.lock().ok().and_then(|mut r| r.take()) else { return };
        if crate::ui::files::inbox::holds(&p) {
            return;
        }
        let Some(d) = self.doc.as_mut() else { return };
        let on = d.ext.export_to.as_ref().is_none_or(|t| t.on_save);
        let t = super::ext::ExportTo { kind, dest: p.display().to_string(), on_save: on };
        remember_export(&t);
        if d.ext.export_to.as_ref() != Some(&t) {
            d.ext.export_to = Some(t);
            self.commit();
        }
    }
    pub(super) fn reexport_after_save(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            if d.ext.export_to.is_none() {
                d.ext.export_to = remembered_export();
            }
        }
        let Some(t) = self.doc.as_ref().and_then(|d| d.ext.export_to.clone()).filter(|t| t.on_save) else { return };
        if self.ex.job.is_some() || self.export_rx.is_some() {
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
        self.run_export(t.kind);
        self.ex.forced = None;
    }
    fn poll_export(&mut self) {
        let Some(j) = &self.ex.job else { return };
        match j.rx.try_recv() {
            Ok(r) => {
                self.ex.job = None;
                match r {
                    Ok(m) => {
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

fn exports_file() -> Option<std::path::PathBuf> {
    crate::shell::data_dir(cfg!(test)).map(|d| d.join("rig_exports.json"))
}
fn remember_export(t: &super::ext::ExportTo) {
    let (Some(f), Some(p)) = (exports_file(), crate::modules::project_path()) else { return };
    let mut m: std::collections::BTreeMap<String, super::ext::ExportTo> =
        std::fs::read(&f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    m.insert(p.display().to_string(), t.clone());
    if let Ok(b) = serde_json::to_vec_pretty(&m) {
        let _ = std::fs::write(f, b);
    }
}
fn remembered_export() -> Option<super::ext::ExportTo> {
    let (f, p) = (exports_file()?, crate::modules::project_path()?);
    let m: std::collections::BTreeMap<String, super::ext::ExportTo> = serde_json::from_slice(&std::fs::read(f).ok()?).ok()?;
    m.get(&p.display().to_string()).cloned()
}
