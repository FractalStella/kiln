pub use crate::gfx::brush::{engine, model, settings, tips};

use crate::gfx::brush::editor::panel;
use crate::gfx::brush::samples::Previews;
use crate::modules::{Level, Tab, TabCtx, UndoNext, notify};
use crate::theme;
use crate::ui::background::{self, Pending};
use crate::ui::dialog::{self, Answer};
use crate::ui::files;
use crate::ui::history::{self, Recorder};
use crate::util::color::luma;
use eframe::egui;
use engine::Look;
use model::Brush;
use std::collections::HashMap;

mod docks;
mod paper;

/// The paper's picture is this wide; its height follows the room, so a narrow window does not leave half the area
/// empty. In steps, because each new height draws the strokes again.
const CW: usize = 720;
const CH_LEAST: usize = 500;
const CH_MOST: usize = 1000;
const CH_STEP: f32 = 50.0;
/// Seconds Draw slowly takes over all the sample strokes.
const DRAW_TIME: f32 = 3.0;

/// The brush editor in this module: every setting, and nothing of its own beside them.
struct EditorHost;
impl panel::Host for EditorHost {
    fn owner(&self) -> &'static str {
        "brushes"
    }
    // The tip's picture is here.
    fn opens(&self, group: &str) -> bool {
        group == panel::SHAPE
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
#[serde(default)]
struct SetInfo {
    cur: usize,
    main: [u8; 3],
    second: [u8; 3],
    bg: u8,
}
impl Default for SetInfo {
    fn default() -> Self {
        SetInfo { cur: 0, main: [36, 40, 70], second: [214, 90, 60], bg: 0 }
    }
}

/// The one dark background the strokes are drawn on; Paper and Colours are light.
const DARK_PAPER: u8 = 1;
/// Inks darker than this are lightened on the Dark background, by this share of the way to white.
const DARK_INK: f32 = 0.4;
const INK_LIFT: f32 = 0.7;

pub struct Brushes {
    /// The brushes with a tab over the paper, in order, by `open_items::by_name`.
    open: Vec<(String, usize)>,
    set: Vec<Brush>,
    info: SetInfo,
    seen: (Vec<Brush>, SetInfo),
    rev: u64,
    paper: paper::Paper,
    /// The stroke pictures of the set's rows.
    previews: Previews,
    editor: panel::State,
    playing: bool,
    saved: Option<Vec<(std::path::PathBuf, Brush)>>,
    saved_rev: u64,
    todo: Vec<String>,
    /// The brush in hand, while Kiln asks about deleting it.
    ask_delete: bool,
    /// The file and name of a brush of My brushes, while Kiln asks about deleting it.
    ask_forget: Option<(std::path::PathBuf, String)>,
    undo: Recorder<Vec<Brush>>,
    /// Brushes of the file that this version cannot read, saved again as they came.
    unread: Vec<Vec<u8>>,
    asker: files::Asker,
    shelf: Option<crate::gfx::brush::library::Shelf>,
    /// Brush files being read, in the order they were picked, and since when.
    coming: std::collections::VecDeque<(std::time::Instant, Option<Pending<Vec<ReadFile>>>)>,
    /// The set on its way to My brushes: how many were new, and what went wrong.
    keeping: Option<Pending<(usize, Vec<String>)>>,
}
/// A brush file's name and what was in it.
type ReadFile = (String, std::io::Result<crate::formats::brushes::Import>);

fn read_files(paths: &[std::path::PathBuf]) -> Vec<ReadFile> {
    let name = |p: &std::path::Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    paths.iter().map(|p| (name(p), std::fs::read(p).map(|b| crate::formats::brushes::read(&b)))).collect()
}

/// The brush every new set starts with, as it came.
fn is_starter(b: &Brush) -> bool {
    let fresh = model::preset("Inking pen");
    b.name == fresh.name && b.author == fresh.author && b.vals == fresh.vals && b.pics == fresh.pics
}

/// The brushes of the set that "Save all" adds: not the untouched starting brush, and none My brushes has already (Paint
/// may have changed it there since).
fn new_ones(set: &[Brush], kept: &[(std::path::PathBuf, Brush)]) -> Vec<Brush> {
    set.iter().filter(|b| !is_starter(b) && !kept.iter().any(|(_, k)| k.uuid == b.uuid)).cloned().collect()
}
/// How many steps undo keeps, and how much memory they may take.
const STEPS: usize = 100;
const STEP_BYTES: usize = 64 << 20;

/// Roughly what one more copy of a brush takes.
fn size_of_brush(b: &Brush) -> usize {
    std::mem::size_of::<Brush>() + b.pics.iter().map(|p| p.png.len() + p.frames.iter().map(Vec::len).sum::<usize>()).sum::<usize>()
}

/// What changed between two sets, for "Undo ...".
fn step_name(before: &[Brush], after: &[Brush]) -> &'static str {
    match after.len().cmp(&before.len()) {
        std::cmp::Ordering::Greater => "add brush",
        std::cmp::Ordering::Less => "delete brush",
        std::cmp::Ordering::Equal => "change brush",
    }
}

