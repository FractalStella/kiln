use crate::{
    modules::{Level, Tab, TabCtx, notify},
    rigasset, theme,
};
use anyhow::Context as _;
use eframe::egui::{self, Color32, Rect, Sense, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path, sync::Arc};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Sound {
    pub file: String,
    pub at: f32,
    pub volume: f32,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Step {
    pub clip: String,
    pub looping: bool,
    pub auto: bool,
    pub speaker: String,
    pub text: String,
    pub sounds: Vec<Sound>,
    pub bg: String,
    pub art: String,
}
impl Default for Step {
    fn default() -> Self {
        Step {
            clip: String::new(),
            looping: true,
            auto: false,
            speaker: String::new(),
            text: String::new(),
            sounds: vec![],
            bg: String::new(),
            art: String::new(),
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Scene {
    pub name: String,
    pub bg: String,
    pub bg_col: [f32; 3],
    pub rig: String,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub flip: bool,
    pub music: String,
    pub end: u8,
    pub thumb: String,
    pub steps: Vec<Step>,
}
impl Default for Scene {
    fn default() -> Self {
        Scene {
            name: "Scene".into(),
            bg: String::new(),
            bg_col: [0.09, 0.08, 0.1],
            rig: String::new(),
            x: 0.5,
            y: 0.55,
            scale: 1.0,
            flip: false,
            music: String::new(),
            end: 0,
            thumb: String::new(),
            steps: vec![Step::default()],
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Game {
    pub title: String,
    pub w: u32,
    pub h: u32,
    pub menu_bg: String,
    pub menu_col: [f32; 3],
    pub menu_music: String,
    pub accent: [f32; 3],
    pub text_col: [f32; 3],
    pub font: f32,
    pub box_col: [f32; 4],
    pub typewriter: f32,
    pub next_label: String,
    pub back_label: String,
    pub menu_label: String,
    pub scenes: Vec<Scene>,
}
impl Default for Game {
    fn default() -> Self {
        Game {
            title: "My Game".into(),
            w: 1920,
            h: 1080,
            menu_bg: String::new(),
            menu_col: [0.07, 0.06, 0.08],
            menu_music: String::new(),
            accent: [0.92, 0.45, 0.2],
            text_col: [0.96, 0.94, 0.9],
            font: 30.0,
            box_col: [0.05, 0.04, 0.05, 0.82],
            typewriter: 40.0,
            next_label: "Next ›".into(),
            back_label: "‹ Back".into(),
            menu_label: "Menu".into(),
            scenes: vec![],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sel {
    Menu,
    Scene(usize),
    Step(usize, usize),
}
struct Sheet {
    asset: rigasset::Asset,
    clips: HashMap<String, egui::TextureHandle>,
}

pub struct Scenes {
    g: Game,
    hist: crate::ui::history::History<Game>,
    rev: u64,
    sel: Sel,
    play: bool,
    t0: f64,
    fired: Vec<bool>,
    sheets: HashMap<String, Option<Sheet>>,
    sheet_seen: HashMap<String, Option<std::time::SystemTime>>,
    imgs: HashMap<String, Option<egui::TextureHandle>>,
    pcm: HashMap<String, Option<Arc<crate::sfx::bank::Pcm>>>,
    pick_for: Option<(String, Sel, usize)>,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Scenes::fresh())
}
fn c3(c: [f32; 3]) -> Color32 {
    let t = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(t(c[0]), t(c[1]), t(c[2]))
}
fn c4(c: [f32; 4]) -> Color32 {
    let t = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(t(c[0]), t(c[1]), t(c[2]), t(c[3]))
}
fn file_name(p: &str) -> String {
    Path::new(p).file_name().map_or(String::new(), |s| s.to_string_lossy().to_string())
}

impl Scenes {
    fn fresh() -> Scenes {
        Scenes {
            g: Game::default(),
            hist: crate::ui::history::History::new(Game::default(), 200),
            rev: 0,
            sel: Sel::Menu,
            play: false,
            t0: 0.0,
            fired: vec![],
            sheets: HashMap::new(),
            sheet_seen: HashMap::new(),
            imgs: HashMap::new(),
            pcm: HashMap::new(),
            pick_for: None,
        }
    }
    fn scene_i(&self) -> Option<usize> {
        match self.sel {
            Sel::Scene(i) | Sel::Step(i, _) => Some(i),
            Sel::Menu => None,
        }
    }
    fn step_i(&self) -> usize {
        if let Sel::Step(_, k) = self.sel { k } else { 0 }
    }
    fn add_scene(&mut self) {
        let n = self.g.scenes.len() + 1;
        let mut s = Scene { name: format!("Scene {n}"), ..Default::default() };
        if let Some(a) = rigasset::list().into_iter().next() {
            s.rig = a.name.clone();
            s.steps = a.clips.iter().map(|c| Step { clip: c.name.clone(), looping: c.looping, ..Default::default() }).collect();
            if s.steps.is_empty() {
                s.steps.push(Step::default());
            }
        }
        self.g.scenes.push(s);
        self.sel = Sel::Scene(n - 1);
    }
    fn add_lines(&mut self, lines: Vec<(String, String)>) -> bool {
        let Some(i) = self.scene_i() else {
            notify(Level::Info, "Pick a scene first");
            return false;
        };
        let k = self.step_i();
        let Some(scene) = self.g.scenes.get_mut(i) else { return false };
        let clip = scene.steps.get(k).map(|s| s.clip.clone()).unwrap_or_default();
        if scene.steps.len() == 1 && scene.steps[0].text.is_empty() && scene.steps[0].speaker.is_empty() {
            scene.steps.clear();
        }
        let at = if matches!(self.sel, Sel::Step(..)) { (k + 1).min(scene.steps.len()) } else { scene.steps.len() };
        for (n, (speaker, text)) in lines.into_iter().enumerate() {
            scene.steps.insert(at + n, Step { clip: clip.clone(), speaker, text, ..Default::default() });
        }
        self.sel = Sel::Step(i, at);
        true
    }
    fn sheet(&mut self, ctx: &egui::Context, name: &str) -> Option<&Sheet> {
        let stamp = rigasset::root()
            .and_then(|r| std::fs::metadata(r.join(crate::export::slug(name)).join("asset.json")).ok())
            .and_then(|m| m.modified().ok());
        if self.sheet_seen.get(name).is_some_and(|s| *s != stamp) {
            self.sheets.remove(name);
        }
        self.sheet_seen.insert(name.to_string(), stamp);
        if !self.sheets.contains_key(name) {
            let s = rigasset::load(name).map(|asset| {
                let clips = asset
                    .clips
                    .iter()
                    .filter_map(|c| {
                        rigasset::sheet(&asset, c).map(|(w, h, px)| {
                            (
                                c.name.clone(),
                                crate::ui::texture::upload(
                                    ctx,
                                    format!("sc_{name}_{}", c.name),
                                    [w as usize, h as usize],
                                    &px,
                                    egui::TextureOptions::LINEAR,
                                ),
                            )
                        })
                    })
                    .collect();
                Sheet { asset, clips }
            });
            self.sheets.insert(name.to_string(), s);
        }
        self.sheets.get(name).and_then(|s| s.as_ref())
    }
    fn img(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        if path.is_empty() {
            return None;
        }
        self.imgs
            .entry(path.to_string())
            .or_insert_with(|| {
                std::fs::read(path).ok().and_then(|b| crate::imgfmt::decode_rgba(&b)).map(|(w, h, px)| {
                    crate::ui::texture::upload(ctx, format!("sc_img_{path}"), [w as usize, h as usize], &px, egui::TextureOptions::LINEAR)
                })
            })
            .clone()
    }
    fn play_sound(&mut self, path: &str, vol: f32) {
        let p = self
            .pcm
            .entry(path.to_string())
            .or_insert_with(|| std::fs::read(path).ok().and_then(|b| crate::sfx::bank::decode(&b).ok()).map(Arc::new))
            .clone();
        if let Some(p) = p {
            crate::sfx::play::pcm(p, vol.max(0.0), 1.0, 0);
        }
    }
    fn goto_step(&mut self, si: usize, k: usize, now: f64) {
        self.sel = Sel::Step(si, k);
        self.t0 = now;
        self.fired.clear();
        crate::sfx::play::stop();
    }
    fn next(&mut self, now: f64) {
        let Some(si) = self.scene_i() else { return };
        let k = self.step_i();
        let n = self.g.scenes[si].steps.len();
        if k + 1 < n {
            self.goto_step(si, k + 1, now);
        } else if self.g.scenes[si].end == 1 && si + 1 < self.g.scenes.len() {
            self.goto_step(si + 1, 0, now);
        } else {
            self.sel = Sel::Menu;
            crate::sfx::play::stop();
        }
    }
    fn pick(&mut self, key: &str, what: &str, sel: Sel, idx: usize) {
        self.pick_for = Some((what.to_string(), sel, idx));
        if what.contains("music") || what.contains("sound") {
            crate::ui::files::pick(key, || crate::ui::files::Dialog::new().add_filter("Sound", &["wav", "ogg", "mp3"]));
        } else {
            crate::ui::files::pick(key, || crate::ui::files::Dialog::new().add_filter("Pictures", &crate::imgfmt::EXTS));
        }
    }
    fn picked(&mut self, p: &Path) {
        let Some((what, sel, idx)) = self.pick_for.take() else { return };
        let s = p.to_string_lossy().to_string();
        match (what.as_str(), sel) {
            ("menu_bg", _) => self.g.menu_bg = s,
            ("menu_music", _) => self.g.menu_music = s,
            ("bg", Sel::Scene(i) | Sel::Step(i, _)) => {
                if let Some(x) = self.g.scenes.get_mut(i) {
                    x.bg = s;
                }
            }
            ("thumb", Sel::Scene(i) | Sel::Step(i, _)) => {
                if let Some(x) = self.g.scenes.get_mut(i) {
                    x.thumb = s;
                }
            }
            ("music", Sel::Scene(i) | Sel::Step(i, _)) => {
                if let Some(x) = self.g.scenes.get_mut(i) {
                    x.music = s;
                }
            }
            ("step_bg", Sel::Step(i, k)) => {
                if let Some(st) = self.g.scenes.get_mut(i).and_then(|x| x.steps.get_mut(k)) {
                    st.bg = s;
                }
            }
            ("step_art", Sel::Step(i, k)) => {
                if let Some(st) = self.g.scenes.get_mut(i).and_then(|x| x.steps.get_mut(k)) {
                    st.art = s;
                }
            }
            ("sound", Sel::Step(i, k)) => {
                if let Some(st) = self.g.scenes.get_mut(i).and_then(|x| x.steps.get_mut(k)) {
                    if idx < st.sounds.len() {
                        st.sounds[idx].file = s;
                    } else {
                        st.sounds.push(Sound { file: s, at: 0.0, volume: 1.0 });
                    }
                }
            }
            _ => {}
        }
    }

    pub fn godot_files(&self, sub: &str) -> anyhow::Result<Vec<(String, Vec<u8>)>> {
        let base = if sub.is_empty() { "res://".to_string() } else { format!("res://{sub}/") };
        let pre = if sub.is_empty() { String::new() } else { format!("{sub}/") };
        let mut files: Vec<(String, Vec<u8>)> = vec![];
        let mut copied: HashMap<String, String> = HashMap::new();
        let mut copy = |path: &str, dir: &str, files: &mut Vec<(String, Vec<u8>)>| -> anyhow::Result<String> {
            if path.is_empty() {
                return Ok(String::new());
            }
            if let Some(r) = copied.get(path) {
                return Ok(r.clone());
            }
            let mut b = std::fs::read(path).map_err(|e| anyhow::anyhow!("{path}: {e}"))?;
            let mut name = file_name(path);
            if dir == "images" {
                let web = crate::imgfmt::web_bytes(b.clone());
                if web != b {
                    b = web;
                    name = format!("{}.png", name.rsplit_once('.').map_or(name.as_str(), |n| n.0));
                }
            }
            let mut k = 2;
            while copied.values().any(|v| v.ends_with(&format!("/{dir}/{name}"))) {
                name = format!("{k}_{}", file_name(path));
                k += 1;
            }
            files.push((format!("{pre}{dir}/{name}"), b));
            let r = format!("{base}{dir}/{name}");
            copied.insert(path.to_string(), r.clone());
            Ok(r)
        };
        // The scenes become a KilnSceneBook resource (godot/addons/kiln_scenes), which the
        // package's KilnSceneMenu plays; the package is written at the game's root.
        let mut tres = Tres::default();
        let mut rigs: HashMap<String, String> = HashMap::new();
        let mut scene_ids = vec![];
        for (si, s) in self.g.scenes.iter().enumerate() {
            let frames = if s.rig.is_empty() {
                String::new()
            } else if let Some(r) = rigs.get(&s.rig) {
                r.clone()
            } else {
                let a = rigasset::load(&s.rig)
                    .with_context(|| format!("the Rig asset '{}' is missing: save it again from Rig (Export > Kiln asset)", s.rig))?;
                let d = format!("rigs/{}", crate::export::slug(&a.name));
                let (fs, res) = rigasset::sprite_frames(&a, &format!("{pre}{d}"), &format!("{base}{d}"))?;
                files.extend(fs);
                rigs.insert(s.rig.clone(), res.clone());
                res
            };
            let mut step_ids = vec![];
            for (ti, st) in s.steps.iter().enumerate() {
                let mut sound_ids = vec![];
                for (ni, x) in st.sounds.iter().filter(|x| !x.file.is_empty()).enumerate() {
                    let stream = tres.ext("AudioStream", &copy(&x.file, "sounds", &mut files)?);
                    sound_ids.push(tres.sub(
                        &format!("sound_{si}_{ti}_{ni}"),
                        "kiln_scene_sound.gd",
                        vec![("stream", stream), ("at", num(x.at)), ("volume_db", num(20.0 * x.volume.max(0.001).log10()))],
                    ));
                }
                let mut p = vec![
                    ("clip", text(&st.clip)),
                    ("looping", st.looping.to_string()),
                    ("auto", st.auto.to_string()),
                    ("speaker", text(&st.speaker)),
                    ("text", text(&st.text)),
                ];
                let bg = tres.ext("Texture2D", &copy(&st.bg, "images", &mut files)?);
                if bg != "null" {
                    p.push(("background", bg));
                }
                let art = tres.ext("Texture2D", &copy(&st.art, "images", &mut files)?);
                if art != "null" {
                    p.push(("picture", art));
                }
                p.push(("sounds", tres.list("kiln_scene_sound.gd", &sound_ids)));
                step_ids.push(tres.sub(&format!("step_{si}_{ti}"), "kiln_scene_step.gd", p));
            }
            let p = vec![
                ("name", text(&s.name)),
                ("background", tres.ext("Texture2D", &copy(&s.bg, "images", &mut files)?)),
                ("background_color", color(&s.bg_col, 1.0)),
                ("thumbnail", tres.ext("Texture2D", &copy(&s.thumb, "images", &mut files)?)),
                ("character", tres.ext("SpriteFrames", &frames)),
                ("character_position", format!("Vector2({}, {})", num(s.x), num(s.y))),
                ("character_scale", num(s.scale)),
                ("flip", s.flip.to_string()),
                ("music", tres.ext("AudioStream", &copy(&s.music, "music", &mut files)?)),
                ("then_next", (s.end == 1).to_string()),
                ("steps", tres.list("kiln_scene_step.gd", &step_ids)),
            ];
            scene_ids.push(tres.sub(&format!("scene_{si}"), "kiln_scene.gd", p));
        }
        let g = &self.g;
        let book = vec![
            ("title", text(&g.title)),
            ("scenes", tres.list("kiln_scene.gd", &scene_ids)),
            ("menu_background", tres.ext("Texture2D", &copy(&g.menu_bg, "images", &mut files)?)),
            ("menu_color", color(&g.menu_col, 1.0)),
            ("menu_music", tres.ext("AudioStream", &copy(&g.menu_music, "music", &mut files)?)),
            ("accent", color(&g.accent, 1.0)),
            ("text_color", color(&g.text_col, 1.0)),
            ("box_color", color(&g.box_col[..3], g.box_col[3])),
            ("font_size", (g.font.round() as i64).to_string()),
            ("typewriter", num(g.typewriter)),
            ("next_label", text(&g.next_label)),
            ("back_label", text(&g.back_label)),
            ("menu_label", text(&g.menu_label)),
        ];
        files.push((format!("{pre}scenes.tres"), tres.finish(book).into_bytes()));
        files.push((
            format!("{pre}menu.tscn"),
            format!(
                "[gd_scene load_steps=3 format=3]\n\n[ext_resource type=\"Script\" path=\"{SCENES_RES}/kiln_scene_menu.gd\" id=\"1\"]\n[ext_resource type=\"Resource\" path=\"{base}scenes.tres\" id=\"2\"]\n\n[node name=\"Menu\" type=\"Control\"]\nlayout_mode = 3\nanchors_preset = 15\nanchor_right = 1.0\nanchor_bottom = 1.0\ngrow_horizontal = 2\ngrow_vertical = 2\nscript = ExtResource(\"1\")\nbook = ExtResource(\"2\")\n"
            )
            .into_bytes(),
        ));
        files.extend(SCENES_PACKAGE.iter().map(|(n, t)| (format!("addons/kiln_scenes/{n}"), t.as_bytes().to_vec())));
        if sub.is_empty() {
            files.push(("project.godot".into(), format!("; Made with Kiln Scenes\nconfig_version=5\n\n[application]\n\nconfig/name=\"{}\"\nrun/main_scene=\"res://menu.tscn\"\nconfig/features=PackedStringArray(\"4.3\")\n\n[display]\n\nwindow/size/viewport_width={}\nwindow/size/viewport_height={}\nwindow/stretch/mode=\"canvas_items\"\nwindow/stretch/aspect=\"keep\"\n\n[rendering]\n\nrenderer/rendering_method=\"gl_compatibility\"\n", g.title.replace('"', "'"), g.w, g.h).into_bytes()));
        }
        Ok(files)
    }
    fn export_to(&mut self, dir: &Path) {
        let inside = dir.join("project.godot").exists();
        let sub = if inside { "kiln_scenes" } else { "" };
        match self.godot_files(sub) {
            Ok(files) => {
                let mut n = 0;
                for (rel, b) in &files {
                    let p = dir.join(rel);
                    if let Some(d) = p.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    if std::fs::write(&p, b).is_ok() {
                        n += 1;
                    }
                }
                notify(
                    Level::Success,
                    if inside {
                        format!("Wrote {n} files into {}/kiln_scenes: run kiln_scenes/menu.tscn (or make it the main scene)", dir.display())
                    } else {
                        format!("Wrote a Godot project ({n} files) to {}: open it in Godot and press Play", dir.display())
                    },
                );
            }
            Err(e) => notify(Level::Error, format!("Export failed: {e}")),
        }
    }

    fn left(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Game");
        if ui.selectable_label(self.sel == Sel::Menu, "◧  Main menu").on_hover_text("The title screen: one button per scene").clicked() {
            self.sel = Sel::Menu;
        }
        theme::section(ui, "Scenes");
        let mut mv = None;
        let mut go = None;
        for (i, s) in self.g.scenes.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::theme::icon_btn(ui, "down", "Move down").clicked() && i + 1 < self.g.scenes.len() {
                        mv = Some((i, i + 1));
                    }
                    if crate::theme::icon_btn(ui, "up", "").on_hover_text("Earlier in the menu").clicked() && i > 0 {
                        mv = Some((i, i - 1));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::selectable(self.scene_i() == Some(i), format!("{}  ·  {} steps", s.name, s.steps.len()))
                                    .truncate(),
                            )
                            .clicked()
                        {
                            go = Some(i);
                        }
                    });
                });
            });
        }
        if let Some(i) = go {
            self.sel = Sel::Scene(i);
        }
        if let Some((a, b)) = mv {
            self.g.scenes.swap(a, b);
            self.sel = Sel::Scene(b);
        }
        if crate::theme::btn(ui, "+ Scene").on_hover_text("A new scene with the first Rig asset and one step per clip").clicked() {
            self.add_scene();
        }
        theme::section(ui, "Rig assets");
        let list = rigasset::list();
        if list.is_empty() {
            ui.label(egui::RichText::new("None yet").small().color(theme::BONE3));
        }
        for a in list {
            ui.label(egui::RichText::new(format!("{}  ·  {} clips", a.name, a.clips.len())).small().color(theme::BONE2));
        }
    }
    fn inspector(&mut self, ui: &mut egui::Ui) {
        match self.sel {
            Sel::Menu => {
                ui.label(egui::RichText::new("Main menu").font(egui::FontId::new(16.0, theme::semibold())).color(theme::BONE));
                egui::Grid::new("sc_menu").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    ui.label("Game title");
                    ui.text_edit_singleline(&mut self.g.title);
                    ui.end_row();
                    ui.label("Window");
                    ui.horizontal(|ui| {
                        ui.add(theme::drag_value(&mut self.g.w).range(320..=7680));
                        ui.label("x");
                        ui.add(theme::drag_value(&mut self.g.h).range(240..=7680));
                    });
                    ui.end_row();
                    ui.label("Background");
                    ui.horizontal(|ui| {
                        theme::color_rgb(ui, &mut self.g.menu_col);
                        if crate::theme::btn_any(
                            ui,
                            if self.g.menu_bg.is_empty() { "Picture…".to_string() } else { file_name(&self.g.menu_bg) },
                        )
                        .clicked()
                        {
                            self.pick("sc_pick", "menu_bg", Sel::Menu, 0);
                        }
                        if !self.g.menu_bg.is_empty() && crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                            self.g.menu_bg.clear();
                        }
                    });
                    ui.end_row();
                    ui.label("Music");
                    ui.horizontal(|ui| {
                        if ui
                            .button(if self.g.menu_music.is_empty() { "Sound file…".to_string() } else { file_name(&self.g.menu_music) })
                            .clicked()
                        {
                            self.pick("sc_pick", "menu_music", Sel::Menu, 0);
                        }
                        if !self.g.menu_music.is_empty() && crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                            self.g.menu_music.clear();
                        }
                    });
                    ui.end_row();
                });
                theme::section(ui, "Look (every screen)");
                egui::Grid::new("sc_look").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    ui.label("Accent");
                    theme::color_rgb(ui, &mut self.g.accent);
                    ui.end_row();
                    ui.label("Text");
                    theme::color_rgb(ui, &mut self.g.text_col);
                    ui.end_row();
                    ui.label("Dialogue box");
                    theme::color_rgba(ui, &mut self.g.box_col);
                    ui.end_row();
                    ui.label("Font size");
                    ui.add(theme::drag_value(&mut self.g.font).range(10.0..=96.0));
                    ui.end_row();
                    ui.label("Typewriter").on_hover_text("Letters per second; 0 shows the whole line at once");
                    ui.add(theme::drag_value(&mut self.g.typewriter).range(0.0..=400.0).suffix(" /s"));
                    ui.end_row();
                    ui.label("Buttons");
                    ui.vertical(|ui| {
                        for label in [&mut self.g.back_label, &mut self.g.next_label, &mut self.g.menu_label] {
                            ui.add(egui::TextEdit::singleline(label).desired_width(110.0));
                        }
                    });
                    ui.end_row();
                });
            }
            Sel::Scene(i) | Sel::Step(i, _) => {
                if i >= self.g.scenes.len() {
                    self.sel = Sel::Menu;
                    return;
                }
                let assets = rigasset::list();
                let mut del = false;
                let mut dup = false;
                let mut picks: Vec<&str> = vec![];
                let s = &mut self.g.scenes[i];
                ui.label(egui::RichText::new("Scene").font(egui::FontId::new(16.0, theme::semibold())).color(theme::BONE));
                egui::Grid::new("sc_scene").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut s.name).id(egui::Id::unique("scenes_name")));
                    ui.end_row();
                    ui.label("Character");
                    egui::ComboBox::from_id_salt("sc_rig")
                        .width(160.0)
                        .selected_text(if s.rig.is_empty() { "None" } else { &s.rig })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut s.rig, String::new(), "None");
                            for a in &assets {
                                ui.selectable_value(&mut s.rig, a.name.clone(), &a.name);
                            }
                        })
                        .response
                        .on_hover_text("A Rig asset (Rig: Export > Kiln asset)");
                    ui.end_row();
                    ui.label("Place");
                    ui.horizontal(|ui| {
                        ui.add(theme::drag_value(&mut s.x).speed(0.005).range(-1.0..=2.0).prefix("x "));
                        ui.add(theme::drag_value(&mut s.y).speed(0.005).range(-1.0..=2.0).prefix("y "));
                    })
                    .response
                    .on_hover_text("Centre of the character as a share of the screen (or drag it on the stage)");
                    ui.end_row();
                    ui.label("Size");
                    ui.horizontal(|ui| {
                        ui.add(theme::drag_value(&mut s.scale).speed(0.01).range(0.05..=10.0).suffix("x"));
                        crate::forge_ui::toggle(ui, &mut s.flip, "Mirror", "");
                    });
                    ui.end_row();
                    ui.label("Background");
                    ui.horizontal(|ui| {
                        theme::color_rgb(ui, &mut s.bg_col);
                        if crate::theme::btn_any(ui, if s.bg.is_empty() { "Picture…".to_string() } else { file_name(&s.bg) }).clicked() {
                            picks.push("bg");
                        }
                        if !s.bg.is_empty() && crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                            s.bg.clear();
                        }
                    });
                    ui.end_row();
                    ui.label("Music");
                    ui.horizontal(|ui| {
                        if crate::theme::btn_any(ui, if s.music.is_empty() { "Sound file…".to_string() } else { file_name(&s.music) })
                            .clicked()
                        {
                            picks.push("music");
                        }
                        if !s.music.is_empty() && crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                            s.music.clear();
                        }
                    })
                    .response
                    .on_hover_text("Loops while the scene runs (empty = keep the menu music)");
                    ui.end_row();
                    ui.label("Menu picture");
                    ui.horizontal(|ui| {
                        if crate::theme::btn_any(ui, if s.thumb.is_empty() { "Picture…".to_string() } else { file_name(&s.thumb) })
                            .clicked()
                        {
                            picks.push("thumb");
                        }
                        if !s.thumb.is_empty() && crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                            s.thumb.clear();
                        }
                    })
                    .response
                    .on_hover_text("Shown on this scene's menu button");
                    ui.end_row();
                    ui.label("At the end");
                    theme::segmented(
                        ui,
                        &mut s.end,
                        &[(0u8, "Menu", "After the last step, back to the menu"), (1, "Next scene", "After the last step, the next scene")],
                    );
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    if crate::theme::btn(ui, "Duplicate scene").clicked() {
                        dup = true;
                    }
                    if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete scene").color(crate::theme::DANGER)).clicked() {
                        del = true;
                    }
                });
                for w in picks {
                    self.pick("sc_pick", w, Sel::Scene(i), 0);
                }
                if dup {
                    let c = self.g.scenes[i].clone();
                    self.g.scenes.insert(i + 1, Scene { name: format!("{} copy", c.name), ..c });
                    self.sel = Sel::Scene(i + 1);
                    return;
                }
                if del {
                    self.g.scenes.remove(i);
                    self.sel = if self.g.scenes.is_empty() { Sel::Menu } else { Sel::Scene(i.min(self.g.scenes.len() - 1)) };
                    return;
                }
                if let Sel::Step(_, k) = self.sel {
                    self.step_inspector(ui, i, k);
                }
            }
        }
    }
    fn step_inspector(&mut self, ui: &mut egui::Ui, i: usize, k: usize) {
        let clips: Vec<(String, bool)> = rigasset::load(&self.g.scenes[i].rig)
            .map(|a| a.clips.iter().map(|c| (c.name.clone(), c.looping)).collect())
            .unwrap_or_default();
        let Some(st) = self.g.scenes[i].steps.get_mut(k) else { return };
        let mut pick_snd = None;
        let mut drop_snd = None;
        let mut pick_pic: Option<&str> = None;
        ui.separator();
        ui.label(egui::RichText::new(format!("Step {}", k + 1)).font(egui::FontId::new(16.0, theme::semibold())).color(theme::BONE));
        egui::Grid::new("sc_step").num_columns(2).spacing([8.0, 5.0]).show(ui, |ui| {
            ui.label("Clip");
            egui::ComboBox::from_id_salt("sc_clip")
                .width(160.0)
                .selected_text(if st.clip.is_empty() { "(keep the last one)" } else { &st.clip })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.clip, String::new(), "(keep the last one)");
                    for (c, l) in &clips {
                        if ui.selectable_label(st.clip == *c, c).clicked() {
                            st.clip = c.clone();
                            st.looping = *l;
                        }
                    }
                });
            ui.end_row();
            ui.label("Play");
            ui.vertical(|ui| {
                crate::forge_ui::toggle(ui, &mut st.looping, "Loop", "");
                ui.add_enabled(!st.looping, egui::Checkbox::new(&mut st.auto, "Go on when it ends"))
                    .on_disabled_hover_text("A looping clip never ends")
                    .on_hover_text("Moves to the next step by itself once the clip has played");
            });
            ui.end_row();
            ui.label("Speaker");
            ui.text_edit_singleline(&mut st.speaker);
            ui.end_row();
            ui.label("Line");
            ui.add(egui::TextEdit::multiline(&mut st.text).desired_rows(3).hint_text("Dialogue shown in the box (empty = no box)"));
            ui.end_row();
        });
        theme::section(ui, "Pictures");
        ui.label(
            egui::RichText::new("Add one to change what is on screen from this step on. You can also drop a picture on the stage.")
                .small()
                .color(theme::BONE3),
        );
        for (what, label, tip, path) in [
            ("step_bg", "Background", "Replaces the scene's background from this step on", &mut st.bg),
            (
                "step_art",
                "Image",
                "An extra picture in front of the background from this step on (a character, an item, a panel)",
                &mut st.art,
            ),
        ] {
            ui.horizontal(|ui| {
                ui.label(label).on_hover_text(tip);
                if crate::theme::btn_any(ui, if path.is_empty() { "Add picture…".to_string() } else { file_name(path) })
                    .on_hover_text(tip)
                    .clicked()
                {
                    pick_pic = Some(what);
                }
                if !path.is_empty() && crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                    path.clear();
                }
            });
        }
        theme::section(ui, "Sounds");
        for (n, s) in st.sounds.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if crate::theme::btn_any(ui, if s.file.is_empty() { "File…".to_string() } else { file_name(&s.file) }).clicked() {
                    pick_snd = Some(n);
                }
                ui.add(theme::drag_value(&mut s.at).speed(0.02).range(0.0..=600.0).prefix("at ").suffix(" s"))
                    .on_hover_text("Seconds after the step starts");
                ui.add(theme::drag_value(&mut s.volume).speed(0.01).range(0.0..=2.0).prefix("vol "));
                if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                    drop_snd = Some(n);
                }
            });
        }
        let add = crate::theme::btn(ui, "+ Sound")
            .on_hover_text("Play a sound a number of seconds into this step (footstep, voice line, effect)")
            .clicked();
        if let Some(n) = drop_snd {
            st.sounds.remove(n);
        }
        if let Some(w) = pick_pic {
            self.pick("sc_pick", w, Sel::Step(i, k), 0);
            return;
        }
        if let Some(n) = pick_snd {
            self.pick("sc_pick", "sound", Sel::Step(i, k), n);
        } else if add {
            let n = st.sounds.len();
            self.pick("sc_pick", "sound", Sel::Step(i, k), n);
        }
    }
    fn steps_strip(&mut self, ui: &mut egui::Ui, now: f64) {
        let Some(i) = self.scene_i() else { return };
        let mut act: Option<(u8, usize)> = None;
        let cur = self.step_i();
        let on_step = matches!(self.sel, Sel::Step(..));
        egui::ScrollArea::horizontal().auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal(|ui| {
                for (k, st) in self.g.scenes[i].steps.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(150.0, 78.0), Sense::click());
                    let on = on_step && k == cur;
                    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                    let room = r.width() - 16.0;
                    p.rect_filled(
                        r,
                        8.0,
                        if on {
                            theme::EMBER_DIM
                        } else if resp.hovered() {
                            theme::INK3
                        } else {
                            theme::INK2
                        },
                    );
                    if on {
                        p.rect_stroke(r, 8.0, Stroke::new(1.0, theme::EMBER), egui::StrokeKind::Inside);
                    }
                    theme::text_fit(
                        &p,
                        r.min + vec2(8.0, 6.0),
                        egui::Align2::LEFT_TOP,
                        &format!("{}  {}", k + 1, if st.clip.is_empty() { "—" } else { &st.clip }),
                        egui::FontId::proportional(12.0),
                        theme::BONE,
                        room,
                        false,
                    );
                    let line = if st.text.is_empty() {
                        String::from("no dialogue")
                    } else {
                        let t: String = st.text.chars().take(38).collect();
                        if st.speaker.is_empty() { t } else { format!("{}: {t}", st.speaker) }
                    };
                    theme::text_fit(
                        &p,
                        r.min + vec2(8.0, 26.0),
                        egui::Align2::LEFT_TOP,
                        &line,
                        egui::FontId::proportional(11.0),
                        theme::BONE3,
                        room,
                        false,
                    );
                    theme::text_fit(
                        &p,
                        r.left_bottom() + vec2(8.0, -6.0),
                        egui::Align2::LEFT_BOTTOM,
                        &format!(
                            "{}{}{}",
                            if st.looping { "loop" } else { "once" },
                            if st.auto && !st.looping { " · auto" } else { "" },
                            if st.sounds.is_empty() { String::new() } else { format!(" · {} sound", st.sounds.len()) }
                        ),
                        egui::FontId::proportional(11.0),
                        theme::TEAL,
                        room,
                        false,
                    );
                    if resp.clicked() {
                        act = Some((0, k));
                    }
                    resp.context_menu(|ui| {
                        if crate::theme::btn(ui, "Duplicate").clicked() {
                            act = Some((1, k));
                            ui.close();
                        }
                        if crate::theme::btn(ui, "Move left").clicked() {
                            act = Some((2, k));
                            ui.close();
                        }
                        if crate::theme::btn(ui, "Move right").clicked() {
                            act = Some((3, k));
                            ui.close();
                        }
                        if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER)).clicked() {
                            act = Some((4, k));
                            ui.close();
                        }
                    });
                }
                if ui
                    .add_sized([70.0, 78.0], egui::Button::new("+ Step").wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(70.0, 78.0)))
                    .on_hover_text("Add a step after the selected one")
                    .clicked()
                {
                    act = Some((5, cur));
                }
                if ui
                    .add_sized(
                        [92.0, 78.0],
                        egui::Button::new("From Story…").wrap_mode(egui::TextWrapMode::Extend).min_size(vec2(92.0, 78.0)),
                    )
                    .on_hover_text(
                        "Write the dialogue in Story, then bring its lines in here: one step for each line (a .kstory or .ink file)",
                    )
                    .clicked()
                {
                    crate::ui::files::pick("sc_story", || {
                        crate::ui::files::Dialog::new()
                            .set_title("A conversation written in Story")
                            .add_filter("Story or ink", &["kstory", "ink"])
                    });
                }
            });
        });
        let steps = &mut self.g.scenes[i].steps;
        match act {
            Some((0, k)) => self.goto_step(i, k, now),
            Some((1, k)) => {
                let c = steps[k].clone();
                steps.insert(k + 1, c);
                self.sel = Sel::Step(i, k + 1);
            }
            Some((2, k)) if k > 0 => {
                steps.swap(k, k - 1);
                self.sel = Sel::Step(i, k - 1);
            }
            Some((3, k)) if k + 1 < steps.len() => {
                steps.swap(k, k + 1);
                self.sel = Sel::Step(i, k + 1);
            }
            Some((4, k)) => {
                steps.remove(k);
                if steps.is_empty() {
                    steps.push(Step::default());
                }
                self.sel = Sel::Step(i, k.min(steps.len() - 1));
            }
            Some((5, k)) => {
                let clip = steps.get(k).map(|s| s.clip.clone()).unwrap_or_default();
                let at = if on_step { k + 1 } else { steps.len() };
                steps.insert(at.min(steps.len()), Step { clip, ..Default::default() });
                let to = at.min(steps.len() - 1);
                self.goto_step(i, to, now);
            }
            _ => {}
        }
    }
    fn stage(&mut self, ui: &mut egui::Ui, now: f64) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        crate::wallpaper::exclude(resp.rect);
        let area = resp.rect;
        painter.rect_filled(area, 0.0, theme::INK0);
        if self.g.scenes.is_empty() && self.sel == Sel::Menu {
            if let Some(b) = theme::empty_state(
                ui,
                area,
                "Assemble a scene viewer",
                "First save a character from Rig with Export > Kiln asset.",
                &["Add a scene"],
            ) {
                if b == 0 {
                    self.add_scene();
                }
            }
            return;
        }
        let (w, h) = (self.g.w as f32, self.g.h as f32);
        let z = ((area.width() - 24.0) / w).min((area.height() - 24.0) / h).max(0.02);
        let scr = Rect::from_center_size(area.center(), vec2(w, h) * z);
        let p = painter.with_clip_rect(scr);
        let fnt = |s: f32| egui::FontId::proportional((s * z).max(5.0));
        let accent = c3(self.g.accent);
        let txt = c3(self.g.text_col);
        let mut clicked: Option<&str> = None;
        let ptr = resp.hover_pos();
        let click = resp.clicked();
        let mut button = |p: &egui::Painter, r: Rect, label: &str, id: &'static str| {
            let hot = ptr.is_some_and(|q| r.contains(q));
            p.rect_filled(r, 10.0 * z, if hot { accent } else { Color32::from_black_alpha(150) });
            p.text(r.center(), egui::Align2::CENTER_CENTER, label, fnt(26.0), txt);
            if hot && click {
                clicked = Some(id);
            }
        };
        match self.sel {
            Sel::Menu => {
                p.rect_filled(scr, 0.0, c3(self.g.menu_col));
                if let Some(t) = self.img(ui.ctx(), &self.g.menu_bg.clone()) {
                    cover(&p, &t, scr);
                }
                p.text(pos2(scr.center().x, scr.min.y + h * 0.18 * z), egui::Align2::CENTER_CENTER, &self.g.title, fnt(84.0), accent);
                let n = self.g.scenes.len() + 1;
                let bh = 72.0;
                let gap = 16.0;
                let top = scr.min.y + h * 0.32 * z;
                for (k, s) in self.g.scenes.clone().iter().enumerate() {
                    let r = Rect::from_min_size(pos2(scr.center().x - 260.0 * z, top + k as f32 * (bh + gap) * z), vec2(520.0, bh) * z);
                    if let Some(t) = self.img(ui.ctx(), &s.thumb) {
                        p.image(
                            t.id(),
                            Rect::from_min_size(r.min - vec2((bh + 12.0) * z, 0.0), vec2(bh, bh) * z),
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    let hot = ptr.is_some_and(|q| r.contains(q));
                    p.rect_filled(r, 10.0 * z, if hot { accent } else { Color32::from_black_alpha(150) });
                    p.text(r.center(), egui::Align2::CENTER_CENTER, &s.name, fnt(30.0), txt);
                    if hot && click {
                        self.goto_step(k, 0, now);
                        return;
                    }
                }
                let r = Rect::from_min_size(pos2(scr.center().x - 260.0 * z, top + (n - 1) as f32 * (bh + gap) * z), vec2(520.0, bh) * z);
                p.rect_filled(r, 10.0 * z, Color32::from_black_alpha(110));
                p.text(r.center(), egui::Align2::CENTER_CENTER, "Quit", fnt(30.0), txt);
            }
            Sel::Scene(i) | Sel::Step(i, _) => {
                let Some(s) = self.g.scenes.get(i).cloned() else { return };
                let k = self.step_i().min(s.steps.len().saturating_sub(1));
                let st = s.steps.get(k).cloned().unwrap_or_default();
                let upto = &s.steps[..(k + 1).min(s.steps.len())];
                let ground = upto.iter().rev().map(|x| &x.bg).find(|x| !x.is_empty()).unwrap_or(&s.bg).clone();
                let art = upto.iter().rev().map(|x| x.art.clone()).find(|x| !x.is_empty());
                p.rect_filled(scr, 0.0, c3(s.bg_col));
                if let Some(t) = self.img(ui.ctx(), &ground) {
                    cover(&p, &t, scr);
                }
                let clip = s.steps[..=k.min(s.steps.len().saturating_sub(1))]
                    .iter()
                    .rev()
                    .find(|x| !x.clip.is_empty())
                    .map(|x| x.clip.clone())
                    .unwrap_or_default();
                let el = (now - self.t0).max(0.0) as f32;
                let mut ended = false;
                let mut char_rect = None;
                if !s.rig.is_empty() {
                    if let Some(sh) = self.sheet(ui.ctx(), &s.rig) {
                        if let (Some(c), Some(tex)) = (
                            sh.asset.clip(&clip).or(sh.asset.clips.first()),
                            sh.asset.clip(&clip).or(sh.asset.clips.first()).and_then(|c| sh.clips.get(&c.name)),
                        ) {
                            let nf = c.frames.max(1);
                            let raw = (el * c.fps) as usize;
                            let f = if st.looping {
                                raw % nf
                            } else {
                                ended = raw >= nf;
                                raw.min(nf - 1)
                            };
                            let cols = c.cols.max(1);
                            let rows = nf.div_ceil(cols);
                            let (u, v) = ((f % cols) as f32 / cols as f32, (f / cols) as f32 / rows as f32);
                            let size = vec2(sh.asset.fw as f32, sh.asset.fh as f32) * s.scale * z;
                            let r = Rect::from_center_size(pos2(scr.min.x + s.x * w * z, scr.min.y + s.y * h * z), size);
                            let mut uv = Rect::from_min_size(pos2(u, v), vec2(1.0 / cols as f32, 1.0 / rows as f32));
                            if s.flip {
                                uv = Rect::from_min_max(pos2(uv.max.x, uv.min.y), pos2(uv.min.x, uv.max.y));
                            }
                            p.image(tex.id(), r, uv, Color32::WHITE);
                            char_rect = Some(r);
                        }
                    } else {
                        p.text(
                            scr.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("Rig asset '{}' not found", s.rig),
                            fnt(28.0),
                            theme::WARN,
                        );
                    }
                }
                if let Some(t) = art.and_then(|a| self.img(ui.ctx(), &a)) {
                    let sz = t.size_vec2() * s.scale * z;
                    let r = Rect::from_center_size(pos2(scr.min.x + s.x * w * z, scr.min.y + s.y * h * z), sz);
                    p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    char_rect = char_rect.or(Some(r));
                }
                if !st.text.is_empty() {
                    let bx = Rect::from_min_max(
                        pos2(scr.min.x + 60.0 * z, scr.max.y - 270.0 * z),
                        pos2(scr.max.x - 60.0 * z, scr.max.y - 120.0 * z),
                    );
                    p.rect_filled(bx, 14.0 * z, c4(self.g.box_col));
                    let shown = if self.g.typewriter > 0.0 { (el * self.g.typewriter) as usize } else { usize::MAX };
                    let line: String = st.text.chars().take(shown).collect();
                    if !st.speaker.is_empty() {
                        p.text(bx.min + vec2(24.0, 16.0) * z, egui::Align2::LEFT_TOP, &st.speaker, fnt(self.g.font * 0.9), accent);
                    }
                    let gal = ui.painter().layout(line, fnt(self.g.font), txt, bx.width() - 48.0 * z);
                    p.galley(bx.min + vec2(24.0 * z, if st.speaker.is_empty() { 18.0 } else { 56.0 } * z), gal, txt);
                }
                let last = k + 1 >= s.steps.len();
                button(
                    &p,
                    Rect::from_min_size(pos2(scr.min.x + 60.0 * z, scr.max.y - 100.0 * z), vec2(200.0, 64.0) * z),
                    &self.g.back_label,
                    "back",
                );
                button(
                    &p,
                    Rect::from_min_size(pos2(scr.max.x - 260.0 * z, scr.max.y - 100.0 * z), vec2(200.0, 64.0) * z),
                    if last { if s.end == 1 { "Next scene ›" } else { "Finish" } } else { &self.g.next_label },
                    "next",
                );
                button(
                    &p,
                    Rect::from_min_size(pos2(scr.min.x + 30.0 * z, scr.min.y + 30.0 * z), vec2(140.0, 54.0) * z),
                    &self.g.menu_label,
                    "menu",
                );
                p.text(
                    scr.right_top() + vec2(-20.0, 20.0) * z,
                    egui::Align2::RIGHT_TOP,
                    format!("{}  ·  step {} / {}", s.name, k + 1, s.steps.len()),
                    fnt(20.0),
                    txt.gamma_multiply(0.6),
                );
                if self.play && matches!(self.sel, Sel::Step(..)) {
                    if self.fired.len() != st.sounds.len() {
                        self.fired = vec![false; st.sounds.len()];
                    }
                    for (n, snd) in st.sounds.iter().enumerate() {
                        if !self.fired[n] && el >= snd.at && !snd.file.is_empty() {
                            self.fired[n] = true;
                            self.play_sound(&snd.file, snd.volume);
                        }
                    }
                    if ended && st.auto && !st.looping {
                        self.next(now);
                    }
                }
                if !self.play {
                    if let (Some(r), true) = (char_rect, resp.dragged()) {
                        if resp.interact_pointer_pos().is_some_and(|q| r.expand(40.0).contains(q)) {
                            let d = resp.drag_delta() / z;
                            if let Some(sc) = self.g.scenes.get_mut(i) {
                                sc.x += d.x / w;
                                sc.y += d.y / h;
                            }
                        }
                    }
                }
                match clicked {
                    Some("next") => {
                        if matches!(self.sel, Sel::Scene(_)) {
                            self.goto_step(i, 0, now);
                        }
                        self.next(now);
                    }
                    Some("back") => {
                        if k > 0 {
                            self.goto_step(i, k - 1, now);
                        } else if i > 0 && self.g.scenes[i - 1].end == 1 {
                            let last = self.g.scenes[i - 1].steps.len().saturating_sub(1);
                            self.goto_step(i - 1, last, now);
                        } else {
                            self.sel = Sel::Menu;
                            crate::sfx::play::stop();
                        }
                    }
                    Some("menu") => {
                        self.sel = Sel::Menu;
                        crate::sfx::play::stop();
                    }
                    _ => {}
                }
            }
        }
        ui.ctx().request_repaint();
    }
}
fn cover(p: &egui::Painter, t: &egui::TextureHandle, r: Rect) {
    let s = t.size_vec2();
    let k = (r.width() / s.x).max(r.height() / s.y);
    let shown = vec2(r.width() / (s.x * k), r.height() / (s.y * k));
    let uv = Rect::from_center_size(pos2(0.5, 0.5), shown);
    p.image(t.id(), r, uv, Color32::WHITE);
}

