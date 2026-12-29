//! The tabs of the open modules in the top bar: one for each, whichever of its files shows, in groups that fold away.
use crate::leave::Act;
use crate::module::{Kind, Request};
use crate::order::that_fit;
use crate::window::KilnWindow;
use egui::{Context, FontId, Rect, Response, Sense, Ui, UiBuilder, vec2};
use kiln_commands::Fixed;
use kiln_controls::menu::{self, Item};
use kiln_controls::{Answer, Button, by_hand, dialog, tabs, text as words, tip};
use kiln_look::Icon;
use kiln_look::colours::*;
use kiln_look::sizes::{CONTROL, ROUND, gap, text};
use kiln_look::{fonts, states};

/// The button that lists the tabs that do not fit.
const MORE: f32 = 48.0;
/// The names of the colours a group can have.
const COLOURS: [&str; 8] = ["Red", "Orange", "Olive", "Green", "Teal", "Blue", "Violet", "Pink"];

/// What stands in the row.
#[derive(Clone, Copy)]
enum Part {
    Tab(&'static Kind),
    /// The coloured name before the tabs of a group.
    Group(usize),
}

/// What the user did in the row. It happens when the row is drawn.
enum Did {
    Show(&'static str),
    Ask(Request, &'static str),
    /// Closes these modules, with all their files.
    Close(Vec<String>),
    NewGroup(&'static str),
    Join(&'static str, usize),
    Leave(&'static str),
    Fold(usize),
    Colour(usize, u8),
    Rename(usize),
    Ungroup(usize),
    Move(&'static str, Option<&'static str>),
}

impl KilnWindow {
    /// How the tab of a module looks.
    fn module_tab(&self, kind: &'static Kind) -> tabs::Document<'static> {
        let away = self.open.of(kind.id).any(|opened| opened.away);
        let window = if away { "Move it back into Kiln's window" } else { "Move it into its own window" };
        tabs::Document {
            name: kind.name,
            open: self.open.shown().is_some_and(|opened| opened.kind.id == kind.id),
            unsaved: self.open.of(kind.id).any(|opened| opened.is_unsaved()),
            close: Some(if kind.files.is_some() { "Close it and all its files" } else { "Close" }),
            // The tabs of its files have it.
            window: kind.files.is_none().then_some(window),
        }
    }

    /// The least room the row needs: the open tab, and the list of the others.
    pub(crate) fn least_tabs(&self, ui: &Ui) -> f32 {
        let own = self.open.shown().map_or(0.0, |opened| tabs::document_width(ui.painter(), &self.module_tab(opened.kind)) + gap::S);
        own + if self.remembered.order.open.len() > 1 { MORE + gap::S } else { 0.0 }
    }

    /// How much of `room` the row takes.
    pub(crate) fn tabs_width(&self, ui: &Ui, room: f32) -> f32 {
        let parts = self.parts();
        let widths = self.widths(ui, &parts);
        let fit = self.fitting(&parts, &widths, room);
        let more = if fit.len() < parts.len() { MORE + gap::S } else { 0.0 };
        fit.iter().map(|i| widths[*i]).sum::<f32>() + more
    }

    /// Which of the parts have room.
    fn fitting(&self, parts: &[Part], widths: &[f32], room: f32) -> Vec<usize> {
        let shown = self.open.shown().map(|opened| opened.kind.id);
        let current = parts.iter().position(|part| matches!(part, Part::Tab(kind) if Some(kind.id) == shown));
        that_fit(widths, current, room, MORE + gap::S)
    }

    /// How wide each part is, with the gap after it.
    fn widths(&self, ui: &Ui, parts: &[Part]) -> Vec<f32> {
        let width = |part: &Part| match part {
            Part::Tab(kind) => tabs::document_width(ui.painter(), &self.module_tab(kind)),
            Part::Group(group) => group_width(ui, &self.group_words(*group)),
        };
        parts.iter().map(|part| width(part) + gap::S).collect()
    }

    /// What stands in the row, from the left. Of a group that is folded only the open tab shows.
    fn parts(&self) -> Vec<Part> {
        let order = &self.remembered.order;
        let mut parts = Vec::new();
        let mut last = None;
        for id in &order.open {
            let Some(kind) = self.kind(id) else { continue };
            let group = order.group_of(id);
            if group != last {
                parts.extend(group.map(Part::Group));
                last = group;
            }
            let is_open = self.open.shown().is_some_and(|opened| opened.kind.id == kind.id);
            if is_open || group.is_none_or(|group| !order.groups[group].folded) {
                parts.push(Part::Tab(kind));
            }
        }
        parts
    }

    /// The open modules of a group.
    fn open_in_group(&self, group: usize) -> Vec<String> {
        self.remembered.order.open.iter().filter(|id| self.remembered.order.group_of(id) == Some(group)).cloned().collect()
    }

    /// What is written on a group: its name, and how many tabs it holds back.
    fn group_words(&self, group: usize) -> String {
        let count = self.open_in_group(group).len();
        let group = &self.remembered.order.groups[group];
        if group.folded { format!("{} {count}", group.name).trim().into() } else { group.name.clone() }
    }

    /// Draws the row in `rect`.
    pub(crate) fn module_tabs(&mut self, ui: &mut Ui, rect: Rect) {
        let mut ui = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("kiln_modules"));
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        ui.spacing_mut().item_spacing.x = gap::S;
        let parts = self.parts();
        let widths = self.widths(&ui, &parts);
        let fit = self.fitting(&parts, &widths, rect.width());
        let mut did = None;
        let (mut places, mut groups) = (Vec::new(), Vec::new());
        ui.horizontal(|ui| {
            for part in fit.iter().map(|i| parts[*i]) {
                match part {
                    Part::Tab(kind) => {
                        let resp = self.draw_tab(ui, kind, &mut did);
                        places.push((kind.id, resp));
                    }
                    Part::Group(group) => groups.push((group, self.draw_group(ui, group, &mut did).rect)),
                }
            }
            if fit.len() < parts.len() {
                let hidden = (0..parts.len()).filter(|i| !fit.contains(i)).map(|i| parts[i]);
                self.draw_more(ui, hidden.collect(), &mut did);
            }
        });
        let let_go = places.iter().find(|(_, resp)| resp.drag_stopped()).map(|(id, _)| *id);
        let onto = ui.input(|i| i.pointer.latest_pos()).and_then(|at| groups.iter().find(|(_, rect)| rect.contains(at)));
        if let Some((id, before)) = tabs::dragged(&ui, &places) {
            did = Some(Did::Move(id, before));
        }
        if let (Some(id), Some((group, _))) = (let_go, onto) {
            did = Some(Did::Join(id, *group));
        }
        if let Some(did) = did {
            self.do_tab(did, &ui.ctx().clone());
        }
    }

    /// Draws the tab of a module, with its menu.
    fn draw_tab(&self, ui: &mut Ui, kind: &'static Kind, did: &mut Option<Did>) -> Response {
        let look = self.module_tab(kind);
        let out = ui.push_id(kind.id, |ui| tabs::document(ui, &look, |p, rect| kind.icon.draw(p, rect.center(), kind.colour))).inner;
        let resp = tip::titled(out.tab, kind.name, kind.about);
        if out.closed {
            *did = Some(Did::Close(vec![kind.id.into()]));
        } else if out.window {
            *did = Some(Did::Ask(Request::OwnWindow, kind.id));
        } else if resp.clicked() {
            *did = Some(Did::Show(kind.id));
        }
        let order = &self.remembered.order;
        menu::right_click_under(&resp, |ui| {
            if let Some(name) = look.window
                && Item::new(name).icon(Icon::PopOut).keys(Fixed::OwnWindow.keys()).show(ui).clicked()
            {
                *did = Some(Did::Ask(Request::OwnWindow, kind.id));
            }
            if Item::new("Put in a new group").icon(Icon::Group).show(ui).clicked() {
                *did = Some(Did::NewGroup(kind.id));
            }
            let own = order.group_of(kind.id);
            for (i, group) in order.groups.iter().enumerate().filter(|(i, _)| Some(*i) != own) {
                let name = if group.name.is_empty() { COLOURS[usize::from(group.colour) % 8] } else { &group.name };
                if Item::new(format!("Put in the group {name}")).thing(Icon::Group, colour_of(group.colour)).show(ui).clicked() {
                    *did = Some(Did::Join(kind.id, i));
                }
            }
            if own.is_some() && Item::new("Take out of its group").icon(Icon::Minus).show(ui).clicked() {
                *did = Some(Did::Leave(kind.id));
            }
            ui.separator();
            let at = order.open.iter().position(|id| id == kind.id).unwrap_or_default();
            // Ctrl+W closes one file, not a module with files.
            let keys = if kind.files.is_none() { Fixed::Close.keys() } else { String::new() };
            if Item::new("Close").icon(Icon::Close).keys(keys).show(ui).clicked() {
                *did = Some(Did::Close(vec![kind.id.into()]));
            }
            let several = order.open.len() > 1;
            if Item::new("Close the others").on_if(several).why_off("No other module is open").show(ui).clicked() {
                *did = Some(Did::Close(order.open.iter().filter(|id| *id != kind.id).cloned().collect()));
            }
            let right = &order.open[(at + 1).min(order.open.len())..];
            if Item::new("Close those to the right").on_if(!right.is_empty()).why_off("It is the last one").show(ui).clicked() {
                *did = Some(Did::Close(right.to_vec()));
            }
        });
        resp
    }

    /// Draws the name of a group, with its menu.
    fn draw_group(&self, ui: &mut Ui, at: usize, did: &mut Option<Did>) -> Response {
        let group = &self.remembered.order.groups[at];
        let (words, colour) = (self.group_words(at), colour_of(group.colour));
        let spoken = if group.name.is_empty() { "Tab group".into() } else { format!("Tab group {}", group.name) };
        let resp = by_hand::area(ui, vec2(group_width(ui, &words), CONTROL), Sense::click(), &spoken);
        let p = ui.painter();
        p.rect_filled(resp.rect, ROUND, faded(colour, if resp.hovered() { 140 } else { 90 }));
        states::focus_ring(ui, &resp);
        p.text(resp.rect.center(), egui::Align2::CENTER_CENTER, words, font(), TEXT);
        let about = if group.folded { "Click to show its tabs" } else { "Click to fold its tabs away" };
        let resp = tip::titled(resp, &spoken, about);
        if resp.clicked() {
            *did = Some(Did::Fold(at));
        }
        menu::right_click_under(&resp, |ui| {
            if Item::new("Rename…").icon(Icon::Rename).show(ui).clicked() {
                *did = Some(Did::Rename(at));
            }
            Item::new("Colour").thing(Icon::Group, colour).sub(ui, |ui| {
                for (i, name) in COLOURS.iter().enumerate() {
                    let icon = if i == usize::from(group.colour) % COLOURS.len() { Icon::Check } else { Icon::Group };
                    if Item::new(*name).thing(icon, GROUPS[i]).show(ui).clicked() {
                        *did = Some(Did::Colour(at, i as u8));
                    }
                }
            });
            if Item::new("Ungroup").icon(Icon::Ungroup).show(ui).clicked() {
                *did = Some(Did::Ungroup(at));
            }
            ui.separator();
            if Item::new("Close its modules").icon(Icon::Close).show(ui).clicked() {
                *did = Some(Did::Close(self.open_in_group(at)));
            }
        });
        resp
    }

    /// The button for the tabs that have no room.
    fn draw_more(&self, ui: &mut Ui, hidden: Vec<Part>, did: &mut Option<Did>) {
        let mut kinds: Vec<&'static Kind> = Vec::new();
        for part in hidden {
            match part {
                Part::Tab(kind) => kinds.push(kind),
                Part::Group(group) if self.remembered.order.groups[group].folded => {
                    kinds.extend(self.open_in_group(group).iter().filter_map(|id| self.kind(id)));
                }
                Part::Group(_) => {}
            }
        }
        let more = Button::quiet(format!("+{}", kinds.len())).tip("The open modules that have no room here").width(MORE);
        more.menu(ui, |ui| {
            for kind in kinds {
                if Item::new(kind.name).thing(kind.icon, kind.colour).show(ui).clicked() {
                    *did = Some(Did::Show(kind.id));
                }
            }
        });
    }

    /// Does what the user did in the row.
    fn do_tab(&mut self, did: Did, ctx: &Context) {
        let order = &mut self.remembered.order;
        match did {
            Did::Show(kind) => _ = self.show_kind(kind, ctx),
            Did::Ask(request, kind) => {
                let about = self.open.front_of(kind).map(|opened| opened.id);
                self.run(request, ctx, about);
            }
            Did::Close(kinds) => {
                let ids = self.open.all().iter().filter(|opened| kinds.iter().any(|kind| kind == opened.kind.id)).map(|opened| opened.id);
                self.leave(Act::Close(ids.collect()), ctx);
            }
            Did::NewGroup(kind) => order.new_group(kind),
            Did::Join(kind, group) => order.join(kind, group),
            Did::Leave(kind) => order.leave(kind),
            Did::Fold(group) => order.groups[group].folded = !order.groups[group].folded,
            Did::Colour(group, colour) => order.groups[group].colour = colour,
            Did::Rename(group) => self.renaming = Some((group, order.groups[group].name.clone())),
            Did::Ungroup(group) => _ = order.groups.remove(group),
            Did::Move(kind, before) => order.move_before(kind, before),
        }
    }

    /// Asks for the name of a group.
    pub(crate) fn show_renaming(&mut self, ctx: &Context) {
        let Some((group, mut name)) = self.renaming.take() else { return };
        match dialog::ask_text(ctx, "Name the group", &mut name, "Art", "Rename") {
            Answer::Main => self.remembered.order.rename(group, &name),
            Answer::Waiting => self.renaming = Some((group, name)),
            _ => {}
        }
    }
}

/// The font on a group.
fn font() -> FontId {
    FontId::new(text::BODY, fonts::medium())
}

/// How wide a group with these words is. One without a name is a square of its colour.
fn group_width(ui: &Ui, text: &str) -> f32 {
    (words::width(ui.painter(), text, font()) + gap::M * 2.0).max(CONTROL)
}

/// The colour with this number.
fn colour_of(colour: u8) -> egui::Color32 {
    GROUPS[usize::from(colour) % GROUPS.len()]
}