pub fn new() -> Box<dyn Tab> {
    Box::new(Brushes::fresh())
}

impl Brushes {
    /// The open brushes of the set as tabs. A tab that is closed stays in the set.
    fn brush_tabs(&mut self, ui: &mut egui::Ui) {
        use crate::ui::open_items::{self, Item, Picture, Strip};
        let keys = open_items::by_name(self.set.iter().map(|b| b.name.as_str()));
        let cur = keys.get(self.info.cur).cloned();
        open_items::settle(&mut self.open, &keys, cur.as_ref());
        let mut new = false;
        let strip = Strip { id: "brush_tabs", thing: "brush", open: &mut self.open, cur };
        let out = strip.show(
            ui,
            |k| Some(Item { name: k.0.clone(), tip: String::new(), unsaved: false, picture: Picture::Glyph("brush") }),
            |ui| new = theme::icon_btn(ui, "plus", "New brush").clicked(),
        );
        if let Some(i) = out.show.or(out.rename.clone()).and_then(|k| keys.iter().position(|o| *o == k)) {
            self.info.cur = i;
        }
        if out.rename.is_some() {
            docks::bring_settings(ui.ctx());
            crate::theme::focus_field(ui.ctx(), "brushes_name");
        }
        if new {
            self.todo.push("new".into());
        }
    }

    fn delete_question(&mut self, ctx: &egui::Context) {
        let Some(name) = self.set.get(self.info.cur).filter(|_| self.ask_delete).map(|b| b.name.clone()) else { return };
        let answer = dialog::confirm(ctx, "Delete brush", format!("Delete \"{name}\" from this set?"), "Delete");
        self.ask_delete = answer.waiting();
        if answer == Answer::Main && self.set.len() > 1 {
            self.set.remove(self.info.cur);
            self.info.cur = self.info.cur.saturating_sub(1);
        }
    }

    /// Asks before a brush leaves My brushes: its file goes, and no undo brings it back.
    fn forget_question(&mut self, ctx: &egui::Context) {
        let Some((path, name)) = &self.ask_forget else { return };
        let question = format!("Delete \"{name}\" from My brushes? It goes from Paint too, for good.");
        let answer = dialog::confirm(ctx, "Delete brush", question, "Delete");
        if answer == Answer::Main {
            if let Err(e) = crate::gfx::brush::library::remove(path) {
                notify(Level::Error, format!("{e:#}"));
            }
            self.saved = None;
        }
        if !answer.waiting() {
            self.ask_forget = None;
        }
    }

    /// Reads these files beside the window: a pack of a hundred brushes takes seconds. `take_files` adds them.
    fn add_files(&mut self, paths: Vec<std::path::PathBuf>) {
        self.coming.push_back((std::time::Instant::now(), Some(background::start(move || read_files(&paths)))));
    }