impl Tab for Scenes {
    fn forge_files(&mut self, _stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.g.scenes.is_empty() || self.g == Game::default() {
            return vec![];
        }
        self.godot_files("kiln_scenes")
            .map(|files| files.into_iter().map(|(path, bytes)| crate::auto_export::ForgeFile::new("", path, bytes)).collect())
            .unwrap_or_default()
    }
    fn undo_restore(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let (sel, t0) = (self.sel.clone(), self.t0);
        let before = self.g.scenes.len();
        self.load_entries(e, cx);
        if self.g.scenes.len() >= before {
            self.sel = sel;
        }
        self.t0 = t0;
    }
    fn shell_undo(&self) -> bool {
        true
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        for (name, lines, col) in [
            (
                "Meeting Ember",
                [("Ember", "Welcome to the forge! Everything you make here ends up in your game."), ("You", "Even the menus?")],
                [0.16, 0.08, 0.05],
            ),
            (
                "The workshop",
                [
                    ("Ember", "Rig a character, give it clips, and string them into scenes."),
                    ("Ember", "Then export a Godot project and press Play."),
                ],
                [0.05, 0.08, 0.12],
            ),
        ] {
            self.add_scene();
            if let Some(s) = self.g.scenes.last_mut() {
                s.name = name.into();
                s.bg_col = col;
                s.steps = lines.iter().map(|(who, t)| Step { speaker: (*who).into(), text: (*t).into(), ..Default::default() }).collect();
            }
        }
        self.sel = Sel::Step(0, 0);
    }
    fn open_path_active(&mut self, p: &Path, cx: &mut TabCtx) -> bool {
        if !p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e)) {
            return self.open_path(p, cx);
        }
        if self.g.scenes.is_empty() {
            self.add_scene();
        }
        let path = p.to_string_lossy().to_string();
        match self.sel {
            Sel::Menu => self.g.menu_bg = path,
            Sel::Scene(i) => {
                if let Some(s) = self.g.scenes.get_mut(i) {
                    s.bg = path;
                }
            }
            Sel::Step(i, k) => {
                if let Some(st) = self.g.scenes.get_mut(i).and_then(|s| s.steps.get_mut(k)) {
                    st.bg = path;
                }
            }
        }
        true
    }
    fn id(&self) -> &'static str {
        "scenes"
    }
    fn help(&self) -> &'static str {
        "1. In Rig, save your character with Export > Kiln asset (every clip is baked).\n2. Add a scene: pick the character, a background, music. Each step under the stage plays a clip, can show a dialogue line (speaker + text) and play sounds a number of seconds in.\n3. Play mode tries it: the stage's Next / Back / Menu buttons work, sounds play, steps with 'Go on when it ends' move on by themselves. In Edit mode drag the character to place it.\n4. Export Godot project: an empty folder becomes a runnable Godot 4 project (menu.tscn is the main scene); a folder that already has project.godot gets a kiln_scenes subfolder."
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if crate::theme::rename_key(ui.ctx()) {
            crate::theme::focus_field(ui.ctx(), "scenes_name");
        }
        let now = ui.input(|i| i.time);
        if let Some(p) = crate::ui::files::take("sc_pick") {
            self.picked(&p);
        }
        if let Some(p) = crate::ui::files::take("sc_story") {
            match crate::formats::dialogue::script_lines(&p) {
                Ok(lines) => {
                    let n = lines.len();
                    if self.add_lines(lines) {
                        notify(Level::Success, format!("Added {n} line{} from the story", if n == 1 { "" } else { "s" }));
                    }
                }
                Err(e) => notify(Level::Warn, format!("{e:#}")),
            }
        }
        if let Some(d) = crate::ui::files::take("sc_export") {
            self.export_to(&d);
        }
        if !ui.ctx().text_edit_focused() && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z)) {
            if self.hist.step(&mut self.g, false) {}
        }
        theme::top_bar(
            ui,
            "scenes",
            |ui| {
                ui.label(egui::RichText::new(&self.g.title).font(egui::FontId::new(16.0, theme::semibold())).color(theme::BONE));
                ui.add_space(8.0);
                if theme::segmented(
                    ui,
                    &mut self.play,
                    &[
                        (false, "Edit", "Lay out scenes; drag the character to place it"),
                        (true, "Play", "Try it like a player: buttons work, sounds play"),
                    ],
                ) {
                    self.t0 = now;
                    self.fired.clear();
                    if !self.play {
                        crate::sfx::play::stop();
                    }
                }
                if crate::theme::btn(ui, "⟲ Step").on_hover_text("Restart the current step (clip, typewriter, sounds)").clicked() {
                    self.t0 = now;
                    self.fired.clear();
                    crate::sfx::play::stop();
                }
            },
            |ui| {
                if theme::primary_button(ui, "export", "Export", "A Godot project. An empty folder becomes a runnable Godot 4 project; a folder with project.godot gets a kiln_scenes subfolder").clicked() { if self.g.scenes.is_empty() { notify(Level::Info, "Add a scene first"); } else { crate::ui::files::export_folder("sc_export", || { let d = crate::ui::files::Dialog::new().set_title("Export the scene viewer into this folder"); match crate::workspace::current_folder() { Some(p) => { let base = crate::ui::files::place::asset_base(&p); d.set_directory(if base.join("project.godot").is_file() { base } else { p.join("scenes_game") }) } None => d } }); } }
            },
        );
        egui::Panel::left("sc_left").default_size(240.0).min_size(200.0).max_size(320.0).frame(theme::card()).show(ui, |ui| {
            theme::fixed_panel(ui, |ui| {
                if let Sel::Scene(i) = self.sel {
                    if i < self.g.scenes.len() && theme::delete_here(ui) {
                        crate::modules::notify(
                            crate::modules::Level::Info,
                            format!("Deleted “{}”. Ctrl+Z brings it back", self.g.scenes[i].name),
                        );
                        self.g.scenes.remove(i);
                        self.sel = if self.g.scenes.is_empty() { Sel::Menu } else { Sel::Scene(i.min(self.g.scenes.len() - 1)) };
                    }
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.left(ui));
            })
        });
        egui::Panel::right("sc_right").default_size(300.0).min_size(250.0).max_size(380.0).frame(theme::card()).show(ui, |ui| {
            theme::fixed_panel(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.inspector(ui));
            })
        });
        egui::Panel::bottom("sc_steps")
            .default_size(110.0)
            .min_size(100.0)
            .max_size(140.0)
            .frame(theme::card().inner_margin(egui::Margin::same(8)))
            .show(ui, |ui| self.steps_strip(ui, now));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::INK0).inner_margin(egui::Margin::same(5)))
            .show(ui, |ui| self.stage(ui, now));
        if self.hist.changed(&self.g) && !ui.input(|i| i.pointer.any_down()) {
            self.hist.record(&self.g);
            self.rev += 1;
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        crate::modules::json_entry("scenes.json", &self.g, &Game::default())
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Scenes { rev, ..Scenes::fresh() };
        self.g = e.get("scenes.json").and_then(|b| crate::project::parse(b)).unwrap_or_default();
        self.hist.sync(&self.g);
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Scenes { rev, ..Scenes::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
}

const SCENES_RES: &str = "res://addons/kiln_scenes";

/// The scenes package (godot/addons/kiln_scenes), written at the game's root with every export.
pub const SCENES_PACKAGE: &[(&str, &str)] = &[
    ("kiln_scene_book.gd", include_str!("../../../../godot/addons/kiln_scenes/kiln_scene_book.gd")),
    ("kiln_scene.gd", include_str!("../../../../godot/addons/kiln_scenes/kiln_scene.gd")),
    ("kiln_scene_step.gd", include_str!("../../../../godot/addons/kiln_scenes/kiln_scene_step.gd")),
    ("kiln_scene_sound.gd", include_str!("../../../../godot/addons/kiln_scenes/kiln_scene_sound.gd")),
    ("kiln_scenes_ui.gd", include_str!("../../../../godot/addons/kiln_scenes/kiln_scenes_ui.gd")),
    ("kiln_scene_menu.gd", include_str!("../../../../godot/addons/kiln_scenes/kiln_scene_menu.gd")),
    ("kiln_scene_player.gd", include_str!("../../../../godot/addons/kiln_scenes/kiln_scene_player.gd")),
    ("README.md", include_str!("../../../../godot/addons/kiln_scenes/README.md")),
];

/// Builds a Godot text resource (.tres) whose sub-resources use the scenes package's scripts.
#[derive(Default)]
struct Tres {
    ext: Vec<(String, String, String)>,
    subs: String,
    n_subs: usize,
}

impl Tres {
    /// An external resource by its res:// path; "null" for an empty path.
    fn ext(&mut self, ty: &str, path: &str) -> String {
        if path.is_empty() {
            return "null".into();
        }
        let id = match self.ext.iter().find(|e| e.1 == path) {
            Some(e) => e.2.clone(),
            None => {
                let id = format!("e{}", self.ext.len() + 1);
                self.ext.push((ty.to_string(), path.to_string(), id.clone()));
                id
            }
        };
        format!("ExtResource(\"{id}\")")
    }
    fn script(&mut self, file: &str) -> String {
        self.ext("Script", &format!("{SCENES_RES}/{file}"))
    }
    /// A sub-resource with a package script; returns its id. Sub-resources are written
    /// before the ones that use them, as Godot needs.
    fn sub(&mut self, id: &str, script: &str, props: Vec<(&str, String)>) -> String {
        let script = self.script(script);
        self.subs += &format!("[sub_resource type=\"Resource\" id=\"{id}\"]\nscript = {script}\n");
        for (k, v) in props {
            self.subs += &format!("{k} = {v}\n");
        }
        self.subs += "\n";
        self.n_subs += 1;
        id.to_string()
    }
    /// A typed array of sub-resources, as Godot writes it.
    fn list(&mut self, script: &str, ids: &[String]) -> String {
        let script = self.script(script);
        let items: Vec<String> = ids.iter().map(|i| format!("SubResource(\"{i}\")")).collect();
        format!("Array[{script}]([{}])", items.join(", "))
    }
    fn finish(mut self, props: Vec<(&str, String)>) -> String {
        let book = self.script("kiln_scene_book.gd");
        let ext: Vec<String> = self.ext.iter().map(|(t, p, i)| format!("[ext_resource type=\"{t}\" path=\"{p}\" id=\"{i}\"]")).collect();
        let mut out = format!(
            "[gd_resource type=\"Resource\" script_class=\"KilnSceneBook\" load_steps={} format=3]\n\n{}\n\n{}[resource]\nscript = {book}\n",
            self.ext.len() + self.n_subs + 1,
            ext.join("\n"),
            self.subs
        );
        for (k, v) in props {
            out += &format!("{k} = {v}\n");
        }
        out
    }
}

fn text(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}
fn num(f: f32) -> String {
    if f.fract() == 0.0 { format!("{f:.1}") } else { f.to_string() }
}
fn color(c: &[f32], alpha: f32) -> String {
    format!("Color({}, {}, {}, {})", num(c[0]), num(c[1]), num(c[2]), num(alpha))
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/scenes/tabs/scenes/tests.rs"]
mod tests;
