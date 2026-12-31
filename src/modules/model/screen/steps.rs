//! The Modifiers part of the properties: the list of an object's modifiers with their settings, and what can be added.
use super::{Modelling, docks};
use crate::{
    gfx::gfx3d::mesh::modify::{Axis, Bend, BevelOn, BoolOp, Row, Trouble},
    modules::model::{
        act::Setting,
        doc::{
            Doc, Id, Object,
            detail::DETAILED,
            steps::{Modifier, Step},
        },
    },
    theme::{self, DropEdge, kit, size},
    ui::menu,
    util::text::pl,
};
use eframe::egui;
use std::f32::consts::{FRAC_PI_6, TAU};

/// A modifier that can be added.
struct Offer {
    name: &'static str,
    icon: &'static str,
    what: &'static str,
    new: fn() -> Modifier,
}
const MERGE: Option<f32> = Some(0.001);
const FULL: std::ops::RangeInclusive<f32> = 0.0..=1.0;
fn deform(how: Bend, amount: f32) -> Modifier {
    Modifier::Deform { how, axis: Axis::Y, amount, from: 0.0, to: 1.0 }
}
/// In groups: what makes more of the mesh, what changes its surface, what bends it, and what tidies up.
const OFFERS: &[&[Offer]] = &[
    &[
        Offer {
            name: "Mirror",
            icon: "mirror",
            what: "Makes the other half, so you model only one",
            new: || Modifier::Mirror { axes: [true, false, false], about: None, merge: MERGE },
        },
        Offer {
            name: "Array",
            icon: "columns",
            what: "Repeats the mesh in a row or around an axis",
            new: || Modifier::Array { count: 3, row: IN_A_ROW, about: None, merge: None },
        },
        Offer {
            name: "Spin",
            icon: "rotate",
            what: "Draws the outline around an axis, as on a lathe",
            new: || Modifier::Spin { axis: Axis::Y, about: None, turn: TAU, steps: 24, rise: 0.0 },
        },
        Offer {
            name: "Boolean",
            icon: "split",
            what: "Cuts another object away, adds it, or keeps the overlap",
            new: || Modifier::Boolean { op: BoolOp::Subtract, with: None },
        },
    ],
    &[
        Offer {
            name: "Bevel",
            icon: "bevel",
            what: "Rounds off sharp edges",
            new: || Modifier::Bevel { width: 0.02, segments: 2, shape: 0.5, clamp: true, on: BevelOn::Angle(FRAC_PI_6) },
        },
        Offer {
            name: "Subdivision",
            icon: "subdiv",
            what: "Makes four faces of each, for a round and smooth shape",
            new: || Modifier::Subdivision { levels: 2 },
        },
        Offer {
            name: "Solidify",
            icon: "solidify",
            what: "Gives a thin sheet a thickness",
            new: || Modifier::Solidify { thickness: 0.02, side: -1.0, even: true, rim: true },
        },
        Offer {
            name: "Smooth",
            icon: "smooth",
            what: "Evens the surface out without more faces",
            new: || Modifier::Smooth { share: 0.5, times: 5 },
        },
    ],
    &[
        Offer { name: "Twist", icon: "twist", what: "Turns one end against the other", new: || deform(Bend::Twist, TAU / 4.0) },
        Offer { name: "Taper", icon: "taper", what: "Makes one end wider or narrower", new: || deform(Bend::Taper, -0.5) },
        Offer {
            name: "Displace",
            icon: "dice",
            what: "Pushes the surface in and out at random, for rock and ground",
            new: || Modifier::Displace { strength: 0.1, size: 0.5, detail: 3, seed: 1 },
        },
        Offer { name: "Bend", icon: "bend", what: "Bends the mesh into an arc", new: || deform(Bend::Bend, TAU / 4.0) },
    ],
    &[
        Offer {
            name: "Decimate",
            icon: "shrink",
            what: "Fewer triangles with nearly the same shape",
            new: || Modifier::Decimate { keep: 0.5 },
        },
        Offer {
            name: "Smooth by angle",
            icon: "curve",
            what: "Smooth light, but sharp over edges that fold enough",
            new: || Modifier::SmoothByAngle { least: FRAC_PI_6 },
        },
        Offer {
            name: "Weighted normals",
            icon: "light",
            what: "Keeps large faces looking flat beside a bevel",
            new: || Modifier::WeightedNormals,
        },
        Offer { name: "Weld", icon: "merge", what: "Joins points that lie on each other", new: || Modifier::Weld { distance: 0.001 } },
        Offer { name: "Triangulate", icon: "wire", what: "Cuts every face into triangles", new: || Modifier::Triangulate },
    ],
];
const IN_A_ROW: Row = Row::Line { sizes: [1.0, 0.0, 0.0], distance: [0.0; 3] };
const AROUND: Row = Row::Around { axis: Axis::Y, turn: TAU };

