//! The cards of a graph and their sockets.
use super::view::{Did, Frame};
use super::{Card, Graph, HEAD, Link, NodeCanvas, ROUND, Socket, wire};
use egui::{Align2, Color32, CornerRadius, FontId, PointerButton, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use kiln_controls::menu::{self, Item};
use kiln_controls::text::one_line;
use kiln_controls::{by_hand, tip};
use kiln_look::Icon;
use kiln_look::colours::{ACCENT, BACKGROUND, SEPARATOR, TEXT, faded};
use kiln_look::fonts::medium;
use kiln_look::sizes::{BORDER, SELECTED_EDGE, gap, text};

/// How far outside its rectangle a card may draw: sockets, the mark of the node that runs.
const OUTSIDE: f32 = 40.0;
/// What catches the pointer around a socket, and how near a dropped wire has to be.
const GRAB: f32 = 18.0;
const NEAR: f32 = 12.0;
const SOCKET: f32 = 5.0;
/// A socket of a graph of what comes next: small beside the text of its card.
const SMALL_SOCKET: f32 = 3.5;
/// The coloured edge of a card that shows only its name.
const KIND_EDGE: f32 = 4.0;

/// A card with its place in the graph.
pub(super) struct Placed {
    pub id: u32,
    pub rect: Rect,
    card: Card,
    inputs: Vec<Socket>,
    outputs: Vec<Socket>,
}

impl Placed {
    /// Every card of a graph.
    pub fn all(g: &impl Graph) -> Vec<Placed> {
        let place = |id: u32| {
            let card = g.card(id)?;
            let rect = Rect::from_min_size(g.at(id), vec2(g.width(id), card.height));
            Some(Placed { id, rect, card, inputs: g.inputs(id), outputs: g.outputs(id) })
        };
        g.ids().into_iter().filter_map(place).collect()
    }
}

/// Where an output is, with its colour.
pub(super) fn output(cards: &[Placed], id: u32, port: usize) -> Option<(Pos2, Color32)> {
    let card = cards.iter().find(|c| c.id == id)?;
    card.outputs.iter().find(|s| s.port == port).map(|s| (card.rect.min + s.at, s.colour))
}

/// Where the output is that a wire is pulled out of.
pub(super) fn socket(cards: &[Placed], id: u32, port: usize) -> Option<Pos2> {
    output(cards, id, port).map(|s| s.0)
}

/// Where an input is.
pub(super) fn input(cards: &[Placed], id: u32, port: usize) -> Option<Pos2> {
    let card = cards.iter().find(|c| c.id == id)?;
    card.inputs.iter().find(|s| s.port == port).map(|s| card.rect.min + s.at)
}

/// What the pointer is on, and what the cards were asked for.
#[derive(Default)]
pub(super) struct Ends {
    pub on_card: Option<u32>,
    pub on_socket: bool,
    /// The input that a dropped wire goes into.
    pub on_input: Option<(u32, usize)>,
    /// Cards to delete.
    pub gone: Vec<u32>,
    /// The selected cards become a group.
    pub group: bool,
}

impl NodeCanvas {
    /// Draws the cards that are in view, and says how many those are.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show_cards(
        &mut self,
        ui: &mut Ui,
        g: &mut impl Graph,
        frame: &Frame,
        cards: &[Placed],
        links: &[Link],
        ends: &mut Ends,
        did: &mut Did,
    ) -> usize {
        let mut drawn = 0;
        for placed in cards {
            let id = frame.id.with(("node", placed.id));
            // Out of view, but for the one a drag has carried there.
            if !frame.seen.expand(OUTSIDE).intersects(placed.rect) && !ui.ctx().is_being_dragged(id) {
                continue;
            }
            drawn += 1;
            let picked = self.picked.contains(&placed.id);
            let ground = g.ground(placed.id);
            draw_ground(ui, placed.rect, ground, picked);
            if frame.names {
                draw_name(ui, frame, placed);
            } else {
                let head = Rect::from_min_size(placed.rect.min, vec2(placed.rect.width(), HEAD));
                g.head(ui, placed.id, head, &placed.card);
            }
            // Before the body, so its fields take the pointer first.
            let hit = by_hand::at_chosen(ui, placed.rect, id, Role::Button, &placed.card.title, picked);
            self.use_card(ui, g, frame, placed, hit, ends, did);
            self.show_sockets(ui, g, frame, placed, links, (picked, ground), ends, did);
            if !frame.names && ui.push_id(id, |ui| g.body(ui, placed.id, placed.rect)).inner {
                did.what = Some("Change node");
            }
        }
        if let Some(playing) = g.playing().and_then(|id| cards.iter().find(|c| c.id == id)) {
            draw_playing(ui, playing.rect, if frame.names { frame.points(1.0) } else { 1.0 });
        }
        drawn
    }

    /// Selecting, dragging, opening, and the menu of a card.
    #[allow(clippy::too_many_arguments)]
    fn use_card(&mut self, ui: &Ui, g: &mut impl Graph, frame: &Frame, placed: &Placed, hit: Response, ends: &mut Ends, did: &mut Did) {
        let id = placed.id;
        let on_head = frame.pointer.is_some_and(|p| p.y < placed.rect.top() + HEAD);
        let hit = if on_head && !placed.card.tip.is_empty() { tip::titled(hit, &placed.card.title, placed.card.tip) } else { hit };
        if frame.pointer.is_some_and(|p| placed.rect.contains(p)) {
            ends.on_card = Some(id);
        }
        if hit.clicked() {
            self.pick(id, ui.input(|i| i.modifiers.command || i.modifiers.shift));
        } else if (hit.drag_started_by(PointerButton::Primary) || hit.secondary_clicked()) && !self.picked.contains(&id) {
            self.pick(id, false);
        }
        if hit.double_clicked()
            && let Some(p) = frame.pointer
        {
            g.opened(id, p - placed.rect.min);
        }
        if hit.dragged_by(PointerButton::Primary) {
            let by = crate::hand::drag_step(&hit);
            if by != egui::Vec2::ZERO {
                g.shift(&self.with_picked(id), by);
                did.what = Some("Move nodes");
            }
        }
        menu::right_click(&hit, |ui| {
            let about = self.with_picked(id);
            if g.menu(ui, &about) {
                did.what = Some("Change node");
            }
            if Item::new("Group").icon(Icon::Group).keys("Ctrl+G").tip("A frame around the selected nodes").show(ui).clicked() {
                ends.group = true;
            }
            let delete = Item::new("Delete").icon(Icon::Delete).keys("Del").removes();
            if delete.on_if(placed.card.removable).why_off(g.why_kept()).show(ui).clicked() {
                ends.gone.extend(about);
            }
        });
    }

    /// Draws the sockets of a card and pulls wires out of them.
    #[allow(clippy::too_many_arguments)]
    fn show_sockets(
        &mut self,
        ui: &Ui,
        g: &mut impl Graph,
        frame: &Frame,
        placed: &Placed,
        links: &[Link],
        (picked, ground): (bool, Color32),
        ends: &mut Ends,
        did: &mut Did,
    ) {
        let (id, title, flow) = (placed.id, &placed.card.title, frame.habits.flow);
        let is_near = |at: Pos2| frame.pointer.is_some_and(|p| p.distance(at) < NEAR * frame.ease);
        let grab = |at: Pos2| wire::around(at, GRAB * frame.ease);
        for s in &placed.outputs {
            let at = placed.rect.min + s.at;
            ends.on_socket |= is_near(at);
            let name = format!("Output {} of {title}", s.port + 1);
            let hit = by_hand::at(ui, grab(at), frame.id.with(("output", id, s.port)), Sense::click_and_drag(), &name);
            if hit.drag_started_by(PointerButton::Primary) {
                self.pulling = Some((id, s.port));
            }
            let mine = || links.iter().filter(|l| (l.from, l.out) == (id, s.port));
            if flow {
                let ink = if picked { ACCENT } else { s.colour };
                draw_small_socket(ui, at, ink, mine().next().is_some(), ground, hit.hovered());
                if hit.secondary_clicked() {
                    mine().for_each(|l| g.cut(*l));
                    did.what = mine().next().map(|_| "Unplug").or(did.what);
                }
                hit.on_hover_text("Drag to connect it. Right-click to unplug");
            } else {
                ui.painter().circle(at, SOCKET, s.colour, Stroke::new(SELECTED_EDGE, BACKGROUND));
                hit.on_hover_text("Drag to connect it");
            }
        }
        for s in &placed.inputs {
            let at = placed.rect.min + s.at;
            if is_near(at) {
                ends.on_socket = true;
                ends.on_input = Some((id, s.port));
            }
            let name = format!("Input {} of {title}", s.port + 1);
            let hit = by_hand::at(ui, grab(at), frame.id.with(("input", id, s.port)), Sense::click_and_drag(), &name);
            if flow {
                let mine = || links.iter().filter(|l| (l.to, l.input) == (id, s.port));
                draw_small_socket(ui, at, s.colour, mine().next().is_some(), ground, false);
                if hit.secondary_clicked() {
                    mine().for_each(|l| g.cut(*l));
                    did.what = mine().next().map(|_| "Unplug").or(did.what);
                }
                hit.on_hover_text("Right-click to unplug");
                continue;
            }
            ui.painter().circle(at, SOCKET, if s.source.is_some() { s.colour } else { ground }, Stroke::new(SELECTED_EDGE, s.colour));
            // A click unplugs. A drag unplugs and carries the wire on.
            let carries = hit.drag_started_by(PointerButton::Primary);
            if let Some(from) = s.source
                && (hit.clicked() || carries)
            {
                g.disconnect(id, s.port);
                did.what = Some("Unplug");
                self.pulling = carries.then_some(from).or(self.pulling);
            }
            hit.on_hover_text(if s.source.is_some() { "Click to unplug, or drag the wire elsewhere" } else { "Drop a wire here" });
        }
    }
}

