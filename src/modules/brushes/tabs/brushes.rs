pub use crate::gfx::brush::{engine, model, settings, tips};

use crate::gfx::brush::editor::panel;
use crate::gfx::brush::samples::Previews;
use crate::modules::{Level, Tab, TabCtx, notify};
use crate::theme;
use crate::ui::dialog::{self, Answer};
use crate::ui::files;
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
    shelf: Option<crate::gfx::brush::library::Shelf>,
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

    fn fresh() -> Brushes {
        Brushes {
            open: vec![],
            set: vec![model::preset("Inking pen")],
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
            shelf: None,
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
            "new" => {
                self.set.push(Brush::default());
                self.info.cur = self.set.len() - 1;
            }
            "dup" => {
                let mut c = b.clone();
                c.uuid = model::new_uuid();
                c.name = format!("{} copy", c.name);
                self.set.insert(self.info.cur + 1, c);
                self.info.cur += 1;
            }
            "del" => self.ask_delete = self.set.len() > 1,
            "replay" => self.paper.redraw(),
            "import_kbrush" => files::pick_many("brush_kb", || {
                crate::ui::files::Dialog::new()
                    .set_title("Add brushes")
                    .add_filter("Brush files and preset packs", &["kbrush", "kpp", "bundle"])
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
    fn undo_restore(&mut self, e: &HashMap<String, Vec<u8>>, cx: &mut TabCtx) {
        let editor = std::mem::take(&mut self.editor);
        self.load_entries(e, cx);
        self.editor = editor;
    }
    fn shell_undo(&self) -> bool {
        true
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
            .on_hover_text(".kbrush brushes, and .kpp presets and .bundle packs from other painting programs")
            .clicked()
        {
            self.todo.push("import_kbrush".into());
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
        if let Some(ps) = files::take_many("brush_kb") {
            for p in ps {
                let bytes = std::fs::read(&p).unwrap_or_default();
                // A .kbrush is a zip with brush.json; a Krita preset (.kpp) is a PNG and a bundle a zip of presets.
                let found = match Brush::from_zip(&bytes) {
                    Some(b) => vec![b],
                    None => crate::gfx::brush::kpp::import(&bytes),
                };
                if found.is_empty() {
                    notify(Level::Warn, format!("{} is not a brush file", p.display()));
                }
                self.set.extend(found);
            }
            self.info.cur = self.set.len() - 1;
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
                theme::fact(ui, "kept", format!("{kept} in My brushes"));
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
    }
    fn save_entries(&self, _cx: &mut TabCtx) -> Vec<(String, Vec<u8>)> {
        let mut v = vec![("set.json".to_string(), serde_json::to_vec(&self.info).unwrap_or_default())];
        for (i, b) in self.set.iter().enumerate() {
            v.push((format!("brush_{i:03}.kbrush"), b.to_zip()));
        }
        v
    }
    fn load_entries(&mut self, e: &HashMap<String, Vec<u8>>, _cx: &mut TabCtx) {
        let rev = self.rev + 1;
        // An undo loads as well: the tabs stay.
        let open = std::mem::take(&mut self.open);
        *self = Brushes { rev, open, ..Brushes::fresh() };
        let mut names: Vec<&String> = e.keys().filter(|k| k.starts_with("brush_") && k.ends_with(".kbrush")).collect();
        names.sort();
        let set: Vec<Brush> = names.iter().filter_map(|k| Brush::from_zip(&e[*k])).collect();
        if !set.is_empty() {
            self.set = set;
        }
        if let Some(i) = e.get("set.json").and_then(|b| crate::project::parse(b)) {
            self.info = i;
        }
        self.seen = (self.set.clone(), self.info.clone());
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
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("kbrush")) {
            if let Some(b) = std::fs::read(p).ok().and_then(|b| Brush::from_zip(&b)) {
                self.set.push(b);
                self.info.cur = self.set.len() - 1;
                return true;
            }
        }
        false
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
            let fresh = model::preset("Inking pen");
            crate::project::assets::mark_starter(
                "brushes",
                &b.name,
                b.name == fresh.name && b.author == fresh.author && b.vals == fresh.vals && b.pics == fresh.pics,
            );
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
