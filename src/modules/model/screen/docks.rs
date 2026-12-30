//! The panels beside the view: the scene as a tree, and the properties of what is selected.
use super::Modelling;
use crate::{
    modules::model::{
        act::Setting,
        doc::{
            Doc, Id, Kind, Object, Place,
            work::{Mode, State},
        },
    },
    theme::{
        self, DropEdge,
        kit::{self, PropRow, VecRow},
        size,
    },
    ui::{
        dock::{
            PanelTab,
            host::{Content, Host},
            tree::{Drop, Node, Side, Tree},
        },
        menu,
        tree_list::{Part, Row},
    },
    util::text::pl,
};
use eframe::egui;
use glam::Vec3;
use std::collections::{BTreeSet, HashSet};

const SCENE: &str = "scene";
const PROPERTIES: &str = "properties";
const PANELS: [(&str, PanelTab<'static>); 2] = [
    (SCENE, PanelTab { glyph: "layers", name: "Scene", colour: theme::GROUP_2 }),
    (PROPERTIES, PanelTab { glyph: "sliders", name: "Properties", colour: theme::GROUP_4 }),
];
const HOST: Host<'static> =
    Host { module: super::keys::TAB, panels: &PANELS, column: size::DOCK_NARROW, row: size::DOCK_BOTTOM, fixed: 0.0 };
const RENAME: &str = "modelling_rename";
/// What one point of a drag on a number is worth: metres and sizes, degrees, percent.
const FINE_DRAG: f64 = 0.01;
const TURN_DRAG: f64 = 0.5;
const PERCENT_DRAG: f64 = 1.0;

fn default_tree() -> Tree {
    let mut t = Tree::default();
    t.set_edge(Side::Left, Node::tabs(&[SCENE]), size::DOCK_NARROW.default);
    t.set_edge(Side::Right, Node::tabs(&[PROPERTIES]), size::DOCK_SIDE.default);
    t
}
/// Where a hidden panel comes back when the place it had is gone.
fn home(_: &Tree, panel: &str) -> Drop {
    Drop::Edge(if panel == SCENE { Side::Left } else { Side::Right })
}
/// The rows of a menu that shows and hides the panels.
pub(super) fn show_rows(ui: &mut egui::Ui) {
    HOST.show_rows(ui, default_tree, home, |_| "");
    ui.separator();
    HOST.reset_row(ui, default_tree);
}

/// How the scene list is looked at.
#[derive(Default)]
pub(super) struct List {
    search: String,
    folded: BTreeSet<Id>,
    /// The name being typed, and whether its field has had the keyboard yet.
    renaming: Option<(Id, String, bool)>,
    /// The name of the step that a number or a name in a panel is changing now.
    field: Option<&'static str>,
    /// The modifier that was just added: its object and its place in the list.
    pub(super) opened: Option<(Id, usize)>,
}
impl List {
    pub(super) fn rename(&mut self, doc: &Doc, id: Id) {
        self.renaming = doc.object(id).map(|o| (id, o.name.clone(), false));
        // It has to be seen to be renamed.
        self.search.clear();
        for above in doc.above(id) {
            self.folded.remove(&above.id);
        }
    }
}

/// A line of the scene list.
struct Line {
    id: Id,
    depth: usize,
    /// Whether it is open, for one with things under it.
    open: Option<bool>,
}
/// What is dragged with a row: all that is selected when the row is part of that, else the row alone.
fn dragged_with(row: Id, chosen: &BTreeSet<Id>) -> Vec<Id> {
    if chosen.contains(&row) { chosen.iter().copied().collect() } else { vec![row] }
}
/// The meshes that more than one object has.
fn shared(doc: &Doc) -> HashSet<Id> {
    let mut seen = HashSet::new();
    doc.objects().iter().filter_map(|o| doc.mesh_of(o.id)).filter(|mesh| !seen.insert(*mesh)).collect()
}
/// The scene as it is listed: everything under what is not folded, or all that a search finds.
fn listed(doc: &Doc, list: &List) -> Vec<Line> {
    let wanted = list.search.trim().to_lowercase();
    if !wanted.is_empty() {
        let found = doc.objects().iter().filter(|o| o.name.to_lowercase().contains(&wanted));
        return found.map(|o| Line { id: o.id, depth: 0, open: None }).collect();
    }
    let mut lines = vec![];
    let mut next: Vec<(Id, usize)> = doc.children(None).map(|o| (o.id, 0)).collect();
    next.reverse();
    while let Some((id, depth)) = next.pop() {
        let mut under: Vec<(Id, usize)> = doc.children(Some(id)).map(|o| (o.id, depth + 1)).collect();
        let open = !list.folded.contains(&id);
        lines.push(Line { id, depth, open: (!under.is_empty()).then_some(open) });
        if open {
            under.reverse();
            next.extend(under);
        }
    }
    lines
}

/// What a click in the scene list asks for.
enum Ask {
    Select(Id, bool),
    Fold(Id),
    Hide(Id),
    Lock(Id),
    Rename(Id),
    /// The dragged row, and with it all that is selected when it is part of that.
    Move {
        dragged: Id,
        under: Option<Id>,
        before: Option<Id>,
    },
    Menu(&'static str),
}

impl Content for Modelling {
    fn body(&mut self, ui: &mut egui::Ui, panel: &str) {
        if panel == SCENE { self.scene_panel(ui) } else { self.properties(ui) }
    }
    fn least_body(&self, _panel: &str) -> f32 {
        size::ROW * 6.0
    }
}

impl Modelling {
    pub(super) fn docks(&mut self, ui: &mut egui::Ui) {
        let hidden = self.no_panels;
        HOST.show(ui, default_tree, hidden, self);
        // A step ends with the drag or the typing that made it.
        if !ui.input(|i| i.pointer.any_down()) && !ui.ctx().text_edit_focused() {
            self.finish_field();
        }
    }
    /// Ends the step of a number that a panel is changing.
    pub(super) fn finish_field(&mut self) {
        if let Some(name) = self.list.field.take() {
            self.work.finish(name);
        }
    }
    /// Changes the scene as part of one step, that lasts as long as the drag or the typing.
    pub(super) fn change_field(&mut self, name: &'static str, change: impl FnOnce(&mut State)) {
        if self.list.field != Some(name) {
            self.give_up();
        }
        change(self.work.begin());
        self.list.field = Some(name);
    }

    fn scene_panel(&mut self, ui: &mut egui::Ui) {
        egui::Frame::NONE.inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| {
            let mut ask = None;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                if theme::icon_btn(ui, "folder", "New folder").clicked() {
                    ask = Some(Ask::Menu("folder"));
                }
                let width = ui.available_width();
                ui.add(kit::TextEdit::search(&mut self.list.search, "Search").desired_width(width));
            });
            ui.add_space(size::GAP_S);
            let (lines, shared) = (listed(self.work.doc(), &self.list), shared(self.work.doc()));
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for line in &lines {
                    ask = self.scene_row(ui, line, &shared).or(ask.take());
                }
                if lines.is_empty() {
                    if self.list.search.trim().is_empty() {
                        theme::empty_note(ui, "cube", "Nothing here yet", "");
                    } else {
                        theme::empty_note(ui, "search", "Nothing found", "Try another word");
                    }
                }
                // Below the last row: out of every folder.
                let rest = ui.available_size().max(egui::vec2(0.0, size::ROW));
                let (rect, resp) = ui.allocate_exact_size(rest, egui::Sense::click());
                let resp = kit::name(ui, resp, "Below the last object");
                if resp.dnd_hover_payload::<Id>().is_some() {
                    theme::drop_line(ui.painter(), rect, DropEdge::Above);
                }
                if let Some(dragged) = resp.dnd_release_payload::<Id>() {
                    ask = Some(Ask::Move { dragged: *dragged, under: None, before: None });
                }
            });
            if let Some(ask) = ask {
                self.answer(ask);
            }
        });
    }
    fn scene_row(&mut self, ui: &mut egui::Ui, line: &Line, shared: &HashSet<Id>) -> Option<Ask> {
        let doc = self.work.doc();
        let o = doc.object(line.id)?;
        let selection = self.work.selection();
        let (chosen, active) = (selection.objects().contains(&o.id), selection.active() == Some(o.id));
        let shown = doc.is_shown(o.id);
        let glyph = match o.kind {
            Kind::Folder => "folder",
            Kind::Mesh(_) => "mesh",
            Kind::Empty => "axes",
        };
        let mut ask = None;
        let mut renaming = self.list.renaming.take();
        let is_renamed = renaming.as_ref().is_some_and(|(id, ..)| *id == o.id);
        let (mut done, mut kept) = (false, false);
        let row = Row::new(egui::Id::unique(("modelling_object", o.id)), &o.name)
            .depth(line.depth)
            .selected(active)
            .marked(chosen)
            .ink(if shown { theme::TEXT } else { theme::TEXT_MUTED })
            .eye_right()
            .fold(line.open, "Show or hide what is under it")
            .lock(o.locked)
            .renaming(is_renamed)
            .show(ui, |ui, part| match part {
                Part::Eye => {
                    if theme::eye_toggle(ui, !o.hidden, "Show or hide it").clicked() {
                        ask = Some(Ask::Hide(o.id));
                    }
                }
                Part::Picture => {
                    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
                    let ink = if matches!(o.kind, Kind::Mesh(_)) { theme::Thing::Model.colour() } else { theme::TEXT_SECONDARY };
                    theme::glyph(ui.painter(), glyph, rect.center(), if shown { ink } else { theme::TEXT_MUTED });
                }
                Part::Name => {
                    if let Some((_, name, had)) = &mut renaming {
                        let field = ui.add(kit::TextEdit::singleline(name).id(egui::Id::unique(RENAME)));
                        if !*had {
                            field.request_focus();
                            *had = true;
                        } else {
                            done = field.lost_focus();
                            let is_esc = |e: &egui::Event| matches!(e, egui::Event::Key { key: egui::Key::Escape, pressed: true, .. });
                            kept = done && !ui.input(|i| i.events.iter().any(is_esc));
                        }
                    }
                }
                Part::Marks => {
                    if !o.steps.is_empty() {
                        mark(ui, "wrench", "It has modifiers");
                    }
                    if matches!(o.kind, Kind::Mesh(mesh) if shared.contains(&mesh)) {
                        mark(ui, "link", "It shares its mesh with others");
                    }
                }
            });
        let (id, folder) = (o.id, o.kind == Kind::Folder);
        let up = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        if row.fold_clicked {
            ask = Some(Ask::Fold(id));
        } else if row.lock_clicked {
            ask = Some(Ask::Lock(id));
        } else if row.row.double_clicked() {
            ask = Some(Ask::Rename(id));
        } else if row.row.clicked() || (row.row.secondary_clicked() && !chosen) {
            ask = Some(Ask::Select(id, up));
        }
        if row.row.drag_started() {
            row.row.dnd_set_drag_payload(id);
        }
        if row.row.dnd_hover_payload::<Id>().is_some_and(|d| *d != id) {
            let rect = row.row.rect;
            // On the upper part of a row a thing goes before it, on the rest under it.
            let at = ui.input(|i| i.pointer.hover_pos()).map_or(1.0, |p| (p.y - rect.top()) / rect.height());
            let before = at < if folder { 0.3 } else { 0.5 };
            if before {
                theme::drop_line(ui.painter(), rect, DropEdge::Above);
            } else {
                ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
            }
            if let Some(dragged) = row.row.dnd_release_payload::<Id>() {
                let parent = self.work.doc().object(id).and_then(|o| o.parent);
                let (under, before) = if before { (parent, Some(id)) } else { (Some(id), None) };
                ask = Some(Ask::Move { dragged: *dragged, under, before });
            }
        }
        let list = super::keys::menus(Mode::Object).iter().find(|(name, _)| *name == "Object").map_or(&[][..], |(_, lines)| lines);
        if self.mode() == Mode::Object {
            menu::right_click(&row.row, |ui| self.lines(ui, list));
        }
        match renaming {
            // Esc gives the old name back.
            Some((id, name, _)) if kept && !name.trim().is_empty() => self.work.change("Rename", |state| {
                if let Some(o) = state.doc.object_mut(id) {
                    o.name = name.trim().to_owned();
                }
            }),
            Some(_) if done => {}
            other if self.list.renaming.is_none() => self.list.renaming = other,
            _ => {}
        }
        ask
    }
    fn answer(&mut self, ask: Ask) {
        self.give_up();
        match ask {
            Ask::Select(id, add) => {
                if self.mode() == Mode::Edit && !add {
                    // Another mesh is edited then; what is no mesh ends Edit mode.
                    self.work.change("Select", |state| {
                        state.set_mode(Mode::Object);
                        state.selection.click(id, false);
                        state.set_mode(Mode::Edit);
                    });
                } else {
                    self.work.change("Select", |state| state.selection.click(id, add));
                }
            }
            Ask::Fold(id) => {
                if !self.list.folded.remove(&id) {
                    self.list.folded.insert(id);
                }
            }
            Ask::Hide(id) => self.turn_object("Show or hide", id, |o| o.hidden ^= true),
            Ask::Lock(id) => self.turn_object("Lock or unlock", id, |o| o.locked ^= true),
            Ask::Rename(id) => self.list.rename(self.work.doc(), id),
            Ask::Menu(id) => self.run_named(id),
            Ask::Move { dragged, under, before } => {
                let moved = dragged_with(dragged, self.work.selection().objects());
                let done = self.work.change("Move in the list", |state| state.doc.put_under(&moved, under, before));
                if !done {
                    self.refused = Some("A thing cannot go under itself");
                }
            }
        }
    }
    fn turn_object(&mut self, name: &str, id: Id, change: impl FnOnce(&mut Object)) {
        self.work.change(name, |state| state.doc.object_mut(id).map(change));
    }

    fn properties(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut last = self.adjustable().cloned();
            let title = last.as_ref().map_or("Last action".to_owned(), |a| format!("Last action: {}", a.label()));
            kit::Fold::new(title).id_salt("modelling_last").default_open(true).show(ui, |ui| {
                let Some(action) = &mut last else {
                    note(ui, "The settings of what you do last show here");
                    return;
                };
                let was = action.clone();
                let mut settings = action.settings();
                if settings.is_empty() {
                    note(ui, "It has no settings");
                }
                settings.iter_mut().for_each(|s| setting(ui, s));
                drop(settings);
                if *action != was {
                    self.adjust(action.clone());
                }
            });
            let Some(o) = self.work.selection().active().and_then(|id| self.work.doc().object(id)).cloned() else {
                kit::Fold::new("Object").default_open(true).show(ui, |ui| note(ui, "Nothing is selected"));
                return;
            };
            kit::Fold::new("Object").default_open(true).show(ui, |ui| {
                let mut name = o.name.clone();
                kit::prop_row(ui, "Name", "As the scene list and an export call it", |ui| {
                    if ui.add(kit::TextEdit::singleline(&mut name)).changed() && !name.trim().is_empty() {
                        self.change_field("Rename", |state| {
                            if let Some(o) = state.doc.object_mut(o.id) {
                                o.name.clone_from(&name);
                            }
                        });
                    }
                });
                if let Kind::Mesh(mesh) = o.kind {
                    let users = self.work.doc().users(mesh).count();
                    if users > 1 {
                        kit::prop_row(ui, "Mesh", "A change to the mesh changes every object that shares it", |ui| {
                            ui.label(pl(format!("Shared by {users} object(s)")));
                        });
                    }
                }
            });
            if o.kind == Kind::Folder {
                return;
            }
            let is_object_mode = self.mode() == Mode::Object;
            if is_object_mode {
                self.transform_part(ui, &o);
            }
            if matches!(o.kind, Kind::Mesh(_)) {
                self.steps_part(ui, &o);
            }
            // In Edit mode the mesh is worked on, so where the whole object stands comes last.
            if !is_object_mode {
                self.transform_part(ui, &o);
            }
        });
    }
    fn transform_part(&mut self, ui: &mut egui::Ui, o: &Object) {
        kit::Fold::new("Transform").default_open(true).show(ui, |ui| {
            let mut place = o.place;
            let mut changed = VecRow::new("Position", &mut place.at).unit("m").show(ui).changed;
            changed |= VecRow::new("Rotation", &mut place.turn).unit("°").speed(TURN_DRAG).show(ui).changed;
            changed |= VecRow::new("Scale", &mut place.scale).show(ui).changed;
            if changed {
                self.change_place(o.id, place);
            }
        });
    }
    fn change_place(&mut self, id: Id, place: Place) {
        self.change_field("Transform", |state| {
            if let Some(o) = state.doc.object_mut(id) {
                o.place = place;
            }
        });
    }
}

