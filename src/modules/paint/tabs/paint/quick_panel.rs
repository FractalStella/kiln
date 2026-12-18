//! The Quick access dock (card 227): the shown set of `quick::Quick` as buttons. A click does what the thing does
//! elsewhere: a tool picks like its column button (through its action, so the Picker still springs back), a brush
//! like a pinned brush, a colour like a palette swatch, an action like its keys. Brush tiles and tool buttons dragged
//! onto the dock join the set; the + menu adds the current tool, brush or colour, or any action.
use super::quick::{Entry, Set};
use super::*;
use crate::theme::size;

/// The dock's name in the dock tree (`docks::PANELS`).
pub(super) const PANEL: &str = "quick";
/// What the dock says while its set is empty.
const EMPTY_HINT: &str = "Drag brushes and tools here, or use + to add the colour, brush or tool in use, or an action.";
/// The tip under each button: how to arrange the set.
const ARRANGE_TIP: &str = "Drag to move it, right-click to take it out";
/// Alpha of the dock's outline while a brush or tool is dragged over it, as the tool column shows a drop.
const DROP_ALPHA: u8 = 160;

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
    Show(usize),
}

impl Paint {
    fn keep_quick(&mut self) {
        if let Err(e) = super::quick::save(&self.quick) {
            crate::modules::notify(crate::modules::Level::Warn, format!("Could not save Quick access: {e:#}"));
        }
    }

    /// Adds `e` to the shown set and brings the dock up, so the painter sees where it went.
    pub(super) fn quick_add(&mut self, e: Entry) {
        let name = self.entry_name(&e);
        self.status = if self.quick.add(e) {
            self.keep_quick();
            format!("{name} is in Quick access")
        } else {
            format!("{name} is in Quick access already")
        };
        self.show_panel(PANEL);
    }

    fn entry_name(&self, e: &Entry) -> String {
        match e {
            Entry::Tool(id) => entry_tool(id).map_or_else(String::new, |t| t.name().to_string()),
            Entry::Brush(uuid) => self.brush_original(uuid).map_or_else(String::new, |b| b.name),
            Entry::Colour(c) => ops::rgb2hex(*c),
            Entry::Action(id) => entry_action(id).map_or_else(String::new, |a| a.label.to_string()),
        }
    }

    /// The Quick access dock: the set picker, then the set's buttons.
    pub(super) fn quick_panel(&mut self, ui: &mut egui::Ui) {
        let zone = ui.available_rect_before_wrap();
        let mut act = self.quick_header(ui);
        let entries = self.quick.set().map(|s| s.entries.clone()).unwrap_or_default();
        super::docks::dock_form(ui, |ui| {
            if entries.is_empty() {
                ui.label(egui::RichText::new(EMPTY_HINT).size(crate::theme::text::SMALL).color(crate::theme::TEXT_MUTED));
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(size::GAP_S, size::GAP_S);
                let mut rects = Vec::with_capacity(entries.len());
                let mut over: Option<(usize, usize, bool)> = None;
                for (i, e) in entries.iter().enumerate() {
                    // A brush since deleted, or a tool or action Kiln no longer has, takes no room.
                    let Some(resp) = self.entry_button(ui, e) else {
                        rects.push(egui::Rect::NOTHING);
                        continue;
                    };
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
                    resp.context_menu(|ui| {
                        if crate::theme::menu_item_icon(ui, "minus", crate::theme::TEXT_SECONDARY, "Take out of Quick access").clicked() {
                            act = Some(QuickAct::Remove(i));
                            ui.close();
                        }
                    });
                }
                let at = ui.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
                if let (Some((from, to, dropped)), Some(at)) = (over, at)
                    && from != to
                {
                    let r = rects[to];
                    let after = at.x > r.center().x;
                    if dropped {
                        act = Some(QuickAct::Move(from, to, after));
                    } else {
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
                self.quick.remove(i);
                self.keep_quick();
            }
            Some(QuickAct::Move(from, to, after)) => {
                self.quick.move_entry(from, to, after);
                self.keep_quick();
            }
            Some(QuickAct::Add(e)) => self.quick_add(e),
            Some(QuickAct::NewSet) => {
                self.quick.new_set();
                self.keep_quick();
            }
            Some(QuickAct::Rename(name)) => {
                self.quick.rename(&name);
                self.keep_quick();
            }
            Some(QuickAct::Delete) => {
                self.quick_deleted = self.quick.delete_set();
                self.keep_quick();
            }
            Some(QuickAct::Restore) => {
                if let Some(gone) = self.quick_deleted.take() {
                    self.quick.restore(gone);
                    self.keep_quick();
                }
            }
            Some(QuickAct::Show(n)) => {
                self.quick.current = n;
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
                if let Some(a) = actions::ACTIONS.iter().find(|a| a.id == id.as_str()) {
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
        let names: Vec<String> = self.quick.sets.iter().map(|s| s.name.clone()).collect();
        let current = self.quick.current.min(names.len().saturating_sub(1));
        ui.allocate_ui_with_layout(vec2(ui.available_width(), size::HEADER), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            let menu = crate::theme::icon_btn(ui, "menu", "Sets: new, rename, delete");
            egui::Popup::menu(&menu).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| {
                act = self.quick_set_menu(ui, names.get(current).map(String::as_str));
            });
            let add = crate::theme::icon_btn(ui, "plus", "Add the tool, brush or colour in use, or an action");
            egui::Popup::menu(&add).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| {
                act = self.quick_add_menu(ui).or(act.take());
            });
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if let Some(name) = &mut self.quick_renaming {
                    let field = ui.add(
                        egui::TextEdit::singleline(name).id(egui::Id::unique("paint_quick_rename")).desired_width(ui.available_width()),
                    );
                    field.request_focus();
                    if field.lost_focus() {
                        // Enter or a click away keeps the name; Esc keeps the old one.
                        if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            act = Some(QuickAct::Rename(name.clone()));
                        }
                        self.quick_renaming = None;
                    }
                } else if names.is_empty() {
                    ui.label(egui::RichText::new("No sets yet").color(crate::theme::TEXT_MUTED));
                } else {
                    let mut pick = current;
                    egui::ComboBox::from_id_salt("paint_quick_set").width(ui.available_width()).selected_text(&names[current]).show_ui(
                        ui,
                        |ui| {
                            for (n, name) in names.iter().enumerate() {
                                ui.selectable_value(&mut pick, n, name);
                            }
                        },
                    );
                    if pick != current {
                        act = Some(QuickAct::Show(pick));
                    }
                }
            });
        });
        act
    }