    /// Takes what the work beside the window has ready.
    fn take_ready(&mut self) {
        while let Some(found) = self.coming.front_mut().and_then(|(_, f)| background::done(f)) {
            self.coming.pop_front();
            match found {
                Some(files) => self.take_files(files),
                None => notify(Level::Error, "The brush files could not be read"),
            }
        }
        if let Some((kept, failed)) = background::done(&mut self.keeping).flatten() {
            self.saved = None;
            if let Some(e) = failed.first() {
                notify(Level::Error, crate::util::text::pl(format!("{} brush(es) could not be saved: {e}", failed.len())));
            } else if kept == 0 {
                notify(Level::Info, "My brushes has all of them already");
            }
            if kept > 0 {
                notify(Level::Success, crate::util::text::pl(format!("Saved {kept} brush(es) to My brushes")));
            }
        }
    }

    /// Adds the brushes of these files to the set and goes to the first of them.
    fn take_files(&mut self, files: Vec<ReadFile>) {
        let mut first = None;
        for (name, found) in files {
            let found = match found {
                Ok(f) => f,
                Err(e) => {
                    notify(Level::Error, format!("{name} could not be read: {e}"));
                    continue;
                }
            };
            if found.unread > 0 {
                notify(Level::Warn, crate::util::text::pl(format!("{} brush(es) in {name} could not be read", found.unread)));
            } else if found.brushes.is_empty() {
                notify(Level::Warn, format!("{name} is not a brush file"));
            }
            for mut b in found.brushes {
                // The same file again shows the brush it gave before.
                let at = self.set.iter().position(|x| *x == b).unwrap_or_else(|| {
                    if self.set.iter().any(|x| x.uuid == b.uuid) {
                        b.uuid = model::new_uuid();
                    }
                    self.set.push(b);
                    self.set.len() - 1
                });
                first.get_or_insert(at);
            }
        }
        if let Some(at) = first {
            self.info.cur = at;
        }
    }

    /// Makes one undo step of what changed in the brushes. Which one is in hand, the paper and the try colours are no
    /// steps: they change nothing in a brush.
    fn keep_step(&mut self) {
        self.undo.keep(&self.set, |before, now| (step_name(before, now).to_string(), 2 * now.iter().map(size_of_brush).sum::<usize>()));
    }

    fn fresh() -> Brushes {
        let set = vec![model::preset("Inking pen")];
        Brushes {
            open: vec![],
            set: set.clone(),
            info: SetInfo::default(),
            seen: (vec![], SetInfo::default()),
            rev: 0,
            paper: paper::Paper::default(),
            previews: Previews::default(),
            editor: panel::State::default(),
            playing: true,
            saved: None,
            saved_rev: 0,
            todo: vec![],
            ask_delete: false,
            ask_forget: None,
            undo: Recorder::new(set, STEPS, STEP_BYTES),
            unread: vec![],
            asker: files::Asker::default(),
            shelf: None,
            coming: Default::default(),
            keeping: None,
        }
    }
    fn cur(&mut self) -> &mut Brush {
        self.info.cur = self.info.cur.min(self.set.len() - 1);
        &mut self.set[self.info.cur]
    }
    fn look(&self) -> Look {
        // A dark ink disappears on the Dark background, so the preview draws it lightened there.
        let dark_bg = self.info.bg == DARK_PAPER;
        let f = |c: [u8; 3]| {
            let c = c.map(|v| v as f32 / 255.0);
            if dark_bg && luma(c) < DARK_INK { c.map(|v| v + (1.0 - v) * INK_LIFT) } else { c }
        };
        Look { main: f(self.info.main), second: f(self.info.second), bg: self.info.bg }
    }
    fn saved(&mut self) -> &mut Vec<(std::path::PathBuf, Brush)> {
        // Paint saves into the same library: list it again when it changed.
        let rev = crate::gfx::brush::library::revision();
        if self.saved.is_none() || self.saved_rev != rev {
            self.saved = Some(crate::gfx::brush::library::list());
            self.saved_rev = rev;
        }
        self.saved.as_mut().unwrap()
    }

