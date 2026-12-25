//! The Quick access dock (card 227): the shown set of `quick::Quick` as buttons. A click does what the thing does
//! elsewhere: a tool picks like its column button (through its action, so the Picker still springs back), a brush
//! like a pinned brush, a colour like a palette swatch, an action like its keys. Brush tiles and tool buttons dragged
//! onto the dock join the set; the + menu adds the current tool, brush or colour, or any action.
use super::quick::{Entry, Quick};
use super::*;
use crate::theme::size;

/// The dock's name in the dock tree (`docks::PANELS`).
pub(super) const PANEL: &str = "quick";
/// The rename field's id, so the set menu can focus it as it opens.
const RENAME_ID: &str = "paint_quick_rename";
/// The room on each side of an action button's label, as a dock's body is inset.
const ACTION_PAD: f32 = size::INSET;

/// A Quick access button being dragged: its place in the set.
#[derive(Clone, Copy)]
struct QuickDrag(usize);

/// What the dock's buttons and menus asked for this frame.
enum QuickAct {
    Use(usize),
    Remove(usize),
    Move(usize, usize, bool),
    Add(Entry),
    NewSet,
    Rename(String),
    Delete,
    Restore,
    Undo,
    Redo,
    Show(usize),
}

impl Paint {
    fn keep_quick(&mut self) {
        super::quick::save(&self.docks.quick);
    }

    /// Changes the sets as one undo step called `what` ("adding Smudge") and keeps them; false when nothing changed.
    fn change_quick(&mut self, what: String, change: impl FnOnce(&mut Quick)) -> bool {
        let changed = super::quick::change(&mut self.docks.quick_history, &mut self.docks.quick, what, change);
        if changed {
            self.keep_quick();
        }
        changed
    }

    /// Undoes the last change to the sets, or with `redo` makes it again.
    fn step_quick(&mut self, redo: bool) {
        let docks = &mut self.docks;
        let before = docks.quick.clone();
        let stepped = if redo { docks.quick_history.redo(&mut docks.quick) } else { docks.quick_history.undo(&mut docks.quick) };
        if !stepped {
            return;
        }
        if let Some(lost) = super::quick::lost_set(&before, &docks.quick) {
            docks.quick_deleted = Some(lost);
        } else if docks.quick_deleted.as_ref().is_some_and(|(_, set)| docks.quick.sets.contains(set)) {
            // The step brought the deleted set back itself; "Bring back" would double it.
            docks.quick_deleted = None;
        }
        self.keep_quick();
    }

    /// Adds `e` to the shown set and brings the dock up, so the painter sees where it went.
    pub(super) fn quick_add(&mut self, e: Entry) {
        let name = self.entry_name(&e).unwrap_or_else(|| "It".to_string());
        let added = self.change_quick(format!("adding {name}"), |q| {
            q.add(e);
        });
        if added {
            self.note(format!("{name} is in Quick access"));
        } else {
            self.note(format!("{name} is in Quick access already"));
        }
        self.show_panel(PANEL);
    }

    /// What entry `e` is called, `None` when what it names is gone (a deleted brush, a tool Kiln no longer shows).
    fn entry_name(&self, e: &Entry) -> Option<String> {
        match e {
            Entry::Tool(id) => entry_tool(id).map(|t| t.name().to_string()),
            Entry::Brush(uuid) => self.brush_original(uuid).map(|b| b.name),
            Entry::Colour(c) => Some(ops::rgb2hex(*c)),
            Entry::Action(id) => entry_action(id).map(|a| a.label.to_string()),
        }
    }

    /// `entry_name` for a button that may show a missing thing.
    fn button_name(&self, e: Option<&Entry>) -> String {
        e.and_then(|e| self.entry_name(e)).unwrap_or_else(|| "a missing button".to_string())
    }