    /// The set menu: a new set, renaming and deleting the shown one, and bringing back the one just deleted.
    fn quick_set_menu(&mut self, ui: &mut egui::Ui, shown: Option<&str>) -> Option<QuickAct> {
        let tint = crate::theme::TEXT_SECONDARY;
        let mut act = None;
        if crate::theme::menu_item_icon(ui, "plus", tint, "New set").clicked() {
            act = Some(QuickAct::NewSet);
        }
        let has = shown.is_some();
        if crate::theme::enabled_group(ui, has, "There is no set yet", |ui| crate::theme::menu_item_icon(ui, "pen", tint, "Rename set"))
            .inner
            .clicked()
        {
            self.quick_renaming = shown.map(str::to_string);
        }
        if crate::theme::enabled_group(ui, has, "There is no set yet", |ui| crate::theme::menu_item_icon(ui, "delete", tint, "Delete set"))
            .inner
            .clicked()
        {
            act = Some(QuickAct::Delete);
        }
        if let Some((_, Set { name, .. })) = &self.quick_deleted
            && crate::theme::menu_item_icon(ui, "undo", tint, &format!("Bring back {name}")).clicked()
        {
            act = Some(QuickAct::Restore);
        }
        act
    }

    /// The + menu: the tool, brush and colour in use, and every action that is not a tool.
    fn quick_add_menu(&mut self, ui: &mut egui::Ui) -> Option<QuickAct> {
        let tint = crate::theme::TEXT_SECONDARY;
        let mut act = None;
        let tool = self.tool.shown().then(|| self.tool.spec().action.id);
        if crate::theme::enabled_group(ui, tool.is_some() && !self.on_pinned_brush(), "The tool in use is a pinned brush", |ui| {
            crate::theme::menu_item_icon(ui, "pencil", tint, "Add the tool in use")
        })
        .inner
        .clicked()
        {
            act = tool.map(|id| QuickAct::Add(Entry::Tool(id.to_string())));
        }
        if crate::theme::menu_item_icon(ui, "brush", tint, "Add the brush in use").clicked() {
            act = Some(QuickAct::Add(Entry::Brush(self.opts.brush.uuid.clone())));
        }
        if crate::theme::enabled_group(ui, !self.clear[0], "The colour is set to transparent", |ui| {
            crate::theme::menu_item_icon(ui, "paint", tint, "Add the colour in use")
        })
        .inner
        .clicked()
        {
            act = Some(QuickAct::Add(Entry::Colour(self.c1)));
        }
        crate::theme::sub_menu(ui, "Add an action", "plus", |ui| {
            crate::theme::fit_menu(ui, |ui| {
                for a in actions::ACTIONS.iter().filter(|a| a.in_palette && entry_tool(a.id).is_none()) {
                    if crate::theme::menu_item(ui, a.label).clicked() {
                        act = Some(QuickAct::Add(Entry::Action(a.id.to_string())));
                    }
                }
            });
        });
        act
    }

