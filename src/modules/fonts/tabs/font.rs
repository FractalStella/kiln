use crate::modules::fonts::key_lists::FONTS;
use crate::modules::{Level, Tab, TabCtx, UndoNext, notify};
use crate::ui::files;
use crate::ui::history::{self, Recorder};
use crate::util::text::pl;
use crate::{gpu::Gpu, theme};
use eframe::{egui, egui_wgpu};
use egui::{Color32, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, mpsc};

#[path = "font/bars.rs"]
mod bars;
#[path = "font/build.rs"]
mod build;
#[path = "font/canvas.rs"]
mod canvas;
#[path = "font/chars.rs"]
pub mod chars;
#[path = "font/doc.rs"]
mod doc;
#[path = "font/docks.rs"]
mod docks;
#[path = "font/export.rs"]
mod export;
#[path = "font/fallback.rs"]
pub mod fallback;
#[path = "font/find.rs"]
mod find;
#[path = "font/grid.rs"]
mod grid;
#[path = "font/ink.rs"]
mod ink;
#[path = "font/kern.rs"]
mod kern;
#[path = "font/marks.rs"]
mod marks;
#[path = "font/names.rs"]
mod names;
#[path = "font/pages.rs"]
mod pages;
#[path = "font/paper.rs"]
mod paper;
#[path = "font/pen.rs"]
mod pen;
#[path = "font/props.rs"]
mod props;
#[path = "font/sets.rs"]
mod sets;
#[path = "font/sheet.rs"]
pub mod sheet;
#[path = "font/trace.rs"]
pub mod trace;
#[path = "font/ttf.rs"]
pub mod ttf;
#[path = "font/type_test.rs"]
mod type_test;

use doc::{Doc, Pages, step_name};
use ink::{Drawing, Drawings, Ink, changed, compose, flood, full_image, ink_box, shift, stamp, strip_dot, thumb_image};
use pages::Done;
use pen::Pen;

pub const CELL: usize = 512;
const BASE: f32 = 360.0;
const UNIT: f32 = 2.5;
const THUMB: usize = 128;
/// Undo keeps this many steps, and as many as fit in this much memory.
const STEPS: usize = 200;
const STEP_BYTES: usize = 128 * 1024 * 1024;
/// What a step keeps besides drawings, roughly.
const DOC_BYTES: usize = 16 * 1024;
/// Settings that could not be read are kept in the project under this name.
const UNREAD_DOC: &str = "font-unread.json";

pub fn new(_g: &Gpu, _rs: &egui_wgpu::RenderState) -> Box<dyn Tab> {
    Box::new(FontTab::default())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Draw,
    Paper,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Pen,
    Nib,
    Brush,
    Eraser,
    Fill,
    Move,
}
/// Each tool: its icon, name, id in the key list and what it does.
const TOOLS: [(Tool, &str, &str, &str, &str); 6] = [
    (Tool::Pen, "pen", "Pen", "pen", "Even round line"),
    (Tool::Nib, "nib", "Calligraphy nib", "nib", "Flat angled nib: thick and thin strokes"),
    (Tool::Brush, "brush", "Brush", "brush", "Thins out when you move fast"),
    (Tool::Eraser, "eraser", "Eraser", "eraser", "Rub ink out. The right mouse button erases with any tool"),
    (Tool::Fill, "bucket", "Fill", "fill", "Fill a closed outline. Right-click removes a whole blob"),
    (Tool::Move, "move", "Move", "move", "Drag the whole character. Shift+arrows nudge it"),
];

struct Thumb {
    of: Arc<Drawing>,
    tex: egui::TextureHandle,
    ink: Ink,
}

