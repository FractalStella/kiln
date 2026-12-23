pub use crate::gfx::brush::{engine, model, settings, tips};

use crate::gfx::brush::editor::panel;
use crate::gfx::brush::settings::key;
use crate::modules::{Level, Tab, TabCtx, notify};
use crate::theme;
use crate::ui::dialog::{self, Answer};
use crate::ui::files;
use crate::ui::tree_list::Row;
use crate::ui::window::StillPanel as _;
use crate::util::color::luma;
use eframe::egui::{self, Rect, pos2, vec2};
use engine::{Buf, Dab, Look, Pics};
use model::{Brush, PRESETS};
use std::collections::HashMap;

use crate::ui::dock::{self, PanelSpec, PanelTab};

const SET_TAB: &[PanelTab<'static>] = &[PanelTab { glyph: "brush", name: "Brush set", colour: theme::GROUP_2 }];
const PREVIEW_TAB: &[PanelTab<'static>] = &[PanelTab { glyph: "eye", name: "Preview", colour: theme::GROUP_3 }];
const PROPS_TAB: &[PanelTab<'static>] = &[PanelTab { glyph: "brush", name: "Settings", colour: theme::GROUP_4 }];

fn spec(id: &'static str, tabs: &'static [PanelTab<'static>]) -> PanelSpec<'static> {
    PanelSpec { id, tabs, active: 0, menu: false, fold: false, control_rows: 0, footer: false }
}

const CW: usize = 720;
/// The height of the two pictures (the pad and the preview), CW being their width: it follows the room, so a narrow
/// window does not leave half the panel empty. In steps, because each new height draws the strokes again.
const CH_LEAST: usize = 250;
const CH_MOST: usize = 500;
const CH_STEP: f32 = 25.0;
/// What stands around the two pictures, until it has been measured once.
const AROUND_PICTURES_H: f32 = 60.0;
const DRAW_TIME: f32 = 1.6;
/// The drawing pad's Undo stroke and Clear pad buttons, guessed until they have been measured once.
const PAD_TOOLS_GUESS_W: f32 = 240.0;

/// The settings panel's margins.
const PANEL_CHROME: f32 = 2.0 * theme::size::INSET;
/// The narrowest settings panel where every row still shows whole.
const PROPS_MIN_W: f32 = panel::LEAST_W + PANEL_CHROME;
/// Opens wider than the narrowest (owner, 2026-12-22: a wide settings panel), so the bars keep some travel.
const PROPS_W: f32 = 440.0;
const PROPS_MAX_W: f32 = 640.0;

/// The brush editor in this module: every setting, and nothing of its own beside them.
struct EditorHost;
impl panel::Host for EditorHost {
    fn owner(&self) -> &'static str {
        "brushes"
    }
}

struct Preview {
    plan: [Vec<Dab>; 2],
    bufs: [Buf; 2],
    done: [usize; 2],
    t: f32,
    tex: Option<egui::TextureHandle>,
    dirty: bool,
}
impl Preview {
    fn new() -> Preview {
        Preview {
            plan: [vec![], vec![]],
            bufs: [Buf::new(CW, CH_LEAST), Buf::new(CW, CH_LEAST)],
            done: [0, 0],
            t: 0.0,
            tex: None,
            dirty: true,
        }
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

#[derive(Default)]
struct Pad {
    strokes: Vec<Vec<engine::Pt>>,
    texture: Option<egui::TextureHandle>,
    stamp: Option<(Brush, Look, usize, usize)>,
    pen: Option<f32>,
    /// Width of Undo stroke and Clear last frame: they wrap together, which their greyed-out groups cannot do alone.
    tools_w: f32,
}
pub struct Brushes {
    set: Vec<Brush>,
    info: SetInfo,
    seen: (Vec<Brush>, SetInfo),
    rev: u64,
    prev: Preview,
    prev_key: Option<(Brush, Look, usize)>,
    /// The height of the pad's and the preview's picture, and of all that stands around the two (`picture_h`).
    pic_h: usize,
    around_h: f32,
    editor: panel::State,
    playing: bool,
    saved: Option<Vec<(std::path::PathBuf, Brush)>>,
    saved_rev: u64,
    todo: Vec<String>,
    /// The brush in hand, while Kiln asks about deleting it.
    ask_delete: bool,
    pics: Option<Pics>,
    pad: Pad,
    shelf: Option<crate::gfx::brush::library::Shelf>,
}
pub fn new() -> Box<dyn Tab> {
    Box::new(Brushes::fresh())
}

impl Brushes {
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
            set: vec![model::preset("Inking pen")],
            info: SetInfo::default(),
            seen: (vec![], SetInfo::default()),
            rev: 0,
            prev: Preview::new(),
            prev_key: None,
            pic_h: CH_LEAST,
            around_h: AROUND_PICTURES_H,
            editor: panel::State::default(),
            playing: true,
            saved: None,
            saved_rev: 0,
            todo: vec![],
            ask_delete: false,
            pics: None,
            pad: Pad::default(),
            shelf: None,
        }
    }
    fn draw_pad(&mut self, ui: &mut egui::Ui, b: &Brush, scale: f32) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Try it yourself")
                    .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold()))
                    .color(theme::TEXT),
            );
            let any = !self.pad.strokes.is_empty();
            // Until the buttons have been measured once, guess their width: drawn past the edge on the first frame, they
            // widened the scroll area for good.
            let tools_w = if self.pad.tools_w > 0.0 { self.pad.tools_w } else { PAD_TOOLS_GUESS_W };
            if ui.available_size_before_wrap().x < tools_w {
                ui.end_row();
            }
            let undo = theme::enabled_group(ui, any, "Draw on the pad first", |ui| theme::btn(ui, "Undo stroke"));
            let clear = theme::enabled_group(ui, any, "Draw on the pad first", |ui| theme::btn(ui, "Clear pad"));
            self.pad.tools_w = clear.response.rect.max.x - undo.response.rect.min.x;
            if undo.inner.clicked() {
                self.pad.strokes.pop();
                self.pad.stamp = None;
            }
            if clear.inner.clicked() {
                self.pad.strokes.clear();
                self.pad.stamp = None;
            }
        });
        let ch = self.pic_h;
        let wide = ui.available_width().min(CW as f32 * 1.5);
        let size = vec2(wide, wide * ch as f32 / CW as f32);
        let (r, resp) = ui.allocate_exact_size(size, egui::Sense::drag());
        let held: Option<f32> = self.pad.pen;
        let vp = ui.ctx().viewport_id();
        let (force, down) = ui.input(|i| {
            (
                crate::platform::tablet::merged(vp, &i.events).iter().fold(held, |held, e| {
                    if let egui::Event::Touch { phase, force, .. } = e { crate::modules::pen_force(held, *phase, *force) } else { held }
                }),
                i.pointer.any_down(),
            )
        });
        self.pad.pen = if down { force } else { None };
        if (resp.drag_started() || resp.dragged())
            && let Some(at) = resp.interact_pointer_pos()
        {
            let point = pos2((at.x - r.left()) / r.width() * CW as f32, (at.y - r.top()) / r.height() * ch as f32);
            if resp.drag_started() {
                self.pad.strokes.push(vec![]);
            }
            if let Some(stroke) = self.pad.strokes.last_mut()
                && stroke.last().is_none_or(|q| pos2(q.x, q.y).distance(point) > 1.0)
            {
                let far = stroke.last().map_or(0.0, |q| pos2(q.x, q.y).distance(point));
                stroke.push(engine::Pt {
                    x: point.x,
                    y: point.y,
                    p: force.unwrap_or(0.75),
                    tilt: 0.0,
                    az: 0.0,
                    speed: (far / 24.0).clamp(0.05, 1.0),
                    ..Default::default()
                });
                self.pad.stamp = None;
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        let key = (b.clone(), self.look(), self.pad.strokes.len(), ch);
        if self.pad.stamp.as_ref() != Some(&key) {
            let look = self.look();
            let pics = Pics::of(b);
            let mut buf = Buf::new(CW, ch);
            for dabs in engine::plan_strokes(b, CW as f32, ch as f32, scale, &look, &self.pad.strokes) {
                engine::paint(b, &pics, &mut buf, &dabs);
            }
            let px = engine::compose(b, std::slice::from_ref(&buf), &look, &[resp.dragged() == false], scale);
            let img = egui::ColorImage::from_rgba_unmultiplied([CW, ch], &px);
            match &mut self.pad.texture {
                Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                None => self.pad.texture = Some(ui.ctx().load_texture("brush_pad", img, egui::TextureOptions::LINEAR)),
            }
            self.pad.stamp = Some(key);
        }
        crate::wallpaper::exclude(r);
        if let Some(t) = &self.pad.texture {
            ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
        }
        if self.pad.strokes.is_empty() {
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                "Draw here with the mouse or a pen",
                egui::FontId::proportional(crate::theme::text::BODY),
                self.ink_on_paper(),
            );
        }
        ui.painter().rect_stroke(r, 4.0, egui::Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Outside);
        ui.add_space(10.0);
    }
    /// The colour of words on the strokes' background.
    fn ink_on_paper(&self) -> egui::Color32 {
        if self.info.bg == DARK_PAPER { theme::TEXT_MUTED } else { theme::PAPER_TEXT }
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
            "replay" => {
                self.prev.dirty = true;
                self.prev_key = None;
            }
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

    fn step_previews(&mut self, ctx: &egui::Context) {
        let b = self.set[self.info.cur.min(self.set.len() - 1)].clone();
        let look = self.look();
        let ch = self.pic_h;
        let key = Some((b.clone(), look, ch));
        let restart = self.prev_key != key;
        let scale = preview_scale(&b, ch);
        if restart {
            self.prev_key = key;
            self.prev.dirty = true;
        }
        let pv = &mut self.prev;
        if !pv.dirty && pv.tex.is_some() && pv.done[0] >= pv.plan[0].len() && pv.done[1] >= pv.plan[1].len() {
            return;
        }
        if restart || self.pics.is_none() {
            self.pics = Some(Pics::of(&b));
        }
        let Some(pics) = &self.pics else { return };
        if pv.dirty {
            pv.plan = engine::plan(&b, CW as f32, ch as f32, scale, &look);
            pv.bufs = [Buf::new(CW, ch), Buf::new(CW, ch)];
            pv.done = [0, 0];
            pv.t = 0.0;
            pv.dirty = false;
        }
        pv.t = if self.playing { pv.t + ctx.input(|i| i.stable_dt).min(0.05) / DRAW_TIME } else { 1.0 };
        let mut changed = false;
        for s in 0..2 {
            let n = pv.plan[s].len();
            let to = ((pv.t.min(1.0) * n as f32).ceil() as usize).min(n);
            if to > pv.done[s] {
                engine::paint(&b, pics, &mut pv.bufs[s], &pv.plan[s][pv.done[s]..to]);
                pv.done[s] = to;
                changed = true;
            }
        }
        if !changed && pv.tex.is_some() {
            return;
        }
        let done = [pv.done[0] >= pv.plan[0].len(), pv.done[1] >= pv.plan[1].len()];
        let px = engine::compose(&b, &pv.bufs, &look, &done, scale);
        let img = egui::ColorImage::from_rgba_unmultiplied([CW, ch], &px);
        match &mut pv.tex {
            Some(t) => t.set(img, egui::TextureOptions::LINEAR),
            None => pv.tex = Some(ctx.load_texture("brush_preview", img, egui::TextureOptions::LINEAR)),
        }
        ctx.request_repaint();
    }
}

