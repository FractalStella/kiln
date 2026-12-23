use super::graph::{Book, Edit, Graph, Link, Ty};
use crate::ui::nodekit::{self, Card, Choice, HEAD, Nodes, ROW, Socket, WIDTH};
use egui::{Align2, Color32, FontId, Pos2, Rect, pos2, vec2};

pub use nodekit::View;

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

/// A point input has a second row for its three fields while nothing is wired into it.
fn rows_of(graph: &Graph, id: u32, i: usize, edit: &Edit) -> usize {
    1 + (matches!(edit, Edit::Point) && graph.source(id, i).is_none()) as usize
}
fn input_row(graph: &Graph, book: &Book, id: u32, input: usize) -> usize {
    let Some(def) = graph.node(id).and_then(|n| book.def(&n.key)) else { return 0 };
    def.outputs.len() + def.inputs.iter().take(input).enumerate().map(|(i, p)| rows_of(graph, id, i, &p.edit)).sum::<usize>()
}
pub fn height(graph: &Graph, book: &Book, id: u32) -> f32 {
    HEAD + input_row(graph, book, id, usize::MAX) as f32 * ROW + 6.0
}
fn row_middle(row: usize) -> f32 {
    HEAD + (row as f32 + 0.5) * ROW
}

struct Model<'a> {
    graph: &'a mut Graph,
    book: &'a Book,
    pictures: &'a [(u32, String)],
}

impl Model<'_> {
    fn def(&self, id: u32) -> Option<&'static super::graph::Def> {
        self.graph.node(id).and_then(|n| self.book.def(&n.key))
    }
    fn addable(&self) -> impl Iterator<Item = &'static super::graph::Def> {
        let output = self.book.output;
        self.book.defs.iter().filter(move |d| d.key != output)
    }
}

impl Nodes for Model<'_> {
    fn ids(&self) -> Vec<u32> {
        self.graph.nodes.iter().map(|n| n.id).collect()
    }
    fn at(&self, id: u32) -> Pos2 {
        self.graph.node(id).map_or(Pos2::ZERO, |n| pos2(n.at[0], n.at[1]))
    }
    fn move_by(&mut self, id: u32, by: egui::Vec2) {
        if let Some(n) = self.graph.nodes.iter_mut().find(|n| n.id == id) {
            n.at = [n.at[0] + by.x, n.at[1] + by.y];
        }
    }
    fn card(&self, id: u32) -> Option<Card> {
        let node = self.graph.node(id)?;
        let def = self.book.def(&node.key)?;
        Some(Card {
            title: def.title.into(),
            tip: def.tip,
            tint: def.outputs.first().map_or(crate::theme::TEXT_MUTED, |o| socket_colour(o.1)),
            height: height(self.graph, self.book, id),
            removable: node.key != self.book.output,
        })
    }
    fn inputs(&self, id: u32) -> Vec<Socket> {
        let Some(def) = self.def(id) else { return vec![] };
        def.inputs
            .iter()
            .enumerate()
            .filter(|(_, p)| !matches!(p.edit, Edit::Pick(_) | Edit::Switch | Edit::Picture))
            .map(|(i, p)| Socket {
                port: i,
                at: vec2(0.0, row_middle(input_row(self.graph, self.book, id, i))),
                colour: socket_colour(p.ty),
                source: self.graph.source(id, i).map(|l| (l.from, l.out)),
            })
            .collect()
    }
    fn outputs(&self, id: u32) -> Vec<Socket> {
        let Some(def) = self.def(id) else { return vec![] };
        def.outputs
            .iter()
            .enumerate()
            .map(|(k, o)| Socket { port: k, at: vec2(WIDTH, row_middle(k)), colour: socket_colour(o.1), source: None })
            .collect()
    }
    fn connect(&mut self, from: u32, out: usize, to: u32, input: usize) -> Result<(), String> {
        self.graph.connect(self.book, Link { from, out, to, input }).map_err(str::to_string)
    }
    fn disconnect(&mut self, to: u32, input: usize) {
        self.graph.links.retain(|l| !(l.to == to && l.input == input));
    }
    fn remove(&mut self, id: u32) {
        self.graph.remove(id);
    }
    fn body(&mut self, ui: &mut egui::Ui, id: u32, card: Rect) -> bool {
        let (graph, book, pictures) = (&mut *self.graph, self.book, self.pictures);
        let mut changed = false;
        let Some(node) = graph.node(id).cloned() else { return false };
        let Some(def) = book.def(&node.key) else { return false };
        let at = card.min;
        let area = ui.clip_rect();
        let small = FontId::proportional(crate::theme::text::SMALL);
        for (k, (name, _)) in def.outputs.iter().enumerate() {
            ui.painter().text(
                pos2(card.right() - 10.0, at.y + row_middle(k)),
                Align2::RIGHT_CENTER,
                *name,
                small.clone(),
                crate::theme::TEXT_SECONDARY,
            );
        }
        for (i, port) in def.inputs.iter().enumerate() {
            let wired = graph.source(id, i).is_some();
            let middle = at.y + row_middle(input_row(graph, book, id, i));
            let row = Rect::from_min_size(pos2(at.x + 10.0, middle - ROW * 0.5), vec2(WIDTH - 18.0, ROW));
            if !area.intersects(row) {
                continue;
            }
            let mut value = graph.value(&node, book, i);
            let before = value;
            if wired || matches!(port.edit, Edit::Wire) {
                ui.painter().text(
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
            ui.painter().with_clip_rect(name.intersect(area)).text(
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
                        if area.intersects(cell) {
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
        changed
    }
    fn choices(&self) -> Vec<Choice> {
        self.addable()
            .map(|d| Choice {
                group: d.group,
                title: d.title,
                tip: d.tip,
                colour: d.outputs.first().map_or(crate::theme::TEXT_MUTED, |o| socket_colour(o.1)),
            })
            .collect()
    }
    fn add(&mut self, choice: usize, at: Pos2) -> Option<u32> {
        let key = self.addable().nth(choice)?.key;
        self.graph.add(self.book, key, [at.x, at.y])
    }
    fn layout(&self) -> &nodekit::Layout {
        &self.graph.layout
    }
    fn layout_mut(&mut self) -> &mut nodekit::Layout {
        &mut self.graph.layout
    }
}

pub fn show(ui: &mut egui::Ui, graph: &mut Graph, book: &Book, view: &mut View, pictures: &[(u32, String)]) -> bool {
    nodekit::show(ui, ("model_nodes", book.output), &mut Model { graph, book, pictures }, view)
}