    fn run(&mut self, what: &str) {
        let b = self.cur().clone();
        let stem = b.file_stem();
        match what {
            "save_lib" => match crate::gfx::brush::library::save(&b) {
                Ok(_) => {
                    self.saved = None;
                    notify(Level::Success, format!("Saved \"{}\" to My brushes", b.name));
                }
                Err(e) => notify(Level::Error, format!("{e:#}")),
            },
            "save_all" if self.keeping.is_none() => {
                let (set, open) = (self.set.clone(), background::saving());
                self.keeping = Some(background::start(move || {
                    let _open = open;
                    let new = new_ones(&set, &crate::gfx::brush::library::list());
                    let failed: Vec<String> =
                        new.iter().filter_map(|b| crate::gfx::brush::library::save(b).err()).map(|e| format!("{e:#}")).collect();
                    (new.len() - failed.len(), failed)
                }));
            }
            "new" => {
                self.set.push(Brush::default());
                self.info.cur = self.set.len() - 1;
            }
            "dup" => {
                let mut c = b.clone();
                c.uuid = model::new_uuid();
                c.pack.clear();
                c.name = format!("{} copy", c.name);
                self.set.insert(self.info.cur + 1, c);
                self.info.cur += 1;
            }
            "del" => self.ask_delete = self.set.len() > 1,
            "replay" => self.paper.redraw(),
            "import_kbrush" => files::pick_many(&self.asker.key("brush_kb"), || {
                crate::ui::files::Dialog::new()
                    .set_title("Add brushes")
                    .add_filter("Brush files and packs", crate::formats::brushes::ENDINGS)
            }),
            "export_kbrush" => {
                let bytes = b.to_zip();
                files::save_bytes(
                    move || {
                        crate::ui::files::Dialog::new()
                            .set_title("Save the brush")
                            .add_filter("Kiln brush", &["kbrush"])
                            .set_file_name(format!("{stem}.kbrush"))
                    },
                    bytes,
                );
            }
            s if s.starts_with("preset:") => {
                let mut p = model::preset(&s[7..]);
                p.author = b.author.clone();
                self.set.push(p);
                self.info.cur = self.set.len() - 1;
            }
            _ => {}
        }
    }
}