pub struct FontTab {
    doc: Doc,
    pages: Pages,
    /// Both as `rev` last counted them.
    seen: (Doc, Pages),
    rev: u64,
    sections: Vec<(String, Vec<char>)>,
    list: Vec<char>,
    sel: char,
    tool: Tool,
    size: f32,
    nib_deg: f32,
    steady: f32,
    cam: crate::ui::canvas2d::View2D,
    fit_k: f32,
    guide_letter: bool,
    pen_pressure: bool,
    pressure: Option<f32>,
    pen: Option<Pen>,
    /// The drawing being moved, as it was, and where it was taken.
    moving: Option<(Arc<Drawing>, Pos2)>,
    undo: Recorder<Doc>,
    /// The copied drawing and the text that went to the clipboard with it.
    clip: Option<(String, Arc<Drawing>)>,
    canvas: Option<egui::TextureHandle>,
    canvas_for: Option<(char, Option<Arc<Drawing>>)>,
    thumbs: HashMap<char, Thumb>,
    preview: String,
    preview_px: f32,
    only_missing: bool,
    show: grid::Show,
    faint: bool,
    threshold: f32,
    todo: Vec<&'static str>,
    lig_new: String,
    /// What the grid is searched for.
    find: String,
    /// The characters typed to make kerning pairs with.
    pair_new: String,
    view: View,
    asker: files::Asker,
    /// What the background finished.
    done: (mpsc::Sender<Done>, mpsc::Receiver<Done>),
    /// The user's fallback font and the file it was read from; None when it cannot be read.
    own_font: (String, Option<ab_glyph::FontArc>),
    /// Files of the project that could not be read, saved again as they are.
    unread: Vec<(String, Vec<u8>)>,
}
impl Default for FontTab {
    fn default() -> Self {
        FontTab {
            doc: Doc::default(),
            pages: Pages::default(),
            seen: Default::default(),
            rev: 0,
            sections: vec![],
            list: vec![],
            sel: 'A',
            tool: Tool::Pen,
            size: 34.0,
            nib_deg: 40.0,
            steady: 0.35,
            cam: crate::ui::canvas2d::View2D::new(crate::ui::canvas2d::Anchor::Center, 1.0, 0.05, 64.0),
            // As the camera starts, so the first frame fits the drawing in its area.
            fit_k: 1.0,
            guide_letter: true,
            pen_pressure: true,
            pressure: None,
            pen: None,
            moving: None,
            undo: Recorder::new(Doc::default(), STEPS, STEP_BYTES),
            clip: None,
            canvas: None,
            canvas_for: None,
            thumbs: HashMap::new(),
            preview: "The quick brown fox jumps over the lazy dog 0123456789".into(),
            preview_px: 48.0,
            only_missing: false,
            show: grid::Show::All,
            faint: false,
            threshold: 0.55,
            todo: vec![],
            lig_new: String::new(),
            find: String::new(),
            pair_new: String::new(),
            view: View::Draw,
            asker: files::Asker::default(),
            done: mpsc::channel(),
            own_font: Default::default(),
            unread: vec![],
        }
    }
}

fn slug(name: &str) -> String {
    let s: String = name.trim().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "font".into() } else { s }
}