/// A small picture at the end of a row that says something about its object.
fn mark(ui: &mut egui::Ui, glyph: &str, what: &str) {
    let (rect, resp) = ui.allocate_exact_size(egui::Vec2::splat(size::ICON), egui::Sense::hover());
    theme::glyph(ui.painter(), glyph, rect.center(), theme::TEXT_MUTED);
    resp.on_hover_text(what);
}
pub(super) fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(theme::text::SMALL).color(theme::TEXT_MUTED));
}
pub(super) fn setting(ui: &mut egui::Ui, setting: &mut Setting) {
    match setting {
        Setting::Length(label, value, range) => {
            let field = theme::drag_value(&mut **value).speed(FINE_DRAG).range(range.clone()).max_decimals(3);
            PropRow::new(label).unit("m").show(ui, |ui| ui.add(field));
        }
        Setting::Number(label, value, range) => {
            kit::slider_row(ui, label, "", false, theme::slider(&mut **value, range.clone()).max_decimals(2));
        }
        Setting::Percent(label, value, range) => {
            let mut percent = **value * 100.0;
            let (was, range) = (percent, range.start() * 100.0..=range.end() * 100.0);
            let field = theme::drag_value(&mut percent).speed(PERCENT_DRAG).range(range).max_decimals(1);
            PropRow::new(label).unit("%").show(ui, |ui| ui.add(field));
            if percent != was {
                **value = percent / 100.0;
            }
        }
        Setting::Angle(label, value) => {
            let mut degrees = value.to_degrees();
            let was = degrees;
            PropRow::new(label).unit("°").show(ui, |ui| ui.add(theme::drag_value(&mut degrees).speed(TURN_DRAG).max_decimals(2)));
            if degrees != was {
                **value = degrees.to_radians();
            }
        }
        Setting::Count(label, value, range) => {
            kit::prop_row(ui, label, "", |ui| ui.add(theme::drag_value(&mut **value).speed(0.1).range(range.clone())));
        }
        Setting::Switch(label, on) => {
            kit::prop_row(ui, label, "", |ui| ui.add(kit::Checkbox::without_text(on)));
        }
        Setting::Move(label, by) => vector(ui, label, "m", by),
        Setting::Scale(label, by) => vector(ui, label, "", by),
    }
}
fn vector(ui: &mut egui::Ui, label: &str, unit: &str, value: &mut Vec3) {
    let mut parts = value.to_array();
    if VecRow::new(label, &mut parts).unit(unit).show(ui).changed {
        *value = parts.into();
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/docks/tests.rs"]
mod tests;