impl Tab for Brushes {
    fn undo_step(&mut self, redo: bool) -> bool {
        self.keep_step();
        self.undo.step(&mut self.set, redo);
        self.info.cur = self.info.cur.min(self.set.len().saturating_sub(1));
        true
    }
    fn undo_next(&self, redo: bool) -> UndoNext {
        self.undo.next(&self.set, redo, |a, b| step_name(a, b).to_string())
    }
    fn id(&self) -> &'static str {
        "brushes"
    }
    fn test_scenario(&mut self, _cx: &mut TabCtx) {
        self.set = vec![model::preset("Watercolour"), model::preset("Chalk")];
        self.playing = false;
    }
    fn menus(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        if crate::ui::menu::item(ui, "duplicate", "Duplicate brush").clicked() {
            self.todo.push("dup".into());
            ui.close();
        }
        if crate::ui::menu::item_if(ui, self.set.len() > 1, "delete", "Delete brush")
            .on_disabled_hover_text("The last one has to stay")
            .clicked()
        {
            self.todo.push("del".into());
            ui.close();
        }
        ui.separator();
        if crate::ui::menu::item(ui, "plus", "Add brush files…")
            .on_hover_text(".kbrush brushes, and .brush, .brushset, .abr, .kpp and .bundle files from other painting programs")
            .clicked()
        {
            self.todo.push("import_kbrush".into());
            ui.close();
        }
        if crate::ui::menu::item_if(ui, self.set.len() > 1, "save", "Save all to My brushes")
            .on_hover_text("Adds the brushes of this set to My brushes, for Paint. Those already there stay as they are")
            .on_disabled_hover_text("The set has one brush: Save keeps it")
            .clicked()
        {
            self.todo.push("save_all".into());
            ui.close();
        }
    }
    fn bar_end(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        use crate::ui::export_card::{self, ExportCard, Format};
        let Some(brush) = self.set.get_mut(self.info.cur) else { return };
        let pressed = ExportCard::new("brushes", "This brush as a file, for another computer or person").show(ui, |ui, end| {
            export_card::name_row(ui, &mut brush.name, "My brush");
            export_card::formats(ui, &mut (), &[Format::new((), "Kiln brush (.kbrush)", "The brush with its tip, paper and settings")]);
            end.main("Export .kbrush…");
        });
        if pressed {
            self.todo.push("export_kbrush".into());
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut TabCtx) {
        self.delete_question(ui.ctx());
        self.forget_question(ui.ctx());
        if let Some(redo) = crate::ui::keymap::undo_pressed(ui.ctx()) {
            self.undo_step(redo);
        }
        // A brush Paint sent here: selected if the set holds it unchanged, else added beside it, so edits made
        // here are never replaced.
        if let Some(b) = crate::gfx::brush::library::take_for_editor() {
            self.info.cur = match self.set.iter().position(|x| x.same_as(&b)) {
                Some(k) => k,
                None => {
                    self.set.push(b);
                    self.set.len() - 1
                }
            };
        }
        if crate::theme::rename_key(ui.ctx()) {
            docks::bring_settings(ui.ctx());
            crate::theme::focus_field(ui.ctx(), "brushes_name");
        }
        if self.set.is_empty() {
            self.set.push(Brush::default());
        }
        self.info.cur = self.info.cur.min(self.set.len() - 1);
        if let Some(paths) = files::take_many(&self.asker.key("brush_kb")) {
            self.add_files(paths);
        }
        self.take_ready();
        if !self.coming.is_empty() {
            // For the status line to say so once it takes long.
            ui.ctx().request_repaint_after(background::SLOW);
        }

        self.brush_tabs(ui);
        theme::module_bar(
            ui,
            "br_top",
            |ui| {
                crate::ui::colour::button(ui, &mut self.info.main).on_hover_text("Main colour");
                crate::ui::colour::button(ui, &mut self.info.second).on_hover_text("Second colour (sub / background colour)");
                ui.separator();
                ui.label(egui::RichText::new("Try on").color(theme::TEXT_SECONDARY));
                theme::segmented(
                    ui,
                    &mut self.info.bg,
                    &[
                        (0, "Paper", "Light paper"),
                        (DARK_PAPER, "Dark", "Dark background (dark inks shown lighter)"),
                        (2, "Colours", "Colourful background, to see transparency"),
                    ],
                );
            },
            // Laid out from the end.
            |ui| {
                docks::show_menu(ui);
                ui.separator();
                if theme::tool_button(ui, "refresh", false, "Redraw", "", "Draw the strokes again").clicked() {
                    self.todo.push("replay".into());
                }
                if theme::tool_button(
                    ui,
                    if self.playing { "stop" } else { "play" },
                    false,
                    if self.playing { "Show finished strokes" } else { "Draw slowly" },
                    "",
                    "Draw the strokes slowly after every change, or show them finished at once",
                )
                .clicked()
                {
                    self.playing = !self.playing;
                }
            },
        );
        let kept = self.saved().len();
        theme::status_bar(
            ui,
            "brushes",
            |ui| {
                theme::fact(ui, "place", format!("Brush {} of {} in this set", self.info.cur + 1, self.set.len()));
            },
            |ui| {
                // Laid out from the end: first, so it stays put while the other comes and goes.
                theme::fact(ui, "kept", format!("{kept} in My brushes"));
                if self.keeping.is_some() {
                    theme::fact(ui, "busy", "Saving to My brushes…".to_string());
                } else if self.coming.front().is_some_and(|(since, _)| since.elapsed() > background::SLOW) {
                    theme::fact(ui, "busy", "Reading brush files…".to_string());
                }
            },
        );

        self.docks_ui(ui);
        // The paper is the work area, in what the panels leave.
        egui::CentralPanel::default().frame(theme::flush_dock()).show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin::same(theme::size::INSET as i8)).show(ui, |ui| self.paper_ui(ui));
        });
        for t in std::mem::take(&mut self.todo) {
            self.run(&t);
        }
        if self.seen.0 != self.set || self.seen.1 != self.info {
            self.rev += 1;
            self.seen = (self.set.clone(), self.info.clone());
            let list = self.assets();
            crate::project::assets::provide("brushes", list);
        }
        if history::settled(ui.ctx()) {
            self.keep_step();
        }
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let mut v = vec![("set.json".to_string(), serde_json::to_vec(&self.info).unwrap_or_default())];
        for (i, b) in self.set.iter().enumerate() {
            v.push((format!("brush_{i:03}.kbrush"), b.to_zip()));
        }
        for (i, bytes) in self.unread.iter().enumerate() {
            v.push((format!("brush_{:03}.kbrush", self.set.len() + i), bytes.clone()));
        }
        v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        *self = Brushes { rev, ..Brushes::fresh() };
        let mut names: Vec<&String> = e.keys().filter(|k| k.starts_with("brush_") && k.ends_with(".kbrush")).collect();
        names.sort();
        let mut set: Vec<Brush> = vec![];
        for name in names {
            match Brush::from_zip(&e[name]) {
                Some(b) => set.push(b),
                None => self.unread.push(e[name].clone()),
            }
        }
        if !self.unread.is_empty() {
            let after = set.last().map(|b| format!(" (the last one that can is \"{}\")", b.name)).unwrap_or_default();
            crate::project::note_damage(crate::util::text::pl(format!(
                "{} brush(es) of this set cannot be read{after}",
                self.unread.len()
            )));
        }
        if !set.is_empty() {
            self.set = set;
        }
        if let Some(i) = e.get("set.json").and_then(|b| crate::project::parse(b)) {
            self.info = i;
        }
        self.seen = (self.set.clone(), self.info.clone());
        self.undo = Recorder::new(self.set.clone(), STEPS, STEP_BYTES);
    }
    fn reset(&mut self, _cx: &mut TabCtx) -> bool {
        let rev = self.rev + 1;
        *self = Brushes { rev, ..Brushes::fresh() };
        true
    }
    fn revision(&self) -> Option<u64> {
        Some(self.rev)
    }
    fn open_path(&mut self, p: &std::path::Path, _cx: &mut TabCtx) -> bool {
        let ours = crate::util::files::has_ext(p, crate::formats::brushes::ENDINGS);
        if ours {
            self.add_files(vec![p.to_path_buf()]);
        }
        ours
    }
    fn commands(&self) -> Vec<(String, String)> {
        [("Export brush (.kbrush)", "export_kbrush"), ("Save to My brushes", "save_lib"), ("New brush", "new")]
            .iter()
            .map(|(l, i)| (l.to_string(), i.to_string()))
            .collect()
    }
    fn run_command(&mut self, id: &str) {
        self.todo.push(id.to_string());
    }
    fn assets(&self) -> Vec<crate::project::assets::Provided> {
        for b in &self.set {
            crate::project::assets::mark_starter("brushes", &b.name, is_starter(b));
        }
        self.set
            .iter()
            .map(|b| {
                let b = b.clone();
                crate::project::assets::Provided {
                    source: "brushes".into(),
                    kind: crate::project::assets::Kind::Other,
                    name: b.name.clone(),
                    detail: "Kiln brush".into(),
                    files: std::sync::Arc::new(move || vec![(format!("{}.kbrush", b.file_stem()), b.to_zip())]),
                }
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/brushes/tabs/brushes/tests.rs"]
mod tests;