/// The height of each picture, drawn CW wide, so that two of them shown `width` wide fill `room`. Pure.
fn picture_h(width: f32, room: f32) -> usize {
    let whole = room / 2.0 * CW as f32 / width.max(1.0);
    ((whole / CH_STEP).floor() * CH_STEP).clamp(CH_LEAST as f32, CH_MOST as f32) as usize
}

/// How much a big brush is shrunk so its stroke fits a preview `ch` high.
fn preview_scale(b: &Brush, ch: usize) -> f32 {
    (ch as f32 * 0.16 / b.num(key::SIZE).max(1.0)).min(1.0)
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
            crate::theme::focus_field(ui.ctx(), "brushes_name");
        }
        let ctx = ui.ctx().clone();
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

        let cur = self.set.get(self.info.cur).cloned();
        let unsaved = cur.is_some_and(|c| self.saved().iter().find(|(_, x)| x.uuid == c.uuid).is_some_and(|(_, x)| *x != c));
        let mut want: Option<&str> = None;
        let b = &mut self.set[self.info.cur];
        theme::module_bar(
            ui,
            "br_top",
            |ui| {
                ui.add(
                    crate::theme::kit::TextEdit::singleline(&mut b.name)
                        .id(egui::Id::unique("brushes_name"))
                        .desired_width(170.0)
                        .hint_text("Brush name")
                        .font(egui::FontId::new(crate::theme::text::BODY, theme::semibold())),
                )
                .on_hover_text("The brush's name (F2)");
                ui.add(crate::theme::kit::TextEdit::singleline(&mut b.author).desired_width(110.0).hint_text("Author"))
                    .on_hover_text("Who made this brush: written into the saved brush file");
            },
            |ui| {
                let (label, tip) = if unsaved {
                    (
                        "Save to My brushes •",
                        "Unsaved changes: save them to the library, where Paint picks them up (stored in Kiln, listed on the left)",
                    )
                } else {
                    ("Save to My brushes", "Keep this brush for every set (stored in Kiln, listed on the left)")
                };
                if theme::quiet_button(ui, label, tip).clicked() {
                    want = Some("save_lib");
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
        self.todo.extend(want.map(str::to_string));

        crate::ui::dock::movable::movable(
            ui,
            "br_set",
            crate::ui::dock::Edge::Left,
            crate::theme::size::DOCK_NARROW,
            &spec("br_set", SET_TAB),
            Default::default(),
            |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    theme::section(ui, "This set");
                    for i in 0..self.set.len() {
                        // The set may hold a brush twice, so a row goes by its place.
                        let row = Row::new(egui::Id::unique(("brushes_set_row", i)), &self.set[i].name).selected(i == self.info.cur);
                        if row.show(ui, |_, _| {}).row.clicked() {
                            self.info.cur = i;
                        }
                    }
                    if self.set.len() > 1 {
                        if theme::delete_here(ui) {
                            self.todo.push("del".into());
                        }
                    }
                    ui.add_space(crate::theme::size::GAP_S);
                    crate::ui::menu::named(ui, "plus", "New brush", |ui| {
                        if crate::ui::menu::item(ui, "brush", "Empty brush").clicked() {
                            self.todo.push("new".into());
                            ui.close();
                        }
                        ui.separator();
                        ui.label(egui::RichText::new("Start from").small().color(theme::TEXT_MUTED));
                        for p in PRESETS {
                            if crate::ui::menu::item(ui, "", &p).clicked() {
                                self.todo.push(format!("preset:{p}"));
                                ui.close();
                            }
                        }
                    });
                    theme::section(ui, "My brushes");
                    let mut add = None;
                    let mut del = None;
                    let shelf = self.shelf.get_or_insert_with(crate::gfx::brush::library::Shelf::load).clone();
                    let mut star = None;
                    let list: Vec<(std::path::PathBuf, String, String)> = {
                        let saved = self.saved();
                        shelf
                            .arrange(saved.iter().map(|(_, b)| b).collect())
                            .iter()
                            .filter_map(|b| {
                                saved.iter().find(|(_, x)| x.uuid == b.uuid).map(|(p, x)| (p.clone(), x.name.clone(), x.uuid.clone()))
                            })
                            .collect()
                    };
                    if list.is_empty() {
                        ui.label(egui::RichText::new("None yet").small().color(theme::TEXT_MUTED));
                    }
                    for (p, n, u) in list.iter() {
                        ui.horizontal(|ui| {
                            if crate::theme::icon_btn(ui, "plus", "").on_hover_text("Add to this set").clicked() {
                                add = Some(u.clone());
                            }
                            ui.label(n);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if crate::theme::icon_btn(ui, "close", "").on_hover_text("Remove from My brushes").clicked() {
                                    del = Some(p.clone());
                                }
                                let mut fav = shelf.is_favourite(u);
                                let tip = if fav {
                                    "Favourite in Paint's brush library: click to unstar"
                                } else {
                                    "Star it in Paint's brush library"
                                };
                                if crate::theme::icon_toggle(ui, &mut fav, "star", tip).clicked() {
                                    star = Some(u.clone());
                                }
                            });
                        });
                    }
                    if let Some(u) = star {
                        let sh = self.shelf.get_or_insert_with(crate::gfx::brush::library::Shelf::load);
                        sh.toggle_favourite(&u);
                        if let Err(e) = sh.save() {
                            notify(Level::Error, format!("{e:#}"));
                        }
                    }
                    if let Some(u) = add {
                        let found = self.saved().iter().find(|(_, b)| b.uuid == u).map(|(_, b)| b.clone());
                        let Some(b) = found else { return };
                        // The working copy keeps the brush's id: saving writes the same library file, which Paint follows live (QA-0241).
                        if let Some(i) = self.set.iter().position(|x| x.uuid == b.uuid) {
                            self.info.cur = i;
                        } else {
                            self.set.push(b);
                            self.info.cur = self.set.len() - 1;
                        }
                    }
                    if let Some(p) = del {
                        if let Err(e) = crate::gfx::brush::library::remove(&p) {
                            notify(Level::Error, format!("{e:#}"));
                        }
                        self.saved = None;
                    }
                });
            },
        );

        egui::Panel::right("br_props").default_size(PROPS_W).size_range(PROPS_MIN_W..=PROPS_MAX_W).frame(theme::flush_dock()).show_still(
            ui,
            |ui| {
                dock::show(ui, &spec("br_props", PROPS_TAB), Default::default(), |ui| {
                    panel::panel(ui, &mut self.set[self.info.cur], &mut self.editor, &mut EditorHost);
                })
            },
        );

        egui::CentralPanel::default().frame(theme::flush_dock()).show(ui, |ui| {
            dock::show(ui, &spec("br_previews", PREVIEW_TAB), Default::default(), |ui| {
                self.step_previews(&ctx);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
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
                    if theme::tool_button(ui, "refresh", false, "Redraw", "", "Draw the strokes again").clicked() {
                        self.todo.push("replay".into());
                    }
                    ui.separator();
                    crate::ui::colour::button(ui, &mut self.info.main).on_hover_text("Main colour");
                    crate::ui::colour::button(ui, &mut self.info.second).on_hover_text("Second colour (sub / background colour)");
                    theme::segmented(
                        ui,
                        &mut self.info.bg,
                        &[
                            (0, "Paper", "Light paper"),
                            (DARK_PAPER, "Dark", "Dark background (dark inks shown lighter)"),
                            (2, "Colours", "Colourful background, to see transparency"),
                        ],
                    );
                });
                ui.add_space(6.0);
                let b = self.set[self.info.cur].clone();
                let pic_h = picture_h(ui.available_width(), ui.available_height() - self.around_h);
                if self.pic_h != pic_h {
                    self.pic_h = pic_h;
                    // The strokes are planned above, before the room is known.
                    ui.ctx().request_repaint();
                }
                let scale = preview_scale(&b, pic_h);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    self.draw_pad(ui, &b, scale);
                    if scale < 0.999 {
                        ui.label(egui::RichText::new(format!("Shown at {:.0}%", scale * 100.0)).small().color(theme::TEXT_MUTED));
                    }
                    let w = ui.available_width();
                    let (r, _) = ui.allocate_exact_size(vec2(w, w * pic_h as f32 / CW as f32), egui::Sense::hover());
                    crate::wallpaper::exclude(r);
                    if let Some(t) = &self.prev.tex {
                        ui.painter().image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), theme::NO_TINT);
                    }
                    let ink = self.ink_on_paper();
                    let lab = |y: f32, t: &str| {
                        ui.painter().text(
                            pos2(r.left() + 6.0, r.top() + r.height() * y),
                            egui::Align2::LEFT_TOP,
                            t,
                            egui::FontId::new(crate::theme::text::SMALL, theme::medium()),
                            ink,
                        );
                    };
                    lab(0.02, "Pressure");
                    lab(0.52, "Tilt");
                    let pad_h = w.min(CW as f32 * 1.5) * pic_h as f32 / CW as f32;
                    self.around_h = ui.min_rect().height() - r.height() - pad_h;
                });
            });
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
    fn help(&self) -> &'static str {
        "Change the brush in the settings on the right: the everyday ones are open, an icon at their left unfolds the rest\nThe preview in the middle shows a pressure stroke and a tilt stroke, redrawn after every change, and a pad to try the brush yourself\nExport (top right) saves a Kiln brush file (.kbrush)\nSave to My brushes keeps a brush for every set; brushes also appear in Assets"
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
        *self = Brushes { rev, ..Brushes::fresh() };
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
