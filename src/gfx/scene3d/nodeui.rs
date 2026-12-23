use super::graph::{Book, Edit, Graph, Link, Ty};
use crate::ui::nodekit::{self, Picks, Wire};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

pub const WIDTH: f32 = 196.0;
const HEAD: f32 = 24.0;
const ROW: f32 = 22.0;

#[derive(Default)]
pub struct View {
    pub pan: egui::Vec2,
    pub picked: Option<u32>,
    pulling: Option<(u32, usize)>,
    moving: Option<(u32, egui::Vec2)>,
    adding: Option<Pos2>,
    search: String,
    pub framed: bool,
    picks: Picks,
}

pub fn socket_colour(t: Ty) -> Color32 {
    use crate::theme::Port;
    match t {
        Ty::Number => Port::Number,
        Ty::Vector => Port::Vector,
        Ty::Colour => Port::Colour,
        Ty::Shape => Port::Shape,
    }
    .colour()
}

fn rows(graph: &Graph, book: &Book, id: u32) -> usize {
    let Some(def) = graph.node(id).and_then(|n| book.def(&n.key)) else { return 0 };
    def.outputs.len()
        + def
            .inputs
            .iter()
            .enumerate()
            .map(|(i, p)| 1 + (matches!(p.edit, Edit::Point) && graph.source(id, i).is_none()) as usize)
            .sum::<usize>()
}
pub fn height(graph: &Graph, book: &Book, id: u32) -> f32 {
    HEAD + rows(graph, book, id) as f32 * ROW + 6.0
}
fn input_row(graph: &Graph, book: &Book, id: u32, input: usize) -> usize {
    let Some(def) = graph.node(id).and_then(|n| book.def(&n.key)) else { return 0 };
    def.outputs.len()
        + def
            .inputs
            .iter()
            .take(input)
            .enumerate()
            .map(|(i, p)| 1 + (matches!(p.edit, Edit::Point) && graph.source(id, i).is_none()) as usize)
            .sum::<usize>()
}
fn socket_in(graph: &Graph, book: &Book, origin: egui::Vec2, id: u32, input: usize) -> Pos2 {
    let n = graph.node(id).map_or([0.0; 2], |n| n.at);
    pos2(n[0], n[1] + HEAD + (input_row(graph, book, id, input) as f32 + 0.5) * ROW) + origin
}
fn socket_out(graph: &Graph, origin: egui::Vec2, id: u32, out: usize) -> Pos2 {
    let n = graph.node(id).map_or([0.0; 2], |n| n.at);
    pos2(n[0] + WIDTH, n[1] + HEAD + (out as f32 + 0.5) * ROW) + origin
}

fn curve(painter: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    let reach = ((b.x - a.x).abs() * 0.5).max(40.0);
    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
        [a, a + vec2(reach, 0.0), b - vec2(reach, 0.0), b],
        false,
        Color32::TRANSPARENT,
        stroke,
    ));
}

