//! The one node canvas. A graph implements [`Nodes`]; cards, sockets, wires, pan and zoom, selection, groups,
//! the Add card and the right-click menu are the same in every graph.

use super::{Layout, Picks, Wire, draw_frames, draw_wires, interact, link_key};
use egui::{Align2, Color32, FontId, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

pub const WIDTH: f32 = 200.0;
pub const HEAD: f32 = 28.0;
pub const ROW: f32 = 24.0;

pub struct Card {
    pub title: String,
    pub tip: &'static str,
    /// The colour of the node's kind: a small mark in its header.
    pub tint: Color32,
    pub height: f32,
    pub removable: bool,
}

pub struct Socket {
    /// Which input or output of its node.
    pub port: usize,
    /// Where it sits, from the node's top left corner.
    pub at: Vec2,
    pub colour: Color32,
    /// For an input: the node and output wired into it.
    pub source: Option<(u32, usize)>,
}

/// One line of the Add card.
pub struct Choice {
    pub group: &'static str,
    pub title: &'static str,
    pub tip: &'static str,
    pub colour: Color32,
}

pub trait Nodes {
    fn ids(&self) -> Vec<u32>;
    fn at(&self, id: u32) -> Pos2;
    fn move_by(&mut self, id: u32, by: Vec2);
    fn card(&self, id: u32) -> Option<Card>;
    fn inputs(&self, id: u32) -> Vec<Socket>;
    fn outputs(&self, id: u32) -> Vec<Socket>;
    fn connect(&mut self, from: u32, out: usize, to: u32, input: usize) -> Result<(), String>;
    fn disconnect(&mut self, to: u32, input: usize);
    fn remove(&mut self, id: u32);
    /// The rows under the header, drawn inside `card`. True when a value changed.
    fn body(&mut self, ui: &mut Ui, id: u32, card: Rect) -> bool;
    fn choices(&self) -> Vec<Choice>;
    /// Adds the node of `choices()[choice]` with its top left at `at`.
    fn add(&mut self, choice: usize, at: Pos2) -> Option<u32>;
    fn layout(&self) -> &Layout;
    fn layout_mut(&mut self) -> &mut Layout;
}

pub struct View {
    /// The part of the graph on screen; empty until the graph is first shown.
    scene: Rect,
    /// The canvas size at the last frame, so resizing a window shows more of the graph instead of scaling it.
    size: Vec2,
    added: u32,
    fit_all: bool,
    pulling: Option<(u32, usize)>,
    /// Where the Add card is (on screen), and where its node goes (in the graph).
    adding: Option<(Pos2, Pos2)>,
    add_asked: Option<Pos2>,
    search: String,
    pub picks: Picks,
}

impl Default for View {
    fn default() -> Self {
        Self {
            scene: Rect::ZERO,
            size: Vec2::ZERO,
            added: 0,
            fit_all: false,
            pulling: None,
            adding: None,
            add_asked: None,
            search: String::new(),
            picks: Picks::default(),
        }
    }
}

impl View {
    /// Shows the whole graph at the next frame.
    pub fn fit(&mut self) {
        self.fit_all = true;
    }

    /// Opens the Add card at `screen`, for a button outside the canvas; the node goes to the middle of the view.
    pub fn open_add(&mut self, screen: Pos2) {
        self.add_asked = Some(screen);
    }
}

const MARGIN: f32 = 24.0;
const ZOOM: std::ops::RangeInclusive<f32> = 0.25..=1.5;

/// How large the graph is drawn when `scene` fills a canvas of `size`.
fn zoom(size: Vec2, scene: Rect) -> f32 {
    (size.x / scene.width()).min(size.y / scene.height()).clamp(*ZOOM.start(), *ZOOM.end())
}

/// A graph opens at full size, never zoomed out: node text gets too small to read. Fit may zoom out to show it all.
pub(crate) fn frame(bounds: Rect, area: Vec2, fit_all: bool) -> Rect {
    let wanted = bounds.expand(MARGIN);
    if wanted.width() <= area.x && wanted.height() <= area.y {
        Rect::from_center_size(wanted.center(), area)
    } else if fit_all {
        wanted
    } else {
        Rect::from_min_size(wanted.min, area)
    }
}

fn bounds<G: Nodes + ?Sized>(g: &G) -> Rect {
    let mut all = Rect::NOTHING;
    for id in g.ids() {
        if let Some(c) = g.card(id) {
            all = all.union(Rect::from_min_size(g.at(id), vec2(WIDTH, c.height)));
        }
    }
    if all.is_positive() { all } else { Rect::from_min_size(Pos2::ZERO, Vec2::ZERO) }
}

pub fn show<G: Nodes>(ui: &mut Ui, salt: impl std::hash::Hash + Copy + std::fmt::Debug, g: &mut G, view: &mut View) -> bool {
    let size = ui.available_size().max(vec2(320.0, 220.0));
    let area = Rect::from_min_size(ui.cursor().min, size);
    if !view.scene.is_positive() || view.fit_all {
        view.scene = frame(bounds(g), size, view.fit_all);
        view.fit_all = false;
    } else if view.size != size {
        view.scene = Rect::from_center_size(view.scene.center(), size / zoom(view.size, view.scene));
    }
    view.size = size;
    ui.painter().rect_filled(area, 4.0, crate::theme::BACKGROUND);
    let mut changed = false;
    let mut scene = view.scene;
    let shown = ui
        .scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::containers::Scene::new().zoom_range(ZOOM).max_inner_size(vec2(6000.0, 6000.0)).scroll_zooms(false).show(
                ui,
                &mut scene,
                |ui| changed = contents(ui, salt, g, view),
            )
        })
        .inner;
    view.scene = scene;
    let back = shown.response;
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let over = back.contains_pointer() || ui.rect_contains_pointer(area);
    let shift_a = over && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.modifiers.shift && i.key_pressed(egui::Key::A));
    if back.clicked() {
        view.picks.set.clear();
    }
    let scale = zoom(area.size(), view.scene);
    let world = |p: Pos2| view.scene.center() + (p - area.center()) / scale;
    if (back.secondary_clicked() || shift_a)
        && let Some(p) = pointer
    {
        view.adding = Some((p, world(p)));
        view.search.clear();
    }
    if let Some(p) = view.add_asked.take() {
        // Stepped, so nodes added one after another do not hide each other.
        let step = (view.added % 5) as f32 * 14.0;
        view.added = view.added.wrapping_add(1);
        view.adding = Some((p, view.scene.center() - vec2(WIDTH / 2.0 - step, 40.0 - step)));
        view.search.clear();
    }
    changed | add_card(ui.ctx(), Id::unique((salt, "add_node")), g, view)
}