fn offer(of: &Modifier) -> &'static Offer {
    let same = |o: &&Offer| match ((o.new)(), of) {
        (Modifier::Deform { how: a, .. }, Modifier::Deform { how: b, .. }) => a == *b,
        (a, b) => std::mem::discriminant(&a) == std::mem::discriminant(b),
    };
    OFFERS.iter().copied().flatten().find(same).unwrap_or(&OFFERS[0][0])
}
/// The one setting that says most, for the closed row.
fn summary(doc: &Doc, of: &Modifier) -> String {
    let name = |id: &Option<Id>| id.and_then(|id| doc.object(id)).map_or("no object".to_owned(), |o| o.name.clone());
    match of {
        Modifier::Mirror { axes, .. } => {
            ["X", "Y", "Z"].iter().zip(axes).filter(|(_, on)| **on).map(|(n, _)| *n).collect::<Vec<_>>().join(" ")
        }
        Modifier::Array { count, .. } => format!("{count} times"),
        Modifier::Boolean { with, .. } => name(with),
        Modifier::Bevel { width, .. } => format!("{width:.3} m"),
        Modifier::Subdivision { levels } => format!("level {levels}"),
        Modifier::Solidify { thickness, .. } => format!("{thickness:.3} m"),
        Modifier::Smooth { times, .. } => pl(format!("{times} time(s)")),
        Modifier::Deform { how: Bend::Taper, amount, .. } => format!("{:.0} %", (1.0 + amount) * 100.0),
        Modifier::Deform { amount, .. } => format!("{:.0}°", amount.to_degrees()),
        Modifier::Weld { distance } => format!("{distance:.3} m"),
        Modifier::Spin { steps, .. } => pl(format!("{steps} step(s)")),
        Modifier::Decimate { keep } => format!("{:.0} %", keep * 100.0),
        Modifier::Displace { strength, .. } => format!("{strength:.3} m"),
        Modifier::SmoothByAngle { least } => format!("{:.0}°", least.to_degrees()),
        Modifier::Triangulate | Modifier::WeightedNormals => String::new(),
    }
}
fn words(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::NoObject => "Pick the object it works with. Two objects cannot cut each other.",
        Trouble::TooBig => "This would make too many faces. Lower a number, or remove a modifier above it.",
        Trouble::OpenOther => "The other object has holes or is inside out. It must be closed all around.",
        Trouble::Open => "This mesh has holes or is inside out. Add and Overlap need it closed all around.",
    }
}

/// What a click in the list asks for.
enum Ask {
    Apply(usize),
    Copy(usize),
    Remove(usize),
    /// From a place in the list to before another.
    Move(usize, usize),
}

