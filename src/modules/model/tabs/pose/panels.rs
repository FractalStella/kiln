//! The right-hand panels: the picked thing's properties, a figure's shape and look, and the shot's settings.
use super::*;

impl Pose {
    /// The picked thing, when it is still in the scene.
    pub(super) fn picked(&self) -> Option<usize> {
        self.sel.filter(|k| *k < self.sc().props.len())
    }

    /// The picked thing, when it is a figure.
    pub(super) fn figure_picked(&self) -> Option<usize> {
        self.picked().filter(|k| is_mann(&self.sc().props[*k]))
    }

    /// Keeps a standing figure on the floor when its body or height changed since the last look.
    fn settle(&mut self, k: usize) {
        let lb = self.last_body.clone();
        let p = &mut self.sc_mut().props[k];
        if is_mann(p) && (p.body != lb.0 || p.height != lb.1) && lb.2 == Some(k) {
            let lo = lowest(p);
            if lo.abs() < 0.3 {
                p.pos[1] -= lo;
            }
        }
        let p = &self.doc.scenes[self.cur()].props[k];
        self.last_body = (p.body.clone(), p.height, Some(k));
    }

    pub(super) fn properties_panel(&mut self, ui: &mut egui::Ui) {
        let Some(k) = self.picked() else {
            theme::empty_note(ui, "select", "Nothing selected", "Click something in the view or in the Scene list");
            return;
        };
        let name = self.label(k);
        let joint = self.joint;
        let mut todo = vec![];
        let mut pick_joint = None;
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(egui::RichText::new(&name).size(crate::theme::text::HEADING).strong().color(theme::TEXT)).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if theme::tool_button(ui, "delete", false, "Delete", "Del", "Take it out of the scene").clicked() {
                    todo.push("delete");
                }
                if theme::tool_button(ui, "duplicate", false, "Duplicate", "Shift+D", "Another one next to it").clicked() {
                    todo.push("dup");
                }
            });
        });
        let p = &mut self.sc_mut().props[k];
        let mann = is_mann(p);
        if mann {
            theme::section(ui, "Joint");
            theme::kit::prop_row(ui, "Joint", "", |ui| {
                crate::theme::kit::ComboBox::from_id_salt("pose_joint")
                    .width(ui.available_width() - 8.0)
                    .selected_text(joint.map_or("Click a body part", |j| JN[j]))
                    .show_ui(ui, |ui| {
                        for (j, n) in JN.iter().enumerate() {
                            if crate::theme::kit::selectable_label(ui, joint == Some(j), *n).clicked() {
                                pick_joint = Some(j);
                            }
                        }
                    });
            });
            if let Some(j) = joint {
                p.pose.resize(17, [0.0; 3]);
                for (a, l, tip) in [(0, "Bend", "Forward and back"), (1, "Twist", "Round its own length"), (2, "Side", "Left and right")] {
                    theme::kit::prop_row(ui, l, "", |ui| {
                        ui.add(theme::slider(&mut p.pose[j][a], -180.0..=180.0).suffix("°")).on_hover_text(tip);
                    });
                }
                if crate::theme::small(ui, "Straighten this joint").clicked() {
                    p.pose[j] = [0.0; 3];
                }
            }
            if !p.pins.is_empty() {
                theme::section(ui, "Keep in place");
                let mut unpin = None;
                for (n, (j, at)) in p.pins.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(JN[*j as usize % 17]).color(theme::TEXT_SECONDARY));
                        if crate::theme::icon_btn(ui, "close", "Let go").clicked() {
                            unpin = Some(n);
                        }
                    });
                    ui.horizontal(|ui| {
                        for (axis, name) in ["x ", "y ", "z "].into_iter().enumerate() {
                            ui.add(theme::drag_value(&mut at[axis]).speed(0.01).prefix(name));
                        }
                    });
                }
                if let Some(n) = unpin {
                    p.pins.remove(n);
                }
            }
            theme::section(ui, "Figure");
            let mut refig = None;
            theme::kit::prop_row(ui, "Body", "", |ui| {
                let now = if p.figure == 9 { name.as_str() } else { FIGS[p.figure as usize % FIGS.len()] };
                crate::theme::kit::ComboBox::from_id_salt("pose_fig").width(ui.available_width() - 8.0).selected_text(now).show_ui(
                    ui,
                    |ui| {
                        for (i, n) in FIGS.iter().enumerate() {
                            if crate::theme::kit::selectable_label(ui, p.figure as usize == i, *n).clicked() {
                                refig = Some(i as u8);
                            }
                        }
                    },
                );
            });
            if let Some(f) = refig {
                let lo = lowest(p);
                let keep = (p.pose.clone(), p.body.clone(), p.build);
                p.figure = f;
                p.height = natural(p);
                p.color = if f == 0 { [214, 184, 146] } else { SKIN };
                (p.pose, p.body, p.build) = keep;
                let lo2 = lowest(p);
                p.pos[1] += lo - lo2;
            }
            if p.figure == 9 {
                figures::marker_ui(ui, p.custom);
            }
            theme::kit::prop_row(ui, "Height", "", |ui| {
                ui.add(theme::drag_value(&mut p.height).range(0.5..=2.5).speed(0.01).suffix(" m"));
            });
            theme::kit::prop_row(ui, "Build", "", |ui| {
                ui.add(theme::slider(&mut p.build, 0.7..=1.4).max_decimals(2)).on_hover_text("Slim to broad");
            });
        } else {
            theme::section(ui, "Size");
            theme::kit::VecRow::new("Size", &mut p.size).range(0.05..=20.0).show(ui);
        }
        theme::section(ui, "Place");
        theme::kit::VecRow::new("Position", &mut p.pos).unit("m").show(ui);
        for (axis, l) in ["Turn", "Tilt", "Roll"].into_iter().enumerate() {
            theme::kit::prop_row(ui, l, "", |ui| {
                ui.add(theme::drag_value(&mut p.rot[axis]).speed(1.0).suffix("°").max_decimals(2));
            });
        }
        // A person's colour is their skin tone, on the Shape tab.
        if !mann || p.figure == 0 || p.figure == 9 {
            theme::kit::prop_row(ui, "Colour", "", |ui| {
                crate::ui::colour::button(ui, &mut p.color).on_hover_text(if p.mesh.is_some() {
                    "White keeps the mesh's own colours"
                } else {
                    ""
                });
            });
        }
        self.settle(k);
        if let Some(j) = pick_joint {
            self.joint = Some(j);
        }
        self.todo.extend(todo);
    }

    pub(super) fn shape_panel(&mut self, ui: &mut egui::Ui) {
        let Some(k) = self.figure_picked() else {
            theme::empty_note(ui, "pose", "No figure picked", "Pick a figure to shape it");
            return;
        };
        let mut todo = vec![];
        let p = &mut self.sc_mut().props[k];
        theme::section(ui, "Body type");
        let mut bp = None;
        ui.horizontal_wrapped(|ui| {
            for (i, n) in BODIES.iter().enumerate() {
                if crate::theme::small(ui, *n).clicked() {
                    bp = Some(i);
                }
            }
        });
        if let Some(i) = bp {
            p.body = body_preset(i);
        }
        theme::section(ui, "Proportions");
        let b = &mut p.body;
        for (l, v, r) in [
            ("Head", &mut b.head, 0.6..=1.6),
            ("Neck", &mut b.neck, 0.5..=2.0),
            ("Shoulders", &mut b.shoulders, 0.6..=1.6),
            ("Chest", &mut b.chest, 0.6..=1.8),
            ("Bust", &mut b.bust, 0.0..=3.0),
            ("Waist", &mut b.waist, 0.5..=1.8),
            ("Belly", &mut b.belly, 0.6..=2.2),
            ("Hips", &mut b.hips, 0.6..=1.8),
            ("Buttocks", &mut b.glutes, 0.0..=3.0),
            ("Groin", &mut b.groin, 0.0..=3.0),
            ("Arm length", &mut b.arms, 0.7..=1.4),
            ("Upper arms", &mut b.upper_arms, 0.6..=2.0),
            ("Hands", &mut b.hands, 0.6..=1.6),
            ("Leg length", &mut b.legs, 0.7..=1.4),
            ("Thighs", &mut b.thighs, 0.6..=2.0),
            ("Calves", &mut b.calves, 0.6..=2.0),
            ("Feet", &mut b.feet, 0.6..=1.6),
        ] {
            crate::theme::kit::prop_row(ui, l, "", |ui| {
                ui.add(theme::slider(v, r).max_decimals(2));
            });
        }
        if crate::theme::small(ui, "Average body").clicked() {
            *b = Body::default();
        }

        if p.figure > 0 {
            if let Some(h) = figures::body_of(p)
                && !h.shapes.is_empty()
            {
                theme::section(ui, "Expressions from the model");
                for (name, _) in &h.shapes {
                    let at = p.morphs.iter().position(|m| m.0 == *name);
                    let mut weight = at.map_or(0.0, |k| p.morphs[k].1);
                    if ui.add(theme::slider(&mut weight, 0.0..=1.0).text(name)).changed() {
                        match at {
                            Some(k) => p.morphs[k].1 = weight,
                            None => p.morphs.push((name.clone(), weight)),
                        }
                    }
                }
            }
            look::ui(ui, p, &mut todo);
        } else {
            ui.label(egui::RichText::new("The mannequin has no clothes or hair.").small().color(theme::TEXT_MUTED));
        }
        self.settle(k);
        self.todo.extend(todo);
    }

    pub(super) fn shot_panel(&mut self, ui: &mut egui::Ui) {
        let s = self.sc_mut();
        theme::kit::prop_row(ui, "Name", "", |ui| {
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut s.name)
                    .id(egui::Id::unique("pose_name"))
                    .desired_width(ui.available_width() - 8.0),
            );
        });
        theme::section(ui, "Set");
        theme::kit::prop_row(ui, "Floor colour", "", |ui| {
            crate::ui::colour::button(ui, &mut s.floor);
        });
        theme::kit::prop_row(ui, "Wall colour", "", |ui| {
            crate::ui::colour::button(ui, &mut s.walls);
        });
        theme::section(ui, "Light");
        theme::kit::prop_row(ui, "Sun direction", "Where the light comes from", |ui| {
            ui.add(theme::slider(&mut s.sun[0], -180.0..=180.0).max_decimals(0).suffix("°"));
        });
        theme::kit::prop_row(ui, "Sun height", "How high the sun is", |ui| {
            ui.add(theme::slider(&mut s.sun[1], 5.0..=89.0).max_decimals(0).suffix("°"));
        });
    }
}