fn add_card<G: Nodes>(ctx: &egui::Context, id: Id, g: &mut G, view: &mut View) -> bool {
    let Some((screen, world)) = view.adding else { return false };
    let choices = g.choices();
    let mut add = None;
    let rect = crate::ui::menu::at_point(ctx, id, screen, "Add a node", |ui| {
        ui.set_width(220.0);
        ui.add(crate::theme::kit::TextEdit::search(&mut view.search, "Search").desired_width(f32::INFINITY)).request_focus();
        let q = view.search.to_lowercase();
        let found: Vec<usize> = (0..choices.len()).filter(|&k| choices[k].title.to_lowercase().contains(&q)).collect();
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            let mut group = "";
            for &k in &found {
                let c = &choices[k];
                if c.group != group {
                    group = c.group;
                    crate::theme::section(ui, group);
                }
                if add_item(ui, c.title, c.tip, c.colour).clicked() {
                    add = Some(k);
                }
            }
        });
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            add = found.first().copied();
        }
    });
    let outside = ctx.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| !rect.expand(6.0).contains(p)));
    let made = add.and_then(|k| g.add(k, world));
    if made.is_some() || outside || crate::theme::esc_pressed(ctx) {
        view.adding = None;
    }
    if let Some(id) = made {
        view.picks.set = [id].into();
    }
    made.is_some()
}

fn add_item(ui: &mut Ui, title: &str, tip: &str, colour: Color32) -> egui::Response {
    let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), ROW), Sense::click(), title);
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip) };
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(r, 6.0, crate::theme::DOCK);
    }
    p.circle_filled(pos2(r.left() + 9.0, r.center().y), 4.0, colour);
    p.text(
        pos2(r.left() + 20.0, r.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(crate::theme::text::BODY),
        crate::theme::TEXT,
    );
    resp
}