fn draw_ground(ui: &Ui, card: Rect, ground: Color32, picked: bool) {
    let edge = if picked { Stroke::new(SELECTED_EDGE, ACCENT) } else { Stroke::new(BORDER, SEPARATOR) };
    ui.painter().rect(card, ROUND, ground, edge, StrokeKind::Outside);
}

/// A card that is too small to read: its name in a size that can be, and its kind by colour.
fn draw_name(ui: &Ui, frame: &Frame, placed: &Placed) {
    let edge = Rect::from_min_size(placed.rect.min, vec2(frame.points(KIND_EDGE), placed.rect.height())).intersect(placed.rect);
    ui.painter().rect_filled(edge, CornerRadius { nw: ROUND, sw: ROUND, ne: 0, se: 0 }, placed.card.tint);
    let font = FontId::new(frame.points(text::SMALL), medium());
    let room = placed.rect.width() - 2.0 * frame.points(KIND_EDGE + gap::XS);
    let name = one_line(ui.painter(), &placed.card.title, font, TEXT, room);
    ui.painter().galley(Align2::CENTER_CENTER.anchor_size(placed.rect.center(), name.size()).min, name, TEXT);
}

/// A socket of a graph of what comes next, filled when something is plugged in.
fn draw_small_socket(ui: &Ui, at: Pos2, ink: Color32, plugged: bool, ground: Color32, hovered: bool) {
    if hovered {
        ui.painter().circle_filled(at, GRAB / 2.0, faded(ACCENT, 110));
    }
    ui.painter().circle(at, SMALL_SOCKET, if plugged { ink } else { ground }, Stroke::new(1.5, ink));
}

/// Marks the node that runs now. `grow` keeps the word readable where the graph is zoomed out.
fn draw_playing(ui: &Ui, card: Rect, grow: f32) {
    let p = ui.painter();
    p.rect_stroke(card.expand(gap::S), CornerRadius::same(ROUND + 2), Stroke::new(3.0 * grow, ACCENT), StrokeKind::Outside);
    let word = p.layout_no_wrap("Playing".into(), FontId::proportional(text::BODY * grow), BACKGROUND);
    let size = word.size() + vec2(2.0 * gap::M, gap::S) * grow;
    let tag = Rect::from_min_size(pos2(card.left() - gap::S, card.top() - size.y - gap::M * grow), size);
    p.rect_filled(tag, f32::from(ROUND) * grow, ACCENT);
    p.galley(tag.center() - word.size() / 2.0, word, BACKGROUND);
}