impl Modelling {
    pub(super) fn steps_part(&mut self, ui: &mut egui::Ui, o: &Object) {
        kit::Fold::new("Modifiers").default_open(true).show(ui, |ui| {
            let mut steps = o.steps.clone();
            let mut ask = None;
            for (i, step) in steps.iter_mut().enumerate() {
                ui.push_id(i, |ui| ask = self.step_row(ui, o, i, step).or(ask.take()));
            }
            if steps.is_empty() {
                docks::note(ui, "A modifier changes the shape and leaves the mesh itself as it is");
            }
            if steps != o.steps {
                self.change_field("Change a modifier", |state| {
                    if let Some(o) = state.doc.object_mut(o.id) {
                        o.steps = steps;
                    }
                });
            }
            menu::named(ui, "plus", "Add modifier", |ui| {
                for (i, group) in OFFERS.iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    for offer in *group {
                        if menu::told(ui, offer.icon, offer.name, offer.what).clicked() {
                            self.change_steps(o.id, "Add a modifier", |steps| steps.push(Step::new((offer.new)())));
                            self.list.opened = Some((o.id, o.steps.len()));
                        }
                    }
                }
            });
            if let Some(ask) = ask {
                self.answer_step(o.id, ask);
            }
        });
    }
    fn change_steps(&mut self, id: Id, name: &str, change: impl FnOnce(&mut Vec<Step>)) {
        self.give_up();
        self.finish_field();
        self.work.change(name, |state| state.doc.object_mut(id).map(|o| change(&mut o.steps)));
    }
    fn answer_step(&mut self, id: Id, ask: Ask) {
        match ask {
            Ask::Copy(i) => self.change_steps(id, "Duplicate a modifier", |s| s.insert(i + 1, s[i].clone())),
            Ask::Remove(i) => self.change_steps(id, "Remove a modifier", |s| _ = s.remove(i)),
            Ask::Move(from, to) => self.change_steps(id, "Move a modifier", |s| {
                // The list can have become shorter while the row was dragged.
                if from >= s.len() || to > s.len() {
                    return;
                }
                let step = s.remove(from);
                s.insert(if to > from { to - 1 } else { to }, step);
            }),
            Ask::Apply(i) => {
                self.give_up();
                self.finish_field();
                let above = self.work.doc().object(id).is_some_and(|o| o.steps[..i].iter().any(|s| s.on_screen));
                // What was chosen of the old mesh has no place in the new one.
                let mut doc = self.work.doc().clone();
                if doc.mesh_of(id).and_then(|m| doc.body(m)).is_some_and(|b| b.is_detailed()) {
                    self.refused = Some(DETAILED);
                    return;
                }
                match doc.apply_step(id, i) {
                    Ok(()) => {
                        self.work.change("Apply a modifier", |state| {
                            state.doc = doc;
                            if let Some(mesh) = state.doc.mesh_of(id) {
                                state.set_choice(mesh, crate::gfx::gfx3d::mesh::choice::Choice::new(state.selection.element(), []));
                            }
                        });
                        self.refused = above.then_some("Applied before the modifiers above it, so the shape can look different");
                    }
                    Err(trouble) => self.refused = Some(words(trouble)),
                }
            }
        }
    }

    /// A modifier: its name with switches at the right, and its settings under it when it is open.
    fn step_row(&mut self, ui: &mut egui::Ui, o: &Object, i: usize, step: &mut Step) -> Option<Ask> {
        let offer = offer(&step.what);
        let doc = self.work.doc();
        let trouble = self.view.results.of(o.id).and_then(|r| r.troubles.iter().find(|t| t.0 == i)).map(|t| t.1);
        let ink = if trouble.is_some() { theme::WARNING } else { theme::TEXT_SECONDARY };
        let title = format!("{}  {}", offer.name, summary(doc, &step.what));
        let buttons = size::ICON_BUTTON * 5.0;
        let mut ask = None;
        let fold = kit::Fold::new(title).id_salt("step").plain().icon(offer.icon, ink).room_right(buttons);
        // One that was just added is open, to be set.
        let is_new = self.list.opened.take_if(|new| *new == (o.id, i)).is_some();
        let fold = fold.help(trouble.map_or(offer.what, words)).unfold(is_new);
        let row = fold.show(ui, |ui| {
            if let Some(trouble) = trouble {
                docks::note(ui, words(trouble));
            }
            settings(ui, doc, o.id, &mut step.what);
        });
        let rect = row.header_response.rect;
        let mut side = kit::heading_end(ui, rect, buttons);
        side.spacing_mut().item_spacing.x = 0.0;
        let area = egui::vec2(size::ICON_BUTTON, rect.height());
        let (at, grip) = kit::hand_drawn(&mut side, area, egui::Sense::drag(), "Drag to change the order");
        theme::glyph(side.painter(), "grip", at.center(), if grip.hovered() { theme::TEXT } else { theme::TEXT_MUTED });
        grip.dnd_set_drag_payload(Moved(o.id, i));
        menu::icon(&mut side, "menu", "More for this modifier", |ui| {
            if menu::told(ui, "apply", "Apply", "Puts it into the mesh for good").clicked() {
                ask = Some(Ask::Apply(i));
            }
            if menu::item(ui, "duplicate", "Duplicate").clicked() {
                ask = Some(Ask::Copy(i));
            }
            if menu::item_if(ui, i > 0, "", "Move up").clicked() {
                ask = Some(Ask::Move(i, i - 1));
            }
            if menu::item_if(ui, i + 1 < o.steps.len(), "", "Move down").clicked() {
                ask = Some(Ask::Move(i, i + 2));
            }
            ui.separator();
            if menu::item(ui, "delete", "Remove").clicked() {
                ask = Some(Ask::Remove(i));
            }
        });
        theme::icon_toggle(&mut side, &mut step.in_game, "cube", "Works in the game");
        theme::icon_toggle(&mut side, &mut step.on_screen, "monitor", "Works in the view");
        theme::icon_toggle(&mut side, &mut step.in_edit, "edit", "Works while you edit the mesh");
        // Dropped on the upper half of a row it goes before that one, else behind it.
        let upper = ui.input(|input| input.pointer.hover_pos()).is_some_and(|p| p.y < rect.center().y);
        let over = ui.interact(rect, ui.scope_id().with("drop"), egui::Sense::hover());
        let is_other = |m: &Moved| m.0 == o.id && m.1 != i;
        if over.dnd_hover_payload::<Moved>().is_some_and(|m| is_other(&m)) {
            theme::drop_line(ui.painter(), rect, if upper { DropEdge::Above } else { DropEdge::Below });
        }
        if let Some(moved) = over.dnd_release_payload::<Moved>().filter(|m| is_other(m)) {
            ask = Some(Ask::Move(moved.1, if upper { i } else { i + 1 }));
        }
        ask
    }
}
/// A modifier that is dragged: its object, and its place in the list.
struct Moved(Id, usize);