fn contents<G: Nodes>(ui: &mut Ui, salt: impl std::hash::Hash + Copy + std::fmt::Debug, g: &mut G, view: &mut View) -> bool {
    let mut changed = false;
    let area = ui.clip_rect();
    grid(ui, area);
    let pointer = ui.ctx().layer_transform_from_global(ui.layer_id()).and_then(|t| ui.input(|i| i.pointer.latest_pos()).map(|p| t * p));
    let ids = g.ids();
    let cards: Vec<(u32, Card)> = ids.iter().filter_map(|&id| g.card(id).map(|c| (id, c))).collect();
    let rects: Vec<(u32, Rect)> = cards.iter().map(|(id, c)| (*id, Rect::from_min_size(g.at(*id), vec2(WIDTH, c.height)))).collect();
    let outputs: Vec<(u32, Socket)> = cards.iter().flat_map(|(id, _)| g.outputs(*id).into_iter().map(|s| (*id, s))).collect();
    let out_pos =
        |g: &G, id: u32, port: usize| outputs.iter().find(|(n, s)| *n == id && s.port == port).map(|(_, s)| (g.at(id) + s.at, s.colour));
    let mut wires: Vec<Wire> = vec![];
    for (id, _) in &cards {
        for s in g.inputs(*id) {
            if let Some((from, out)) = s.source
                && let Some((a, colour)) = out_pos(g, from, out)
            {
                wires.push(Wire { key: link_key(from, out, *id, s.port), a, b: g.at(*id) + s.at, stroke: Stroke::new(2.0, colour) });
            }
        }
    }
    let rect_of = |id: u32| rects.iter().find(|r| r.0 == id).map(|r| r.1);
    draw_frames(ui, g.layout(), &rect_of);
    draw_wires(ui, g.layout(), &wires);
    if let (Some((from, out)), Some(p)) = (view.pulling, pointer)
        && let Some((a, _)) = out_pos(g, from, out)
    {
        let pull = [Wire { key: String::new(), a, b: p, stroke: Stroke::new(2.0, crate::theme::ACCENT) }];
        draw_wires(ui, &Layout::default(), &pull);
    }
    let mut gone = vec![];
    let mut group = false;
    let mut start = None;
    let mut unplug = None;
    let mut drop_on = None;
    let grab = |p: Pos2| Rect::from_center_size(p, vec2(18.0, 18.0));
    for ((id, card), (_, frame)) in cards.iter().zip(&rects) {
        let (id, frame) = (*id, *frame);
        let picked = view.picks.set.contains(&id);
        ui.painter().rect_filled(frame, 8.0, crate::theme::DOCK);
        ui.painter().rect_stroke(
            frame,
            8.0,
            Stroke::new(if picked { 2.0 } else { 1.0 }, if picked { crate::theme::ACCENT } else { crate::theme::SEPARATOR }),
            StrokeKind::Outside,
        );
        let head = Rect::from_min_size(frame.min, vec2(WIDTH, HEAD));
        ui.painter().rect_filled(Rect::from_center_size(head.left_center() + vec2(13.0, 0.0), vec2(9.0, 9.0)), 2.0, card.tint);
        ui.painter().with_clip_rect(head.shrink2(vec2(6.0, 0.0)).intersect(area)).text(
            head.left_center() + vec2(24.0, 0.0),
            Align2::LEFT_CENTER,
            &card.title,
            FontId::proportional(crate::theme::text::BODY),
            crate::theme::TEXT,
        );
        // Before the body, so its fields take the pointer first.
        let mut hit = ui.interact(frame, Id::unique((salt, "node", id)), Sense::click_and_drag());
        if !card.tip.is_empty() && pointer.is_some_and(|p| head.contains(p)) {
            hit = hit.on_hover_text(card.tip);
        }
        if hit.clicked() || hit.drag_started() || hit.secondary_clicked() {
            view.picks.click(id, ui.input(|i| i.modifiers.command));
        }
        if hit.dragged_by(egui::PointerButton::Primary) && !ui.input(|i| i.modifiers.shift) {
            let by = hit.drag_delta();
            for m in view.picks.moving(id) {
                g.move_by(m, by);
                changed |= by != Vec2::ZERO;
            }
        }
        crate::ui::menu::right_click(&hit, |ui| {
            if crate::ui::menu::item(ui, "group", "Group").on_hover_text("Frame the selected nodes (Ctrl+G)").clicked() {
                group = true;
                ui.close();
            }
            if crate::ui::menu::item_if(ui, card.removable, "delete", "Delete").on_disabled_hover_text("The result stays").clicked() {
                gone.extend(view.picks.moving(id));
                ui.close();
            }
        });
        for s in g.outputs(id) {
            let p = frame.min + s.at;
            ui.painter().circle(p, 5.5, s.colour, Stroke::new(2.0, crate::theme::BACKGROUND));
            if ui.interact(grab(p), Id::unique((salt, "out", id, s.port)), Sense::drag()).drag_started() {
                start = Some((id, s.port));
            }
        }
        for s in g.inputs(id) {
            let p = frame.min + s.at;
            let fill = if s.source.is_some() { s.colour } else { crate::theme::DOCK };
            ui.painter().circle(p, 5.0, fill, Stroke::new(2.0, s.colour));
            // A click unplugs; a drag unplugs and carries the wire on.
            let socket = ui.interact(grab(p), Id::unique((salt, "in", id, s.port)), Sense::click_and_drag());
            if let Some(from) = s.source
                && (socket.clicked() || socket.drag_started())
            {
                unplug = Some((id, s.port));
                if socket.drag_started() {
                    start = Some(from);
                }
            }
            if pointer.is_some_and(|at| at.distance(p) < 12.0) {
                drop_on = Some((id, s.port));
            }
        }
        changed |= ui.push_id((salt, "body", id), |ui| g.body(ui, id, frame)).inner;
    }
    if let Some((to, input)) = unplug {
        g.disconnect(to, input);
        changed = true;
    }
    if start.is_some() {
        view.pulling = start;
    }
    if let Some((from, out)) = view.pulling {
        if ui.input(|i| i.pointer.any_released()) {
            if let Some((to, input)) = drop_on {
                match g.connect(from, out, to, input) {
                    Ok(()) => changed = true,
                    Err(why) => crate::modules::notify(crate::modules::Level::Warn, why),
                }
            }
            view.pulling = None;
        }
        ui.ctx().request_repaint();
    }
    let mut layout = g.layout().clone();
    let kit = interact(ui, salt, area, pointer, &mut layout, &mut view.picks, &wires, &rects);
    for (id, by) in kit.moves {
        g.move_by(id, by);
        changed = true;
    }
    changed |= kit.changed;
    if group && let Some(k) = layout.group(&view.picks.set) {
        view.picks.rename(k, &layout);
        changed = true;
    }
    if changed {
        *g.layout_mut() = layout;
    }
    let delete = ui.rect_contains_pointer(area)
        && !ui.ctx().egui_wants_keyboard_input()
        && ui.input(|i| [egui::Key::Delete, egui::Key::Backspace, egui::Key::X].iter().any(|k| i.key_pressed(*k)));
    if delete {
        gone.extend(view.picks.set.iter().copied());
    }
    for id in gone {
        if g.card(id).is_some_and(|c| c.removable) {
            g.remove(id);
            view.picks.set.remove(&id);
            changed = true;
        }
    }
    let live: std::collections::BTreeSet<String> = g
        .ids()
        .iter()
        .flat_map(|&to| g.inputs(to).into_iter().filter_map(move |s| s.source.map(|(from, out)| link_key(from, out, to, s.port))))
        .collect();
    if g.layout().bends.keys().any(|k| !live.contains(k)) {
        g.layout_mut().keep_links(&live);
    }
    changed
}

fn grid(ui: &Ui, area: Rect) {
    let step = 32.0;
    let line = Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 8));
    let mut x = (area.left() / step).ceil() * step;
    while x < area.right() {
        ui.painter().line_segment([pos2(x, area.top()), pos2(x, area.bottom())], line);
        x += step;
    }
    let mut y = (area.top() / step).ceil() * step;
    while y < area.bottom() {
        ui.painter().line_segment([pos2(area.left(), y), pos2(area.right(), y)], line);
        y += step;
    }
}