    /// The Quick access dock: the set picker, then the set's buttons.
    pub(super) fn quick_panel(&mut self, ui: &mut egui::Ui) {
        let zone = ui.available_rect_before_wrap();
        let mut act = self.quick_header(ui);
        let entries = self.docks.quick.set().map(|s| s.entries.clone()).unwrap_or_default();
        if entries.is_empty() {
            let rect = ui.available_rect_before_wrap();
            if crate::theme::empty_state(ui, rect, "This set is empty", "Drag brushes and tools here.", &["Add the brush in use"]).is_some()
            {
                act = Some(QuickAct::Add(Entry::Brush(self.kit.brush().uuid.clone())));
            }
        }
        super::docks::dock_form(ui, |ui| {
            if entries.is_empty() {
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(size::GAP_S, size::GAP_S);
                let mut rects = Vec::with_capacity(entries.len());
                let mut over: Option<(usize, usize, bool)> = None;
                for (i, e) in entries.iter().enumerate() {
                    let resp = self.entry_button(ui, e);
                    rects.push(resp.rect);
                    if resp.clicked() {
                        act = Some(QuickAct::Use(i));
                    }
                    if resp.drag_started() {
                        resp.dnd_set_drag_payload(QuickDrag(i));
                    }
                    if let Some(d) = resp.dnd_release_payload::<QuickDrag>() {
                        over = Some((d.0, i, true));
                    } else if let Some(d) = resp.dnd_hover_payload::<QuickDrag>() {
                        over = over.or(Some((d.0, i, false)));
                    }
                    crate::ui::menu::right_click(&resp, |ui| {
                        if crate::ui::menu::item(ui, "minus", "Take out of Quick access").clicked() {
                            act = Some(QuickAct::Remove(i));
                            ui.close();
                        }
                    });
                }
                let at = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
                if let (Some((from, to, dropped)), Some(at)) = (over, at) {
                    let r = rects[to];
                    let after = at.x > r.center().x;
                    // Onto itself, or onto the side of a neighbour that touches it, changes nothing: no line, no move.
                    let stays = from == to || (to == from + 1 && !after) || (to + 1 == from && after);
                    if !stays && dropped {
                        act = Some(QuickAct::Move(from, to, after));
                    } else if !stays {
                        let edge = if after { crate::theme::DropEdge::Right } else { crate::theme::DropEdge::Left };
                        crate::theme::drop_line(ui.painter(), r, edge);
                    }
                }
            });
        });
        act = self.quick_drop(ui, zone).or(act);
        match act {
            Some(QuickAct::Use(i)) => {
                if let Some(e) = entries.get(i) {
                    self.use_entry(e);
                }
            }
            Some(QuickAct::Remove(i)) => {
                let name = self.button_name(entries.get(i));
                let gone = self.change_quick(format!("taking out {name}"), |q| {
                    q.remove(i);
                });
                if gone {
                    self.note(format!("{name} is out of Quick access. Undo is in the Quick access set menu"));
                }
            }
            Some(QuickAct::Move(from, to, after)) => {
                let name = self.button_name(entries.get(from));
                self.change_quick(format!("moving {name}"), |q| q.move_entry(from, to, after));
            }
            Some(QuickAct::Add(e)) => self.quick_add(e),
            Some(QuickAct::NewSet) => {
                self.change_quick("adding a set".to_string(), Quick::new_set);
            }
            Some(QuickAct::Rename(name)) => {
                let was = self.docks.quick.set().map(|s| s.name.clone()).unwrap_or_default();
                self.change_quick(format!("renaming {was}"), |q| q.rename(&name));
            }
            Some(QuickAct::Delete) => {
                let name = self.docks.quick.set().map(|s| s.name.clone()).unwrap_or_default();
                let mut gone = None;
                self.change_quick(format!("deleting {name}"), |q| gone = q.delete_set());
                self.docks.quick_deleted = gone;
            }
            Some(QuickAct::Restore) => {
                if let Some(gone) = self.docks.quick_deleted.take() {
                    self.change_quick(format!("bringing back {}", gone.1.name), |q| q.restore(gone));
                }
            }
            Some(QuickAct::Undo) => self.step_quick(false),
            Some(QuickAct::Redo) => self.step_quick(true),
            Some(QuickAct::Show(n)) => {
                self.docks.quick.current = n;
                self.keep_quick();
            }
            None => {}
        }
    }

    /// Does what entry `e` stands for.
    fn use_entry(&mut self, e: &Entry) {
        match e {
            Entry::Tool(id) | Entry::Action(id) => {
                // Queued like its keys, so an open transform is applied first and a live edit waits (`run_queued`).
                if let Some(a) = entry_action(id) {
                    self.queued.push(a.id);
                }
            }
            Entry::Brush(uuid) => self.pick_pinned(uuid),
            Entry::Colour(c) => self.set_color(1, *c),
        }
    }

    /// The header: the set picker (or the name being typed), then + (add) and the set menu.
    fn quick_header(&mut self, ui: &mut egui::Ui) -> Option<QuickAct> {
        let mut act = None;
        let names: Vec<String> = self.docks.quick.sets.iter().map(|s| s.name.clone()).collect();
        let current = self.docks.quick.current.min(names.len().saturating_sub(1));
        ui.allocate_ui_with_layout(vec2(ui.available_width(), size::HEADER), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            let menu = crate::theme::icon_btn(ui, "menu", "Set menu: undo, redo, new, rename, delete, bring back");
            crate::ui::menu::of(&menu).show(|ui| {
                act = self.quick_set_menu(ui, names.get(current).map(String::as_str));
            });
            let add = crate::theme::icon_btn(ui, "plus", "Add the tool, brush or colour in use, or an action");
            crate::ui::menu::of(&add).show(|ui| {
                act = self.quick_add_menu(ui).or(act.take());
            });
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if let Some(name) = &mut self.docks.quick_renaming {
                    let field = ui.add(
                        crate::theme::kit::TextEdit::singleline(name)
                            .id(egui::Id::unique(RENAME_ID))
                            .hint_text("e.g. Inking")
                            .desired_width(ui.available_width()),
                    );
                    if field.lost_focus() {
                        // Enter or a click away keeps the name; Esc keeps the old one.
                        if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            act = Some(QuickAct::Rename(name.clone()));
                        }
                        self.docks.quick_renaming = None;
                    }
                } else if names.is_empty() {
                    ui.label(egui::RichText::new("No sets yet").color(crate::theme::TEXT_MUTED));
                } else {
                    let mut pick = current;
                    crate::theme::kit::ComboBox::from_id_salt("paint_quick_set")
                        .width(ui.available_width())
                        .selected_text(&names[current])
                        .show_ui(ui, |ui| {
                            for (n, name) in names.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, &mut pick, n, name);
                            }
                        });
                    if pick != current {
                        act = Some(QuickAct::Show(pick));
                    }
                }
            });
        });
        act
    }

    /// The set menu: undo and redo of any change to the sets, a new set, renaming and deleting the shown one, and
    /// bringing back the one just deleted (also after later changes, which an undo would take back first).
    fn quick_set_menu(&mut self, ui: &mut egui::Ui, shown: Option<&str>) -> Option<QuickAct> {
        let mut act = None;
        for (redo, icon, verb) in [(false, "undo", "Undo"), (true, "redo", "Redo")] {
            let steps = &self.docks.quick_history;
            let what = if redo { steps.redo_name() } else { steps.undo_name() };
            let text = what.map_or_else(|| verb.to_string(), |what| format!("{verb} {what}"));
            let none = if redo { "Nothing to redo in Quick access" } else { "Nothing to undo in Quick access" };
            if crate::ui::menu::item_if(ui, what.is_some(), icon, &text).on_disabled_hover_text(none).clicked() {
                act = Some(if redo { QuickAct::Redo } else { QuickAct::Undo });
            }
        }
        ui.separator();
        if crate::ui::menu::item(ui, "plus", "New set").clicked() {
            act = Some(QuickAct::NewSet);
        }
        let has = shown.is_some();
        if crate::theme::enabled_group(ui, has, "There is no set yet", |ui| crate::ui::menu::item(ui, "rename", "Rename set"))
            .inner
            .clicked()
        {
            self.docks.quick_renaming = shown.map(str::to_string);
            // Focus once, as it opens, so a click away ends the rename.
            ui.memory_mut(|m| m.request_focus(egui::Id::unique(RENAME_ID)));
        }
        if crate::theme::enabled_group(ui, has, "There is no set yet", |ui| crate::ui::menu::item(ui, "delete", "Delete set"))
            .inner
            .clicked()
        {
            act = Some(QuickAct::Delete);
        }
        if let Some((_, set)) = &self.docks.quick_deleted
            && crate::ui::menu::item(ui, "reset", &format!("Bring back {}", set.name)).clicked()
        {
            act = Some(QuickAct::Restore);
        }
        act
    }

    /// The + menu: the tool, brush and colour in use, and every action that is not a tool.
    fn quick_add_menu(&mut self, ui: &mut egui::Ui) -> Option<QuickAct> {
        let mut act = None;
        let tool = self.tool.shown().then(|| self.tool.spec().action.id);
        if crate::theme::enabled_group(ui, tool.is_some() && !self.on_pinned_brush(), "The tool in use is a pinned brush", |ui| {
            crate::ui::menu::item(ui, "plus", "Add the tool in use")
        })
        .inner
        .clicked()
        {
            act = tool.map(|id| QuickAct::Add(Entry::Tool(id.to_string())));
        }
        if crate::ui::menu::item(ui, "plus", "Add the brush in use").clicked() {
            act = Some(QuickAct::Add(Entry::Brush(self.kit.brush().uuid.clone())));
        }
        if crate::theme::enabled_group(ui, !self.col.clear[0], "The colour is set to transparent", |ui| {
            crate::ui::menu::item(ui, "plus", "Add the colour in use")
        })
        .inner
        .clicked()
        {
            act = Some(QuickAct::Add(Entry::Colour(self.col.c1)));
        }
        crate::ui::menu::sub(ui, "plus", "Add an action", |ui| {
            for a in actions::KEYS.actions().filter(|a| a.in_palette && entry_tool(a.id).is_none()) {
                if crate::ui::menu::item(ui, "", a.label).clicked() {
                    act = Some(QuickAct::Add(Entry::Action(a.id.to_string())));
                }
            }
        });
        act
    }

    /// One entry's button. An entry whose brush, tool or action is gone shows a muted warning tile, so it can still be
    /// taken out.
    fn entry_button(&self, ui: &mut egui::Ui, e: &Entry) -> egui::Response {
        let tile = vec2(size::TOOL_BUTTON, size::TOOL_BUTTON);
        let flyout_tip = crate::ui::tip::card;
        let gone = |ui: &mut egui::Ui, what: &str| {
            let (rect, resp) = ui.allocate_exact_size(tile, Sense::click_and_drag());
            super::pinned::button_back(ui.painter(), rect, false, resp.hovered());
            crate::theme::glyph(ui.painter(), "warning", rect.center(), crate::theme::TEXT_MUTED);
            let note = format!("This {what} is no longer in Kiln. Right-click to take it out.");
            crate::theme::steady_tip(resp, |ui| flyout_tip(ui, "Missing", "", &note))
        };
        match e {
            Entry::Tool(id) => {
                let Some(t) = entry_tool(id) else { return gone(ui, "tool") };
                let spec = t.spec();
                let lit = self.tool_lit(t);
                let (rect, resp) = ui.allocate_exact_size(tile, Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, t.name()));
                super::pinned::button_back(ui.painter(), rect, lit, resp.hovered());
                tool_icon(ui.painter(), t, rect.center(), if lit { crate::theme::ACCENT } else { crate::theme::TOOL });
                let keys = actions::keys(&spec.action);
                crate::theme::steady_tip(resp, |ui| flyout_tip(ui, t.name(), &keys, spec.hint))
            }
            Entry::Brush(uuid) => {
                let Some(b) = self.brush_original(uuid) else { return gone(ui, "brush") };
                let lit = self.brush_lit(uuid);
                let (rect, resp) = ui.allocate_exact_size(tile, Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, &b.name));
                super::pinned::button_back(ui.painter(), rect, lit, resp.hovered());
                let tint = if lit { crate::theme::ACCENT } else { crate::theme::TOOL };
                super::tool_icons::paint_icon(ui.painter(), super::tool_icons::Icon::of_brush(&b), rect.center(), tint);
                crate::theme::steady_tip(resp, |ui| flyout_tip(ui, &b.name, "", &b.note))
            }
            Entry::Colour(c) => {
                let lit = self.col.c1 == *c && !self.col.clear[0];
                let hex = ops::rgb2hex(*c);
                let (rect, resp) = ui.allocate_exact_size(tile, Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, &hex));
                super::pinned::button_back(ui.painter(), rect, false, resp.hovered());
                crate::ui::colour::swatch(ui.painter(), rect.shrink(size::GAP_S), Some(crate::ui::colour::opaque(*c)));
                if lit {
                    // The current colour is ringed in the ember, as in the Colour dock.
                    let ring = egui::Stroke::new(size::SELECTED_EDGE, crate::theme::ACCENT);
                    ui.painter().rect_stroke(rect, size::GAP_S, ring, egui::StrokeKind::Inside);
                }
                crate::theme::steady_tip(resp, |ui| flyout_tip(ui, &hex, "", "Makes it the brush colour"))
            }
            Entry::Action(id) => {
                let Some(a) = entry_action(id) else { return gone(ui, "action") };
                // Actions have no icons of their own, so they show their name, shortened to fit the dock.
                let font = egui::FontId::proportional(crate::theme::text::BODY);
                let room = (ui.available_width().max(ui.max_rect().width()) - ACTION_PAD * 2.0).max(size::TOOL_BUTTON);
                let label = crate::theme::elide(ui.painter(), a.label, &font, room, false);
                let text = ui.painter().layout_no_wrap(label, font, crate::theme::TEXT);
                let w = (text.size().x + ACTION_PAD * 2.0).max(size::TOOL_BUTTON);
                let (rect, resp) = ui.allocate_exact_size(vec2(w, size::TOOL_BUTTON), Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, a.label));
                super::pinned::button_back(ui.painter(), rect, false, resp.hovered());
                ui.painter().galley(rect.center() - text.size() / 2.0, text, crate::theme::TEXT);
                let keys = actions::keys(a);
                crate::theme::steady_tip(resp, |ui| flyout_tip(ui, a.label, &keys, ""))
            }
        }
    }

    /// Takes a brush tile or a tool button dropped on the dock (`zone`) into the set; outlines the dock while one is
    /// over it.
    fn quick_drop(&mut self, ui: &mut egui::Ui, zone: egui::Rect) -> Option<QuickAct> {
        let ctx = ui.ctx().clone();
        let entry = egui::DragAndDrop::payload::<super::brush_library::TileDrag>(&ctx)
            .map(|d| Entry::Brush(d.1.clone()))
            .or_else(|| super::chrome::dragged_tool(&ctx).map(|t| Entry::Tool(t.spec().action.id.to_string())))?;
        if !crate::ui::pointer::Pointer::of(&ctx).pos.is_some_and(|p| zone.contains(p)) {
            return None;
        }
        super::pinned::drop_outline(ui.painter(), zone);
        if ctx.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(&ctx);
            return Some(QuickAct::Add(entry));
        }
        None
    }
}

/// The tool a Quick access entry names, if Kiln shows it.
fn entry_tool(id: &str) -> Option<Tool> {
    SPECS.iter().find(|s| s.action.id == id && s.tool.shown()).map(|s| s.tool)
}

/// The action a Quick access entry names.
fn entry_action(id: &str) -> Option<&'static crate::ui::actions::Action> {
    actions::KEYS.find(id)
}