fn settings(ui: &mut egui::Ui, doc: &Doc, id: Id, of: &mut Modifier) {
    let set = |ui: &mut egui::Ui, mut s: Setting| docks::setting(ui, &mut s);
    match of {
        Modifier::Mirror { axes, about, merge } => {
            kit::prop_row(ui, "Across", "The direction that the other half lies in", |ui| {
                for (on, name) in axes.iter_mut().zip(["X", "Y", "Z"]) {
                    kit::checkbox(ui, on, name);
                }
            });
            other(ui, "Middle", "The object whose middle is the mirror", "This object", doc.objects().iter().filter(|o| o.id != id), about);
            merging(ui, merge);
        }
        Modifier::Array { count, row, about, merge } => {
            set(ui, Setting::Count("Count", count, 1..=1000));
            let mut around = matches!(row, Row::Around { .. });
            let was = around;
            kit::prop_row(ui, "Way", "", |ui| {
                kit::segmented_even(ui, &mut around, &[(false, "", "In a row", "One beside the other"), (true, "", "Around", "In a ring")])
            });
            if around != was {
                *row = if around { AROUND } else { IN_A_ROW };
            }
            match row {
                Row::Line { sizes, distance } => {
                    kit::VecRow::new("Sizes apart", sizes).show(ui);
                    kit::VecRow::new("Plus", distance).unit("m").show(ui);
                }
                Row::Around { axis, turn } => {
                    axis_row(ui, axis);
                    set(ui, Setting::Angle("Turn", turn));
                    let others = doc.objects().iter().filter(|o| o.id != id);
                    other(ui, "Middle", "The object that the copies stand around", "This object", others, about);
                }
            }
            merging(ui, merge);
        }
        Modifier::Boolean { op, with } => {
            kit::prop_row(ui, "Do", "", |ui| {
                let ways = [
                    (BoolOp::Subtract, "", "Cut", "Takes the other object away"),
                    (BoolOp::Union, "", "Add", "Makes one closed shape of both"),
                    (BoolOp::Intersect, "", "Overlap", "Keeps only what both share"),
                ];
                kit::segmented_even(ui, op, &ways)
            });
            other(ui, "With", "Hide the other object to see the result", "Pick an object", doc.can_lend_to(id), with);
        }
        Modifier::Bevel { width, segments, shape, clamp, on } => {
            set(ui, Setting::Length("Width", width, 0.0..=100.0));
            set(ui, Setting::Count("Segments", segments, 1..=32));
            set(ui, Setting::Number("Profile", shape, FULL));
            let mut by_weight = *on == BevelOn::Weight;
            let was = by_weight;
            kit::prop_row(ui, "Edges", "", |ui| {
                let ways = [(false, "", "By angle", "Edges that fold enough"), (true, "", "By weight", "Edges by their bevel weight")];
                kit::segmented_even(ui, &mut by_weight, &ways)
            });
            if by_weight != was {
                *on = if by_weight { BevelOn::Weight } else { BevelOn::Angle(FRAC_PI_6) };
            }
            if let BevelOn::Angle(least) = on {
                set(ui, Setting::Angle("From", least));
            }
            set(ui, Setting::Switch("Clamp overlap", clamp));
        }
        Modifier::Subdivision { levels } => set(ui, Setting::Count("Levels", levels, 0..=6)),
        Modifier::Solidify { thickness, side, even, rim } => {
            set(ui, Setting::Length("Thickness", thickness, -100.0..=100.0));
            set(ui, Setting::Number("Side", side, -1.0..=1.0));
            set(ui, Setting::Switch("Even thickness", even));
            set(ui, Setting::Switch("Close the rim", rim));
        }
        Modifier::Triangulate | Modifier::WeightedNormals => docks::note(ui, "It has no settings"),
        Modifier::Spin { axis, about, turn, steps, rise } => {
            axis_row(ui, axis);
            let others = doc.objects().iter().filter(|o| o.id != id);
            other(ui, "Middle", "The object that the axis goes through", "This object", others, about);
            set(ui, Setting::Angle("Turn", turn));
            set(ui, Setting::Count("Steps", steps, 1..=512));
            set(ui, Setting::Length("Rise", rise, -100.0..=100.0));
        }
        Modifier::Decimate { keep } => set(ui, Setting::Number("Keep", keep, FULL)),
        Modifier::Displace { strength, size, detail, seed } => {
            set(ui, Setting::Length("Strength", strength, -100.0..=100.0));
            set(ui, Setting::Length("Bump size", size, 0.001..=100.0));
            set(ui, Setting::Count("Detail", detail, 1..=8));
            set(ui, Setting::Count("Pattern", seed, 1..=9999));
        }
        Modifier::SmoothByAngle { least } => set(ui, Setting::Angle("Angle", least)),
        Modifier::Weld { distance } => set(ui, Setting::Length("Distance", distance, 0.0..=10.0)),
        Modifier::Smooth { share, times } => {
            set(ui, Setting::Number("Strength", share, FULL));
            set(ui, Setting::Count("Times", times, 0..=100));
        }
        Modifier::Deform { how, axis, amount, from, to } => {
            match how {
                Bend::Taper => set(ui, Setting::Percent("Wider by", amount, -1.0..=10.0)),
                Bend::Twist | Bend::Bend => set(ui, Setting::Angle("Angle", amount)),
            }
            axis_row(ui, axis);
            set(ui, Setting::Number("From", from, FULL));
            set(ui, Setting::Number("To", to, FULL));
        }
    }
}
fn axis_row(ui: &mut egui::Ui, axis: &mut Axis) {
    kit::prop_row(ui, "Axis", "", |ui| {
        kit::segmented_even(ui, axis, &[(Axis::X, "", "X", ""), (Axis::Y, "", "Y", "Up"), (Axis::Z, "", "Z", "")])
    });
}
fn merging(ui: &mut egui::Ui, merge: &mut Option<f32>) {
    let mut on = merge.is_some();
    docks::setting(ui, &mut Setting::Switch("Join where they meet", &mut on));
    if on != merge.is_some() {
        *merge = if on { MERGE } else { None };
    }
    if let Some(distance) = merge {
        docks::setting(ui, &mut Setting::Length("Join within", distance, 0.0..=10.0));
    }
}
/// A row that picks another object, or `none`.
fn other<'a>(ui: &mut egui::Ui, label: &str, help: &str, none: &str, of: impl Iterator<Item = &'a Object>, picked: &mut Option<Id>) {
    let of: Vec<&Object> = of.collect();
    let name = picked.map_or(none, |id| of.iter().find(|o| o.id == id).map_or("Gone", |o| &o.name));
    kit::prop_row(ui, label, help, |ui| {
        menu::field(ui, name, |ui| {
            menu::value(ui, picked, None, none);
            for o in &of {
                menu::value(ui, picked, Some(o.id), &o.name);
            }
        });
    });
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/model/screen/steps/tests.rs"]
mod tests;