    /// One entry's button, `None` when what it stands for is gone.
    fn entry_button(&self, ui: &mut egui::Ui, e: &Entry) -> Option<egui::Response> {
        let tile = vec2(size::TOOL_BUTTON, size::TOOL_BUTTON);
        let resp = match e {
            Entry::Tool(id) => {
                let t = entry_tool(id)?;
                let spec = t.spec();
                let lit = self.tool_lit(t);
                let (rect, resp) = ui.allocate_exact_size(tile, Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, t.name()));
                super::pinned::button_back(ui.painter(), rect, lit, resp.hovered());
                tool_icon(ui.painter(), t, rect.center(), if lit { crate::theme::ACCENT } else { spec.group.colour() });
                let keys = actions::keys(&spec.action);
                crate::theme::steady_tip(resp, |ui| tip_lines(ui, t.name(), &keys, spec.hint))
            }
            Entry::Brush(uuid) => {
                let b = self.brush_original(uuid)?;
                let lit = self.brush_lit(uuid);
                let (rect, resp) = ui.allocate_exact_size(tile, Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, &b.name));
                super::pinned::button_back(ui.painter(), rect, lit, resp.hovered());
                let tint = if lit { crate::theme::ACCENT } else { super::pinned::PIN_TINT };
                super::tool_icons::paint_icon(ui.painter(), super::tool_icons::Icon::of_brush(&b), rect.center(), tint);
                crate::theme::steady_tip(resp, |ui| tip_lines(ui, &b.name, "", &b.note))
            }
            Entry::Colour(c) => {
                let lit = self.c1 == *c && !self.clear[0];
                let hex = ops::rgb2hex(*c);
                let (rect, resp) = ui.allocate_exact_size(tile, Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, &hex));
                super::pinned::button_back(ui.painter(), rect, false, resp.hovered());
                super::colour_panel::swatch(ui.painter(), rect.shrink(size::GAP_S), *c, false);
                if lit {
                    ui.painter().rect_stroke(
                        rect,
                        size::GAP_S,
                        egui::Stroke::new(size::SELECTED_EDGE, crate::theme::TEXT),
                        egui::StrokeKind::Inside,
                    );
                }
                crate::theme::steady_tip(resp, |ui| tip_lines(ui, &hex, "", "Makes it the brush colour"))
            }
            Entry::Action(id) => {
                let a = entry_action(id)?;
                let font = egui::FontId::proportional(crate::theme::text::BODY);
                let text = ui.painter().layout_no_wrap(a.label.to_string(), font, crate::theme::TEXT_SECONDARY);
                let w = (text.size().x + size::GAP_S * 4.0).max(size::TOOL_BUTTON);
                let (rect, resp) = ui.allocate_exact_size(vec2(w, size::TOOL_BUTTON), Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, a.label));
                super::pinned::button_back(ui.painter(), rect, false, resp.hovered());
                ui.painter().galley(rect.center() - text.size() / 2.0, text, crate::theme::TEXT_SECONDARY);
                let keys = actions::keys(a);
                crate::theme::steady_tip(resp, |ui| tip_lines(ui, a.label, &keys, ""))
            }
        };
        Some(resp)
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
        let edge = egui::Stroke::new(size::SELECTED_EDGE, crate::theme::a(crate::theme::TEXT_SECONDARY, DROP_ALPHA));
        ui.painter().rect_stroke(zone.shrink(1.0), size::GAP_S, edge, egui::StrokeKind::Inside);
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
    actions::ACTIONS.iter().find(|a| a.id == id)
}

/// A button's tip: the name with its keys, what it does, and how to arrange it.
fn tip_lines(ui: &mut egui::Ui, name: &str, keys: &str, what: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(name).strong().color(crate::theme::TEXT));
        let w = crate::theme::keycaps_width(ui.painter(), keys);
        let (r, _) = ui.allocate_exact_size(vec2(w, size::CONTROL), Sense::hover());
        crate::theme::keycaps(ui.painter(), r.right_center(), keys, crate::theme::TEXT_MUTED);
    });
    if !what.is_empty() {
        ui.label(egui::RichText::new(what).small().color(crate::theme::TEXT_SECONDARY));
    }
    ui.label(egui::RichText::new(ARRANGE_TIP).small().color(crate::theme::TEXT_MUTED));
}