impl FontTab {
    fn rebuild_list(&mut self) {
        let mut seen: HashSet<char> = HashSet::new();
        let mut out: Vec<(String, Vec<char>)> = vec![];
        let ok = |c: &char| !c.is_whitespace() && !c.is_control();
        for s in chars::SETS {
            if self.doc.sets.iter().any(|x| x == s.id) {
                let v: Vec<char> = s.chars.chars().filter(|c| seen.insert(*c)).collect();
                if !v.is_empty() {
                    out.push((s.name.to_string(), v));
                }
            }
        }
        let extra: Vec<char> = self.doc.custom.chars().filter(ok).filter(|c| seen.insert(*c)).collect();
        if !extra.is_empty() {
            out.push(("Extra characters".into(), extra));
        }
        let ligs: Vec<char> = self.doc.ligs.iter().map(|l| l.cp).filter(|c| seen.insert(*c)).collect();
        if !ligs.is_empty() {
            out.push(("Ligatures".into(), ligs));
        }
        let mut rest: Vec<char> = self.doc.drawings.keys().copied().filter(|c| seen.insert(*c)).collect();
        rest.sort_unstable();
        if !rest.is_empty() {
            out.push(("Drawn, not in a set".into(), rest));
        }
        self.list = out.iter().flat_map(|s| s.1.iter().copied()).collect();
        self.sections = out;
        if !self.list.contains(&self.sel) {
            if let Some(c) = self.list.first() {
                self.sel = *c;
            }
        }
    }
    /// Adds a ligature and picks it; says why when it cannot.
    fn add_lig(&mut self, seq: &str) {
        match self.doc.add_lig(seq) {
            Ok(Some(c)) => self.sel = c,
            Ok(None) => {}
            Err(why) => notify(Level::Warn, why),
        }
    }
    /// Whether the font has a picture of `c`, drawn or borrowed.
    fn covers(&self, c: char) -> bool {
        let borrowed =
            || self.own_font().is_some_and(|f| fallback::has(f, c)) || fallback::builtin().iter().any(|f| fallback::has(&f.font, c));
        self.doc.is_drawn(c) || self.doc.fallback && borrowed()
    }
    fn own_font(&self) -> Option<&ab_glyph::FontArc> {
        self.own_font.1.as_ref()
    }
    /// Makes a step of undo of what changed since the last one.
    fn keep_step(&mut self) {
        self.undo.keep(&self.doc, |a, b| (step_name(a, b), DOC_BYTES + 2 * CELL * CELL * changed(&a.drawings, &b.drawings).len()));
    }
    fn sync_textures(&mut self, ctx: &egui::Context) {
        self.thumbs.retain(|c, _| self.doc.drawings.contains_key(c));
        for (c, drawing) in &self.doc.drawings {
            if self.thumbs.get(c).is_some_and(|t| Arc::ptr_eq(&t.of, drawing)) {
                continue;
            }
            let Some(ink) = ink_box(drawing) else {
                self.thumbs.remove(c);
                continue;
            };
            let img = thumb_image(drawing);
            match self.thumbs.get_mut(c) {
                Some(t) => {
                    t.tex.set(img, egui::TextureOptions::LINEAR);
                    (t.of, t.ink) = (drawing.clone(), ink);
                }
                None => {
                    let tex = ctx.load_texture(format!("font_thumb_{}", *c as u32), img, egui::TextureOptions::LINEAR);
                    self.thumbs.insert(*c, Thumb { of: drawing.clone(), tex, ink });
                }
            }
        }
        let now = self.doc.drawings.get(&self.sel);
        let shown = self.canvas_for.as_ref().is_some_and(|(c, of)| *c == self.sel && of.as_ref().map(Arc::as_ptr) == now.map(Arc::as_ptr));
        if !shown || self.canvas.is_none() {
            let img = full_image(now.map(|d| &***d));
            match &mut self.canvas {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.canvas = Some(ctx.load_texture("font_canvas", img, egui::TextureOptions::LINEAR)),
            }
            self.canvas_for = Some((self.sel, now.cloned()));
        }
    }
    fn drawn(&self, chars: &[char]) -> usize {
        chars.iter().filter(|c| self.doc.is_drawn(**c)).count()
    }

    fn run(&mut self, ctx: &egui::Context, what: &str) {
        match what {
            "ttf" => self.export_font(),
            "template" => self.export_template(),
            "import" => files::pick_many(&self.asker.key("font_pages"), || {
                files::Dialog::new()
                    .set_title("Filled-in template pages (scans, photos or edited PNGs)")
                    .add_filter("Images", &crate::imgfmt::EXTS)
            }),
            "fallback" => files::pick(&self.asker.key("font_fallback"), || {
                files::Dialog::new().set_title("Fallback font").add_filter("Fonts", &["ttf", "otf", "ttc"])
            }),
            "accents" => match self.doc.build_accents(&self.list) {
                0 => notify(
                    Level::Warn,
                    "Nothing to build. Draw the base letters and the accent marks first (turn on the \"Accent marks\" set), and turn on a set with accented letters",
                ),
                n => notify(Level::Success, pl(format!("Built {n} accented letter(s), to touch up like any other character"))),
            },
            "clear" => {
                self.doc.drawings.remove(&self.sel);
            }
            "copy" => {
                let text = self.doc.label(self.sel);
                ctx.copy_text(text.clone());
                if let Some(d) = self.doc.drawings.get(&self.sel) {
                    self.clip = Some((text, d.clone()));
                }
            }
            "paste" => {
                if let Some((_, d)) = &self.clip {
                    self.doc.drawings.insert(self.sel, d.clone());
                }
            }
            _ => {}
        }
    }

