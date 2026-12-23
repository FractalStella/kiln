//! The Properties panel of Story: the selected node is edited here, beside the canvas, never over it.

use super::*;

impl DialogueTab {
    fn expr_field(ui: &mut egui::Ui, text: &mut String, vars: &expr::Vars, hint: &str) -> egui::Response {
        let msg = expr::check_typed(text, vars);
        let bad = !text.trim().is_empty() && !msg.is_empty();
        let r = ui.add(
            crate::theme::kit::TextEdit::singleline(text)
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY)
                .hint_text(hint)
                .text_color(if bad { RED } else { ui.visuals().text_color() }),
        );
        if bad {
            ui.label(RichText::new(format!("x {msg}")).small().color(RED));
        }
        r
    }

    /// The editor of the selected node, or what can be done with several.
    pub(super) fn properties(&mut self, ui: &mut egui::Ui) {
        // A field of one node never keeps the keyboard for the next one.
        ui.push_id(("story_properties", self.sel.clone()), |ui| self.node_editor(ui));
    }

    fn node_editor(&mut self, ui: &mut egui::Ui) {
        let Some(gi) = self.gi() else {
            ui.label(RichText::new("Open a conversation to edit its nodes").color(DIM));
            return;
        };
        let picked = self.picked_ids();
        if picked.len() > 1 {
            ui.label(RichText::new(crate::util::text::pl(format!("{} node(s) picked", picked.len()))).strong());
            if crate::theme::btn(ui, "Group them (Ctrl+G)").on_hover_text("A named frame you can drag as one").clicked() {
                self.group_picked();
            }
            if crate::theme::btn(ui, "Duplicate (Ctrl+D)").clicked() {
                self.duplicate_picked();
            }
            if crate::theme::btn_any(ui, RichText::new("Delete them (Del)").color(RED)).clicked() {
                self.delete_picked();
            }
            return;
        }
        let Some(ni) = self.d.graphs[gi].nodes.iter().position(|n| n.id == self.sel) else {
            crate::theme::note(
                ui,
                crate::theme::Tone::Teal,
                "Click a node to edit it here. Nodes: Line (speech), Choice (player options), If (branch), Set var, Call (custom function), Jump, Random, Wait, End, Note.",
            );
            return;
        };
        let names = self.d.var_names();
        let tv = expr::Vars(self.d.variables.iter().map(|v| (v.name.clone(), v.default_value())).collect());
        let chars: Vec<(String, String)> = self.d.characters.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
        let graphs: Vec<(String, String)> = self.d.graphs.iter().map(|g| (g.id.clone(), g.name.clone())).collect();
        let funcs = self.d.functions.clone();
        let speaker_ch = {
            let n = &self.d.graphs[gi].nodes[ni];
            self.d.character(&n.speaker).cloned()
        };
        let jump_nodes: Vec<(String, String)> = {
            let n = &self.d.graphs[gi].nodes[ni];
            self.d
                .graphs
                .iter()
                .find(|g| g.id == n.graph)
                .map(|g| {
                    g.nodes
                        .iter()
                        .filter(|x| x.ty == Ty::Line || x.ty == Ty::Choice)
                        .map(|x| {
                            (
                                x.id.clone(),
                                format!(
                                    "{}: {}",
                                    x.ty.label(),
                                    x.text
                                        .chars()
                                        .chain(x.options.first().map(|o| o.text.as_str()).unwrap_or("").chars())
                                        .take(24)
                                        .collect::<String>()
                                ),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let face_tex = {
            let n = &self.d.graphs[gi].nodes[ni];
            portrait_tex(speaker_ch.as_ref(), &n.expression)
        };
        let face = face_tex.and_then(|t| self.images.tex(ui.ctx(), t));
        let type_main = std::mem::take(&mut self.type_main);
        // The node's main field, once it is drawn, for a double click on the node.
        let mut main: Option<egui::Response> = None;
        self.answered_line(ui, gi);
        let mut delete = false;
        let mut ch = false;
        let mut structural = false;
        let n = &mut self.d.graphs[gi].nodes[ni];
        let ty = n.ty;
        ui.horizontal_wrapped(|ui| {
            crate::theme::kit::chip(ui, ty.label(), canvas::ty_colour(ty));
            ui.label(RichText::new(ty.desc()).size(crate::theme::text::BODY).color(DIM));
        });
        match ty {
            Ty::Line => {
                ui.horizontal_wrapped(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(84.0, 84.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 0.0, crate::theme::BAR);
                    if let Some(t) = face {
                        ui.painter().image(t, r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
                    }
                    ui.vertical(|ui| {
                        let cur = chars.iter().find(|c| c.0 == n.speaker).map(|c| c.1.clone()).unwrap_or_else(|| "(narrator)".into());
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Speaker");
                            crate::theme::kit::ComboBox::from_id_salt("insp_spk").selected_text(cur).show_ui(ui, |ui| {
                                if crate::theme::kit::selectable_value(ui, &mut n.speaker, String::new(), "(narrator)").changed() {
                                    ch = true;
                                }
                                for (id, nm) in &chars {
                                    if crate::theme::kit::selectable_value(ui, &mut n.speaker, id.clone(), nm).changed() {
                                        ch = true;
                                    }
                                }
                            });
                        });
                        let exprs: Vec<String> = speaker_ch
                            .as_ref()
                            .map(|c| c.portraits.iter().map(|p| p.name.clone()).collect())
                            .unwrap_or_else(|| vec!["neutral".into()]);
                        let missing = !exprs.contains(&n.expression);
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Face");
                            if missing {
                                ui.label(RichText::new("!").color(RED)).on_hover_text(
                                    "This speaker has no portrait with this name; the first portrait is used. Pick a face to fix it.",
                                );
                            }
                            crate::theme::kit::ComboBox::from_id_salt("insp_face").selected_text(&n.expression).show_ui(ui, |ui| {
                                for e in &exprs {
                                    if crate::theme::kit::selectable_value(ui, &mut n.expression, e.clone(), e).changed() {
                                        ch = true;
                                    }
                                }
                            });
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Side");
                            crate::theme::kit::ComboBox::from_id_salt("insp_side").selected_text(&n.side).show_ui(ui, |ui| {
                                for s in ["left", "right"] {
                                    if crate::theme::kit::selectable_value(ui, &mut n.side, s.to_string(), s).changed() {
                                        ch = true;
                                    }
                                }
                            });
                        });
                    });
                });
                let r = ui
                    .add(
                        crate::theme::kit::TextEdit::multiline(&mut n.text)
                            .desired_rows(5)
                            .desired_width(f32::INFINITY)
                            .hint_text("What they say...  {gold}  [b]bold[/b]  [shake]  [mood=sad]"),
                    )
                    .on_hover_text("{variable} puts a value in the text. [b] [i] [color=red] [shake] [wave] style it");
                ch |= r.changed();
                main = Some(r);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Tags");
                    ch |= ui
                        .add(crate::theme::kit::TextEdit::singleline(&mut n.tags).desired_width(f32::INFINITY).hint_text("Key=value, flag"))
                        .changed();
                });
            }
            Ty::Choice => {
                let mut del = None;
                for (i, o) in n.options.iter_mut().enumerate() {
                    crate::theme::kit::group(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(format!("#{}", i + 1));
                            let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut o.text).desired_width(ui.available_width() - 34.0));
                            ch |= r.changed();
                            main.get_or_insert(r);
                            if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                                del = Some(i);
                            }
                        });
                        ch |= Self::expr_field(ui, &mut o.cond, &tv, "show only if... (optional)").changed();
                        ch |= crate::theme::kit::checkbox(ui, &mut o.once, "Hide once picked")
                            .on_hover_text("Like ink's * choice: gone for the rest of the play-through. Unticked is ink's + choice")
                            .changed();
                    });
                }
                if let Some(i) = del {
                    n.options.remove(i);
                    structural = true;
                }
                if crate::theme::small(ui, "+ Option").clicked() {
                    n.options.push(Opt { text: "New option".into(), ..Default::default() });
                    structural = true;
                }
            }
            Ty::Condition => {
                ui.label("if");
                let r = Self::expr_field(ui, &mut n.expr, &tv, "expression");
                ch |= r.changed();
                main = Some(r);
                ui.label(RichText::new("== != < > <= >= and or not + - * /").small().color(DIM));
            }
            Ty::Set => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Variable");
                    let r =
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut n.variable).desired_width(f32::INFINITY).hint_text("Variable"));
                    ch |= r.changed();
                    main = Some(r);
                });
                if !names.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        for v in &names {
                            if crate::theme::small(ui, v).clicked() {
                                n.variable = v.clone();
                                ch = true;
                            }
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label("Operator");
                    crate::theme::kit::ComboBox::from_id_salt("insp_op").selected_text(&n.op).show_ui(ui, |ui| {
                        for o in ["=", "+=", "-="] {
                            if crate::theme::kit::selectable_value(ui, &mut n.op, o.to_string(), o).changed() {
                                ch = true;
                            }
                        }
                    });
                });
                ui.label("Value");
                ch |= Self::expr_field(ui, &mut n.value, &tv, "expression").changed();
                if !n.variable.is_empty() && !names.contains(&n.variable) {
                    ui.label(RichText::new("! not declared in Variables (it will still be created at runtime).").small().color(RED));
                }
            }
            Ty::Call => {
                let cur = if n.func.is_empty() { "- function -".to_string() } else { n.func.clone() };
                ui.horizontal_wrapped(|ui| {
                    ui.label("Function");
                    crate::theme::kit::ComboBox::from_id_salt("insp_fn").selected_text(cur).show_ui(ui, |ui| {
                        for f in &funcs {
                            if crate::theme::kit::selectable_label(ui, n.func == f.name, format!("{}({})", f.name, f.args.join(", ")))
                                .clicked()
                            {
                                n.func = f.name.clone();
                                let old = n.args.clone();
                                n.args = (0..f.args.len())
                                    .map(|i| old.get(i).cloned().filter(|s| !s.is_empty()).unwrap_or_else(|| "\"\"".into()))
                                    .collect();
                                ch = true;
                            }
                        }
                    });
                });
                let labels: Vec<String> = match funcs.iter().find(|f| f.name == n.func) {
                    Some(f) if !f.args.is_empty() => f.args.clone(),
                    _ => (0..n.args.len()).map(|i| format!("arg{i}")).collect(),
                };
                if n.args.len() < labels.len() {
                    n.args.resize(labels.len(), String::new());
                }
                for (i, l) in labels.iter().enumerate() {
                    ui.label(l);
                    ch |= Self::expr_field(ui, &mut n.args[i], &tv, "e.g. \"sword\" or gold").changed();
                }
                ui.label(RichText::new("Declare functions in the Functions panel.").small().color(DIM))
                    .on_hover_text("In your game: dlg.register_function(name, callable)");
            }
            Ty::Jump => {
                let cur = graphs.iter().find(|g| g.0 == n.graph).map(|g| g.1.clone()).unwrap_or_else(|| "- conversation -".into());
                ui.horizontal_wrapped(|ui| {
                    ui.label("Go to");
                    crate::theme::kit::ComboBox::from_id_salt("insp_jg").selected_text(cur).show_ui(ui, |ui| {
                        for (id, nm) in &graphs {
                            if crate::theme::kit::selectable_label(ui, &n.graph == id, nm).clicked() {
                                n.graph = id.clone();
                                n.node.clear();
                                ch = true;
                            }
                        }
                    });
                });
                if graphs.iter().any(|g| g.0 == n.graph) {
                    let cur = jump_nodes.iter().find(|j| j.0 == n.node).map(|j| j.1.clone()).unwrap_or_else(|| "(its start)".into());
                    ui.horizontal_wrapped(|ui| {
                        ui.label("at node");
                        crate::theme::kit::ComboBox::from_id_salt("insp_jn").selected_text(cur).show_ui(ui, |ui| {
                            if crate::theme::kit::selectable_label(ui, n.node.is_empty(), "(its start)").clicked() {
                                n.node.clear();
                                ch = true;
                            }
                            for (id, nm) in &jump_nodes {
                                if crate::theme::kit::selectable_label(ui, &n.node == id, nm).clicked() {
                                    n.node = id.clone();
                                    ch = true;
                                }
                            }
                        });
                    });
                }
            }
            Ty::Random => {
                let mut del = None;
                for (i, o) in n.outs.iter_mut().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("branch {}", i + 1));
                        ch |= ui.add(crate::theme::drag_value(&mut o.weight).speed(0.1).range(0.0..=1000.0).prefix("w ")).changed();
                        if crate::theme::icon_btn(ui, "close", "Remove").clicked() {
                            del = Some(i);
                        }
                    });
                }
                if let Some(i) = del {
                    n.outs.remove(i);
                    structural = true;
                }
                if crate::theme::small(ui, "+ Branch").clicked() {
                    n.outs.push(Out::default());
                    structural = true;
                }
            }
            Ty::Wait => {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Seconds");
                    ch |= ui.add(crate::theme::drag_value(&mut n.seconds).speed(0.05).range(0.0..=3600.0)).changed();
                });
            }
            Ty::Comment => {
                let r = ui.add(crate::theme::kit::TextEdit::multiline(&mut n.text).desired_rows(4).desired_width(f32::INFINITY));
                ch |= r.changed();
                main = Some(r);
            }
            Ty::End => {
                ui.label(RichText::new("The conversation ends here.").small().color(DIM));
            }
            Ty::Start => {}
        }
        if type_main && let Some(r) = main {
            r.request_focus();
        }
        if ty != Ty::Start && crate::theme::btn_any(ui, RichText::new("Delete node (Del)").color(RED)).clicked() {
            delete = true;
        }
        let id = n.id.clone();
        let docked = !n.parent.is_empty();
        self.dirty |= ch || structural;
        self.under_node(ui, gi, &id, docked);
        if delete {
            self.remove_node(&id);
        }
    }

    /// What a choice, a condition or a random step comes after.
    fn answered_line(&self, ui: &mut egui::Ui, gi: usize) {
        let g = &self.d.graphs[gi];
        if !g.node(&self.sel).is_some_and(|n| matches!(n.ty, Ty::Choice | Ty::Condition | Ty::Random)) {
            return;
        }
        let Some((who, line)) = asked_by(&self.d, g, &self.sel) else { return };
        let name = who.map_or("(narrator)", |c| c.name.as_str());
        let tint = who.and_then(|c| canvas::hex_color(&c.color)).unwrap_or(TEXT);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("After").small().color(DIM));
            ui.label(RichText::new(name).strong().color(tint));
            ui.add(egui::Label::new(RichText::new(format!("“{}”", trunc(&line.text, 80))).small().color(TEXT)).wrap());
        });
        ui.separator();
    }

    /// The nodes that can hang off this one, and letting go of the one it hangs off itself.
    fn under_node(&mut self, ui: &mut egui::Ui, gi: usize, id: &str, docked: bool) {
        let g = &self.d.graphs[gi];
        let free = g.node(id).is_some_and(|n| canvas::free_port(n).is_some()) && children(g, id).is_empty();
        if free {
            ui.separator();
            ui.label(RichText::new("Add under this node").small().color(DIM));
            let mut child = None;
            ui.horizontal_wrapped(|ui| {
                for (ty, label) in
                    [(Ty::Choice, "+ Choices"), (Ty::Line, "+ Line"), (Ty::Condition, "+ If"), (Ty::Set, "+ Set var"), (Ty::Call, "+ Call")]
                {
                    if crate::theme::btn_any(ui, label).clicked() {
                        child = Some(ty);
                    }
                }
            });
            if let Some(ty) = child {
                self.add_child(id, ty);
            }
        }
        if docked
            && crate::theme::btn_any(ui, "Detach from the node above")
                .on_hover_text("It stays connected, and you can move it on its own")
                .clicked()
        {
            self.detach(id);
        }
    }
}

/// `s` on one line, at most `k` letters.
fn trunc(s: &str, k: usize) -> String {
    let t: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > k {
        let mut o: String = t.chars().take(k - 1).collect();
        o.push('…');
        o
    } else {
        t
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/properties/tests.rs"]
mod tests;