pub fn show(ui: &mut egui::Ui, graph: &mut Graph, book: &Book, view: &mut View, pictures: &[(u32, String)]) -> bool {
    let mut changed = false;
    let size = ui.available_size().max(vec2(320.0, 220.0));
    let (area, back) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(area);
    painter.rect_filled(area, 4.0, crate::theme::BACKGROUND);
    if !view.framed && !graph.nodes.is_empty() {
        view.framed = true;
        let lo = graph.nodes.iter().fold([f32::MAX; 2], |a, n| [a[0].min(n.at[0]), a[1].min(n.at[1])]);
        view.pan = vec2(24.0 - lo[0], 24.0 - lo[1]);
    }
    if back.dragged() && view.moving.is_none() && view.pulling.is_none() && !view.picks.busy() && !ui.input(|i| i.modifiers.shift) {
        view.pan += back.drag_delta();
    }
    if back.hovered() {
        view.pan += ui.input(|i| i.smooth_scroll_delta);
    }
    let origin = area.min.to_vec2() + view.pan;
    let step = 32.0;
    let mut x = area.left() + view.pan.x.rem_euclid(step);
    while x < area.right() {
        painter.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 8)));
        x += step;
    }
    let mut y = area.top() + view.pan.y.rem_euclid(step);
    while y < area.bottom() {
        painter.line_segment([pos2(area.left(), y), pos2(area.right(), y)], Stroke::new(1.0, crate::theme::a(crate::theme::TEXT, 8)));
        y += step;
    }
    let to_screen = |p: Pos2| p + origin;
    let to_world = |p: Pos2| p - origin;
    let rects: Vec<(u32, Rect)> =
        graph.nodes.iter().map(|n| (n.id, Rect::from_min_size(pos2(n.at[0], n.at[1]), vec2(WIDTH, height(graph, book, n.id))))).collect();
    let rect_of = |id: u32| rects.iter().find(|r| r.0 == id).map(|r| r.1);
    let wires: Vec<Wire> = graph
        .links
        .iter()
        .filter_map(|l| {
            let t = graph.node(l.from).and_then(|n| book.def(&n.key)).and_then(|d| d.outputs.get(l.out)).map(|o| o.1)?;
            Some(Wire {
                key: nodekit::link_key(l.from, l.out, l.to, l.input),
                a: socket_out(graph, origin, l.from, l.out) - origin.to_pos2().to_vec2(),
                b: socket_in(graph, book, origin, l.to, l.input) - origin.to_pos2().to_vec2(),
                stroke: Stroke::new(2.0, socket_colour(t)),
            })
        })
        .collect();
    {
        let clip = ui.new_child(egui::UiBuilder::new().max_rect(area));
        let mut clip = clip;
        clip.set_clip_rect(area);
        nodekit::draw_frames(&clip, &graph.layout, &rect_of, &to_screen);
        nodekit::draw_wires(&clip, &graph.layout, &wires, &to_screen);
    }
    let pointer = ui.input(|i| i.pointer.latest_pos());
    let released = ui.input(|i| i.pointer.primary_released());
    let mut drop_on: Option<(u32, usize)> = None;
    let mut remove = None;
    let mut start_pull = None;
    let mut unplug = None;
    let ids: Vec<u32> = graph.nodes.iter().map(|n| n.id).collect();
    for id in ids {
        let Some(node) = graph.node(id).cloned() else { continue };
        let Some(def) = book.def(&node.key) else { continue };
        let at = pos2(node.at[0], node.at[1]) + origin;
        let frame = Rect::from_min_size(at, vec2(WIDTH, height(graph, book, id)));
        if !area.intersects(frame) {
            continue;
        }
        painter.rect_filled(frame, 6.0, crate::theme::DOCK);
        let head = Rect::from_min_size(at, vec2(WIDTH, HEAD));
        painter.rect_filled(head, 6.0, crate::theme::SEPARATOR);
        painter.rect_stroke(
            frame,
            6.0,
            Stroke::new(
                if view.picked == Some(id) || view.picks.set.contains(&id) { 2.0 } else { 1.0 },
                if view.picked == Some(id) || view.picks.set.contains(&id) { crate::theme::ACCENT } else { crate::theme::SEPARATOR },
            ),
            StrokeKind::Outside,
        );
        painter.text(
            head.left_center() + vec2(8.0, 0.0),
            Align2::LEFT_CENTER,
            def.title,
            FontId::proportional(crate::theme::text::BODY),
            crate::theme::TEXT,
        );
        let grip = ui.interact(head.intersect(area), ui.scope_id().with(("node_head", id)), Sense::click_and_drag()).on_hover_text(def.tip);
        if grip.clicked() || grip.drag_started() {
            view.picked = Some(id);
            view.picks.click(id, ui.input(|i| i.modifiers.command));
        }
        if grip.drag_started() {
            if let Some(p) = pointer {
                view.moving = Some((id, at - p));
            }
        }
        if node.key != book.output {
            grip.context_menu(|ui| {
                if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete node").color(crate::theme::DANGER)).clicked() {
                    remove = Some(id);
                    ui.close();
                }
            });
        }
        for (k, (name, ty)) in def.outputs.iter().enumerate() {
            let socket = socket_out(graph, origin, id, k);
            painter.text(
                socket - vec2(10.0, 0.0),
                Align2::RIGHT_CENTER,
                *name,
                FontId::proportional(crate::theme::text::SMALL),
                crate::theme::TEXT_SECONDARY,
            );
            painter.circle_filled(socket, 5.0, socket_colour(*ty));
            let hit = ui.interact(
                Rect::from_center_size(socket, vec2(16.0, 16.0)).intersect(area),
                ui.scope_id().with(("node_out", id, k)),
                Sense::drag(),
            );
            if hit.drag_started() {
                start_pull = Some((id, k));
            }
        }
        for (i, port) in def.inputs.iter().enumerate() {
            let socket = socket_in(graph, book, origin, id, i);
            let wired = graph.source(id, i).is_some();
            if !matches!(port.edit, Edit::Pick(_) | Edit::Switch | Edit::Picture) {
                painter.circle_filled(socket, 5.0, socket_colour(port.ty));
                let hit = ui.interact(
                    Rect::from_center_size(socket, vec2(16.0, 16.0)).intersect(area),
                    ui.scope_id().with(("node_in", id, i)),
                    Sense::click_and_drag(),
                );
                if hit.drag_started() {
                    if let Some(l) = graph.source(id, i) {
                        unplug = Some((id, i));
                        start_pull = Some((l.from, l.out));
                    }
                }
                if pointer.is_some_and(|p| p.distance(socket) < 11.0) {
                    drop_on = Some((id, i));
                }
            }
            let row = Rect::from_min_size(pos2(at.x + 10.0, socket.y - ROW * 0.5), vec2(WIDTH - 18.0, ROW));
            if !area.contains_rect(row) {
                continue;
            }
            let mut value = graph.value(&node, book, i);
            let before = value;
            if wired || matches!(port.edit, Edit::Wire) {
                painter.text(
                    row.left_center(),
                    Align2::LEFT_CENTER,
                    port.name,
                    FontId::proportional(crate::theme::text::SMALL),
                    crate::theme::TEXT_SECONDARY,
                );
                continue;
            }
            let name = Rect::from_min_size(row.min, vec2(84.0, ROW));
            let field = Rect::from_min_max(pos2(name.right() + 2.0, row.top() + 2.0), pos2(row.right(), row.bottom() - 2.0));
            painter.with_clip_rect(name.intersect(area)).text(
                name.left_center(),
                Align2::LEFT_CENTER,
                port.name,
                FontId::proportional(crate::theme::text::SMALL),
                crate::theme::TEXT_SECONDARY,
            );
            ui.push_id(("node_value", id, i), |ui| match port.edit {
                Edit::Slide { min, max, speed } => {
                    let mut v = value[0];
                    if ui.put(field, crate::theme::kit::DragValue::new(&mut v).range(min..=max).speed(speed).max_decimals(3)).changed() {
                        value = [v; 3];
                    }
                }
                Edit::Whole { min, max } => {
                    let mut v = value[0].round() as i32;
                    if ui.put(field, crate::theme::kit::DragValue::new(&mut v).range(min..=max).speed(0.1)).changed() {
                        value = [v as f32; 3];
                    }
                }
                Edit::Switch => {
                    let mut on = value[0] > 0.5;
                    if ui.put(field, crate::theme::kit::Checkbox::new(&mut on, "")).changed() {
                        value = [if on { 1.0 } else { 0.0 }; 3];
                    }
                }
                Edit::Pick(of) => {
                    let at = (value[0].round() as usize).min(of.len() - 1);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
                        crate::theme::kit::ComboBox::from_id_salt("pick").selected_text(of[at]).width(field.width() - 8.0).show_ui(
                            ui,
                            |ui| {
                                for (k, n) in of.iter().enumerate() {
                                    if crate::theme::kit::selectable_label(ui, k == at, *n).clicked() {
                                        value = [k as f32; 3];
                                    }
                                }
                            },
                        );
                    });
                }
                Edit::Paint => {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
                        let _ = crate::theme::kit::color_edit_button_rgb(ui, &mut value);
                    });
                }
                Edit::Picture => {
                    let now = pictures.iter().find(|p| p.0 as f32 == value[0]).map_or("None", |p| p.1.as_str());
                    ui.scope_builder(egui::UiBuilder::new().max_rect(field), |ui| {
                        crate::theme::kit::ComboBox::from_id_salt("picture").selected_text(now).width(field.width() - 8.0).show_ui(
                            ui,
                            |ui| {
                                if crate::theme::kit::selectable_label(ui, value[0] == 0.0, "None").clicked() {
                                    value = [0.0; 3];
                                }
                                for (pid, n) in pictures {
                                    if crate::theme::kit::selectable_label(ui, *pid as f32 == value[0], n).clicked() {
                                        value = [*pid as f32; 3];
                                    }
                                }
                            },
                        );
                    });
                }
                Edit::Point => {
                    let below = Rect::from_min_size(pos2(at.x + 8.0, row.bottom()), vec2(WIDTH - 16.0, ROW - 4.0));
                    let third = below.width() / 3.0;
                    for k in 0..3 {
                        let cell =
                            Rect::from_min_size(pos2(below.left() + third * k as f32, below.top()), vec2(third - 3.0, below.height()));
                        if area.contains_rect(cell) {
                            ui.put(cell, crate::theme::kit::DragValue::new(&mut value[k]).speed(0.01).max_decimals(2));
                        }
                    }
                }
                Edit::Wire => {}
            });
            if value != before {
                if let Some(n) = graph.nodes.iter_mut().find(|n| n.id == id) {
                    if n.values.len() <= i {
                        n.values.resize(i + 1, [0.0; 3]);
                    }
                    n.values[i] = value;
                    changed = true;
                }
            }
        }
    }
    if let Some((to, input)) = unplug {
        graph.links.retain(|l| !(l.to == to && l.input == input));
        changed = true;
    }
    if let Some(p) = start_pull {
        view.pulling = Some(p);
    }
    if let Some((id, grab)) = view.moving {
        if let Some(p) = pointer
            && let Some(old) = graph.node(id).map(|n| n.at)
        {
            let to = p + grab - origin;
            let d = vec2(to.x - old[0], to.y - old[1]);
            if d != vec2(0.0, 0.0) {
                for m in view.picks.moving(id) {
                    if let Some(n) = graph.nodes.iter_mut().find(|n| n.id == m) {
                        n.at = [n.at[0] + d.x, n.at[1] + d.y];
                    }
                }
                changed = true;
            }
        }
        if released {
            view.moving = None;
        }
    }
    if let Some((from, out)) = view.pulling {
        if let Some(p) = pointer {
            curve(&painter, socket_out(graph, origin, from, out), p, Stroke::new(2.0, crate::theme::ACCENT));
        }
        if released {
            if let Some((to, input)) = drop_on {
                match graph.connect(book, Link { from, out, to, input }) {
                    Ok(()) => changed = true,
                    Err(why) => crate::modules::notify(crate::modules::Level::Warn, why),
                }
            }
            view.pulling = None;
        }
        ui.ctx().request_repaint();
    }
    let kit = nodekit::interact(
        ui,
        ("model_nodes", book.output),
        area,
        &mut graph.layout,
        &mut view.picks,
        &wires,
        &rects,
        &to_screen,
        &to_world,
    );
    for (id, d) in kit.moves {
        if let Some(n) = graph.nodes.iter_mut().find(|n| n.id == id) {
            n.at = [n.at[0] + d.x, n.at[1] + d.y];
        }
    }
    changed |= kit.changed;
    let delete =
        back.hovered() && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::X)) && !ui.ctx().text_edit_focused();
    let mut gone: Vec<u32> = remove.into_iter().collect();
    if delete {
        gone.extend(view.picks.set.iter().copied());
        gone.extend(view.picked.take());
    }
    for id in gone {
        if graph.node(id).is_some_and(|n| n.key != book.output) {
            graph.remove(id);
            view.picks.set.remove(&id);
            changed = true;
        }
    }
    let live: std::collections::BTreeSet<String> = graph.links.iter().map(|l| nodekit::link_key(l.from, l.out, l.to, l.input)).collect();
    if graph.layout.bends.keys().any(|k| !live.contains(k)) {
        graph.layout.keep_links(&live);
    }
    if back.secondary_clicked() || back.hovered() && ui.input(|i| i.modifiers.shift && i.key_pressed(egui::Key::A)) {
        view.adding = pointer;
        view.search.clear();
    }
    if let Some(at) = view.adding {
        let mut add = None;
        let mut close = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let shown = egui::Area::new(egui::Id::unique(("add_node", book.output, area.min.x as i32)))
            .fixed_pos(at)
            .constrain(true)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(220.0);
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut view.search).hint_text("Add a node…").desired_width(f32::INFINITY))
                        .request_focus();
                    let q = view.search.to_lowercase();
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        let mut group = "";
                        for d in book.defs.iter().filter(|d| d.key != book.output && (q.is_empty() || d.title.to_lowercase().contains(&q)))
                        {
                            if d.group != group {
                                group = d.group;
                                crate::theme::section(ui, group);
                            }
                            let colour = d.outputs.first().map_or(crate::theme::TEXT_MUTED, |o| socket_colour(o.1));
                            if nodekit::add_item(ui, d.title, d.tip, colour).clicked() {
                                add = Some(d.key);
                            }
                        }
                    });
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        add = book.defs.iter().find(|d| d.key != book.output && d.title.to_lowercase().contains(&q)).map(|d| d.key);
                    }
                });
            })
            .response
            .rect;
        if ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| !shown.expand(6.0).contains(p))) {
            close = true;
        }
        if let Some(key) = add {
            let to = at - origin;
            if let Some(id) = graph.add(book, key, [to.x, to.y]) {
                view.picked = Some(id);
                changed = true;
            }
            close = true;
        }
        if close {
            view.adding = None;
        }
    }
    painter.text(
        area.left_bottom() + vec2(8.0, -6.0),
        Align2::LEFT_BOTTOM,
        "Right click or Shift A adds a node · drag from a socket to wire · Delete removes · Shift+drag selects several · Ctrl+G groups · double-click a line to bend it",
        FontId::proportional(crate::theme::text::SMALL),
        crate::theme::TEXT_MUTED,
    );
    changed
}