    /// Ctrl+C and Ctrl+V. The copied drawing is pasted while the clipboard holds the text that went with it; a picture
    /// from elsewhere becomes the drawing.
    fn clipboard(&mut self, ctx: &egui::Context) {
        for event in ctx.input(|i| i.events.clone()) {
            match event {
                egui::Event::Copy => self.run(ctx, "copy"),
                egui::Event::Paste(text) if self.clip.as_ref().is_some_and(|c| c.0 == text.trim()) => self.run(ctx, "paste"),
                egui::Event::PasteImage(picture) => self.doc.draw(self.sel, ink::from_picture(&picture)),
                _ => {}
            }
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() || self.drawing_now() {
            return;
        }
        if let Some(redo) = crate::ui::keymap::undo_pressed(ctx) {
            self.undo_step(redo);
        }
        let on = |id: &str| FONTS.take(ctx, id);
        if self.view == View::Paper {
            if on("draw") {
                self.view = View::Draw;
            }
            return;
        }
        self.clipboard(ctx);
        // The nudges first: a plain arrow would also answer to Shift with it.
        for (dx, dy, id) in [(-4, 0, "nudge_left"), (4, 0, "nudge_right"), (0, -4, "nudge_up"), (0, 4, "nudge_down")] {
            if on(id) {
                if let Some(d) = self.doc.drawings.get(&self.sel) {
                    let moved = shift(d, dx, dy);
                    self.doc.draw(self.sel, moved);
                }
            }
        }
        let at = self.list.iter().position(|c| *c == self.sel).unwrap_or(0);
        if on("next") {
            if let Some(c) = self.list.get(at + 1) {
                self.sel = *c;
            }
        }
        if on("previous") && at > 0 {
            self.sel = self.list[at - 1];
        }
        if on("clear") {
            self.run(ctx, "clear");
        }
        for (t, _, _, id, _) in TOOLS {
            if on(id) {
                self.tool = t;
            }
        }
        if on("smaller") {
            self.size = (self.size / 1.15).max(4.0);
        }
        if on("bigger") {
            self.size = (self.size * 1.15).min(160.0);
        }
    }

    /// The project's files of this font.
    fn entries(&self) -> Vec<(String, Vec<u8>)> {
        if self.doc == Doc::default() && self.pages == Pages::default() && self.unread.is_empty() {
            return vec![];
        }
        // One file: the settings, then the template pages that were saved from them.
        let mut whole = serde_json::to_value(&self.doc).unwrap_or_default();
        if let (Some(all), Ok(serde_json::Value::Object(pages))) = (whole.as_object_mut(), serde_json::to_value(&self.pages)) {
            all.extend(pages);
        }
        let mut out = vec![("font.json".to_string(), serde_json::to_vec(&whole).unwrap_or_default())];
        let mut drawn: Vec<(&char, &Arc<Drawing>)> = self.doc.drawings.iter().collect();
        drawn.sort_unstable_by_key(|d| *d.0);
        out.extend(drawn.into_iter().map(|(c, d)| (drawing_file(*c), d.packed().to_vec())));
        // One that was drawn anew takes the place of the picture that could not be read.
        let unread = self.unread.iter().filter(|u| !out.iter().any(|o| o.0 == u.0)).cloned().collect::<Vec<_>>();
        out.extend(unread);
        out
    }

    fn load(&mut self, entries: &HashMap<String, Vec<u8>>) {
        let rev = self.rev + 1;
        *self = FontTab { rev, ..FontTab::default() };
        if let Some(settings) = entries.get("font.json") {
            match crate::project::parse::<Doc>(settings) {
                Some(doc) => {
                    self.doc = doc;
                    self.pages = crate::project::parse(settings).unwrap_or_default();
                }
                None => self.unread.push((UNREAD_DOC.into(), settings.clone())),
            }
        }
        for (name, bytes) in entries {
            if name == UNREAD_DOC {
                self.unread.push((name.clone(), bytes.clone()));
            }
            let Some(c) = drawing_of(name) else { continue };
            match Drawing::unpack(bytes) {
                Some(drawing) if drawing.is_blank() => {}
                Some(drawing) => {
                    self.doc.drawings.insert(c, drawing);
                }
                None => {
                    crate::project::note_damage(format!("the drawing of {}", self.doc.label(c)));
                    self.unread.push((name.clone(), bytes.clone()));
                }
            }
        }
        self.seen = (self.doc.clone(), self.pages.clone());
        self.undo = Recorder::new(self.doc.clone(), STEPS, STEP_BYTES);
    }
    /// Counts a change since the last time, so that the file is known to be unsaved.
    fn notice_change(&mut self) {
        if self.doc != self.seen.0 || self.pages != self.seen.1 {
            self.rev += 1;
            self.seen = (self.doc.clone(), self.pages.clone());
        }
    }
}

/// The project file of the drawing of `c`, and back.
fn drawing_file(c: char) -> String {
    format!("g/{:04X}.png", c as u32)
}
fn drawing_of(file: &str) -> Option<char> {
    char::from_u32(u32::from_str_radix(file.strip_prefix("g/")?.strip_suffix(".png")?, 16).ok()?)
}

impl Tab for FontTab {
    fn undo_step(&mut self, redo: bool) -> bool {
        if self.drawing_now() {
            return true;
        }
        self.keep_step();
        let before = self.doc.clone();
        if self.undo.step(&mut self.doc, redo) {
            if let [c] = changed(&before.drawings, &self.doc.drawings)[..] {
                self.sel = c;
            }
        }
        true
    }
    fn undo_next(&self, redo: bool) -> UndoNext {
        self.undo.next(&self.doc, redo, step_name)
    }
    fn forge_files(&mut self, stem: &str, _cx: &mut TabCtx) -> Vec<crate::auto_export::ForgeFile> {
        if self.doc.drawings.is_empty() {
            return vec![];
        }
        self.rebuild_list();
        let (making, name) = (self.making(), format!("{stem}.ttf"));
        // A font with only dust in it makes no file.
        let make = move || Ok(making.build().map(|made| vec![(name, made.bytes)]).unwrap_or_default());
        vec![crate::auto_export::ForgeFile::set("fonts", make)]
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        let drawn = self.doc.drawings.len();
        if drawn == 0 {
            return vec![];
        }
        let (making, file) = (self.making(), format!("{}.ttf", slug(&self.doc.name)));
        let files = Arc::new(move || making.build().map(|made| vec![(file.clone(), made.bytes)]).unwrap_or_default());
        vec![crate::project::assets::Provided {
            source: "fonts".into(),
            kind: crate::project::assets::Kind::Other,
            name: format!("Font {}", self.doc.name),
            detail: pl(format!("{drawn} drawn character(s)")),
            files,
        }]
    }
    fn id(&self) -> &'static str {
        "font"
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.menu_rows(ui);
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.export_card(ui);
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        let ctx = ui.ctx().clone();
        if let Some(paths) = files::take_many(&self.asker.key("font_pages")) {
            self.import_pages(paths);
        }
        if let Some(p) = files::take(&self.asker.key("font_fallback")) {
            self.doc.fallback_font = p.display().to_string();
        }
        if self.own_font.0 != self.doc.fallback_font {
            self.own_font = (self.doc.fallback_font.clone(), fallback::own(&self.doc.fallback_font));
        }
        self.take_done();
        self.rebuild_list();
        self.keys(&ctx);
        self.sync_textures(&ctx);
        self.status(ui);
        self.docks_ui(ui);
        crate::ui::open_items::files(ui, "font");
        self.draw_bar(ui);
        match self.view {
            View::Draw => {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.canvas_ui(ui));
            }
            View::Paper => {
                let frame = egui::Frame::new().inner_margin(egui::Margin::same(theme::size::GAP_L as i8));
                egui::CentralPanel::default().frame(frame).show(ui, |ui| self.paper_view(ui));
            }
        }
        for t in std::mem::take(&mut self.todo) {
            self.run(&ctx, t);
        }
        if history::settled(&ctx) && !self.drawing_now() {
            self.keep_step();
        }
        self.notice_change();
    }
    /// Pages printed or read while another tab is shown belong to the file too: a save in between must have them.
    fn while_hidden(&mut self, _ctx: &egui::Context) {
        if self.take_done() {
            self.notice_change();
        }
    }
    fn open_path_active(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let img = p.extension().and_then(|e| e.to_str()).is_some_and(|e| crate::imgfmt::is_ext(e));
        if !img {
            return false;
        }
        if self.pages.layouts.is_empty() {
            notify(Level::Warn, "Export a template from this project first; pictures dropped here are read as filled-in template pages");
            return true;
        }
        self.import_pages(vec![p.to_path_buf()]);
        true
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        self.entries()
    }
    fn load_entries(&mut self, entries: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        self.load(entries);
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = FontTab { rev, ..FontTab::default() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn commands(&self) -> Vec<(String, String)> {
        [
            ("Export font as .ttf", "ttf"),
            ("Export font template pages", "template"),
            ("Import filled template pages", "import"),
            ("Build missing accented letters", "accents"),
            ("Clear this character", "clear"),
        ]
        .iter()
        .map(|(l, i)| (l.to_string(), i.to_string()))
        .collect()
    }
    fn run_command(&mut self, id: &str) {
        if let Some(t) = ["ttf", "template", "import", "accents", "clear"].iter().find(|t| **t == id) {
            self.todo.push(t);
        }
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        let strokes: [(char, &[(f32, f32)]); 4] = [
            ('A', &[(150.0, 360.0), (256.0, 80.0), (362.0, 360.0)]),
            (
                'B',
                &[
                    (180.0, 360.0),
                    (180.0, 80.0),
                    (300.0, 110.0),
                    (300.0, 200.0),
                    (180.0, 220.0),
                    (330.0, 260.0),
                    (320.0, 350.0),
                    (180.0, 360.0),
                ],
            ),
            ('a', &[(320.0, 200.0), (220.0, 190.0), (190.0, 290.0), (250.0, 360.0), (320.0, 300.0), (320.0, 190.0), (330.0, 360.0)]),
            ('o', &[(256.0, 180.0), (190.0, 270.0), (256.0, 360.0), (322.0, 270.0), (256.0, 180.0)]),
        ];
        for (c, pts) in strokes {
            let mut m = vec![0u8; CELL * CELL];
            for w in pts.windows(2) {
                for i in 0..=60 {
                    let t = i as f32 / 60.0;
                    stamp(&mut m, w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t, 17.0, 17.0, 0.0, false);
                }
            }
            self.doc.draw(c, m);
        }
        let mut m = self.doc.drawings[&'A'].to_vec();
        for i in 0..=40 {
            stamp(&mut m, 200.0 + i as f32 * 2.8, 260.0, 14.0, 14.0, 0.0, false);
        }
        self.doc.draw('A', m);
        kern::add(&mut self.doc.kern, 'A', "Bao".chars());
        for by in self.doc.kern.values_mut().flat_map(|after| after.values_mut()) {
            *by = -18;
        }
        self.doc.marks = BTreeMap::from([('A', marks::Mark::Checked), ('a', marks::Mark::Redraw)]);
        self.preview = "A Baobab".into();
        self.view = match crate::dev_env("KILN_SHOT_FONT_VIEW").as_deref() {
            Ok("paper") => View::Paper,
            _ => View::Draw,
        };
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/fonts/tabs/font/tests.rs"]
mod tests;
