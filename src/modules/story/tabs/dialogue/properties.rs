//! The Properties panel of Story: the selected node is edited here, beside the canvas, never over it.

use super::*;
use crate::theme::kit::prop_row;

/// The letters of a node's words in the list of places to jump to.
const JUMP_NAME: usize = 24;

/// What the rest of the story offers to the fields of a node: names, places to go to, and ids with the name to show.
struct Known {
    names: Vec<String>,
    vars: expr::Vars,
    chars: Vec<(String, String)>,
    /// The moods the speaker has a portrait for.
    moods: Vec<String>,
    graphs: Vec<(String, String)>,
    jump_nodes: Vec<(String, String)>,
    funcs: Vec<Func>,
    face: Option<egui::TextureId>,
}

#[derive(Default)]
struct Edited {
    changed: bool,
    /// The node's main field, for a double click on the node.
    main: Option<egui::Response>,
}

impl DialogueTab {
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
            ui.label(RichText::new(pl(format!("{} node(s) picked", picked.len()))).strong());
            if crate::theme::btn(ui, "Group them  Ctrl+G").on_hover_text("A named frame you can drag as one").clicked() {
                self.group_picked();
            }
            if crate::theme::btn(ui, "Duplicate  Ctrl+D").clicked() {
                self.duplicate_picked();
            }
            if crate::theme::btn(ui, "Delete them  Del").clicked() {
                self.delete_picked();
            }
            return;
        }
        let Some(ni) = self.d.graphs[gi].nodes.iter().position(|n| n.id == self.sel) else {
            crate::theme::empty_note(ui, "nodes", "Click a node to edit it.", "");
            return;
        };
        let known = self.known(ui.ctx(), &self.d.graphs[gi].nodes[ni].clone());
        let type_main = std::mem::take(&mut self.type_main);
        self.answered_line(ui, gi);
        let n = &mut self.d.graphs[gi].nodes[ni];
        let ty = n.ty;
        ui.horizontal_wrapped(|ui| {
            crate::theme::kit::chip(ui, ty.label(), canvas::ty_colour(ty));
            ui.label(RichText::new(ty.desc()).size(crate::theme::text::BODY).color(DIM));
        });
        let mut out = Edited::default();
        fields(ui, n, &known, &mut out);
        if type_main && let Some(r) = out.main {
            r.request_focus();
        }
        let delete = ty != Ty::Start && crate::theme::btn(ui, "Delete node  Del").clicked();
        let (id, docked) = (n.id.clone(), !n.parent.is_empty());
        if out.changed {
            self.mark_struct();
        }
        self.under_node(ui, gi, &id, docked);
        if delete {
            self.remove_node(&id);
        }
    }

    /// What the fields of `n` offer.
    fn known(&mut self, ctx: &egui::Context, n: &Node) -> Known {
        let d = &self.d;
        let speaker = d.character(&n.speaker);
        let name_of = |x: &Node| {
            let first = x.options.first().map(|o| runner::plain(&o.text)).unwrap_or_default();
            format!("{}: {}", x.ty.label(), trunc(&format!("{} {first}", runner::plain(&x.text)), JUMP_NAME))
        };
        let to = d.graphs.iter().find(|g| g.id == n.graph);
        let jump_nodes = to.into_iter().flat_map(|g| &g.nodes).filter(|x| matches!(x.ty, Ty::Line | Ty::Choice));
        let face = portrait_tex(speaker, &n.expression);
        Known {
            names: d.var_names(),
            vars: expr::Vars(d.variables.iter().map(|v| (v.name.clone(), v.default_value())).collect()),
            chars: d.characters.iter().map(|c| (c.id.clone(), c.name.clone())).collect(),
            moods: speaker.map_or_else(|| vec!["neutral".into()], |c| c.portraits.iter().map(|p| p.name.clone()).collect()),
            graphs: d.graphs.iter().map(|g| (g.id.clone(), g.name.clone())).collect(),
            jump_nodes: jump_nodes.map(|x| (x.id.clone(), name_of(x))).collect(),
            funcs: d.functions.clone(),
            face: face.and_then(|t| self.images.tex(ctx, t)),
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
            ui.add(egui::Label::new(RichText::new(format!("“{}”", trunc(&runner::plain(&line.text), 80))).small().color(TEXT)).wrap());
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
                for ty in [Ty::Choice, Ty::Line, Ty::Condition, Ty::Set, Ty::Call] {
                    if crate::theme::icon_text_button(ui, canvas::icon(ty), ty.label(), false, ty.desc()).clicked() {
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

/// The field of an expression, on a row named `label` or, without one, over the whole width. What is wrong with it
/// stands under it.
fn expr_field(ui: &mut egui::Ui, label: &str, text: &mut String, vars: &expr::Vars, hint: &str) -> egui::Response {
    let msg = expr::check_typed(text, vars);
    let bad = !text.trim().is_empty() && !msg.is_empty();
    let field = crate::theme::kit::TextEdit::singleline(text).font(egui::TextStyle::Monospace).hint_text(hint).text_color(if bad {
        RED
    } else {
        ui.visuals().text_color()
    });
    let r = if label.is_empty() { ui.add(field.desired_width(f32::INFINITY)) } else { prop_row(ui, label, "", |ui| ui.add(field)) };
    if bad {
        trouble(ui, &msg);
    }
    r
}

fn warning(ui: &mut egui::Ui) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(egui::Vec2::splat(crate::theme::size::ICON), egui::Sense::hover());
    crate::theme::glyph(ui.painter(), "warning", r.center(), RED);
    response
}

/// What is wrong with the field above.
fn trouble(ui: &mut egui::Ui, words: &str) {
    ui.horizontal_wrapped(|ui| {
        warning(ui);
        ui.label(RichText::new(words).small().color(RED));
    });
}

/// Takes the way out `at` off a choice or a random step. The bends of the ones after it stay with their wires.
fn remove_way(n: &mut Node, at: usize) {
    let mut bends: Vec<_> = (0..n.port_count()).map(|i| n.bends.remove(&n.port_id(i))).collect();
    bends.remove(at);
    match n.ty {
        Ty::Choice => drop(n.options.remove(at)),
        _ => drop(n.outs.remove(at)),
    }
    for (i, bends) in bends.into_iter().enumerate() {
        if let Some(bends) = bends {
            n.bends.insert(n.port_id(i), bends);
        }
    }
}

fn fields(ui: &mut egui::Ui, n: &mut Node, known: &Known, out: &mut Edited) {
    match n.ty {
        Ty::Line => line_fields(ui, n, known, out),
        Ty::Choice => choice_fields(ui, n, known, out),
        Ty::Condition => condition_fields(ui, n, known, out),
        Ty::Set => set_fields(ui, n, known, out),
        Ty::Call => call_fields(ui, n, known, out),
        Ty::Jump => jump_fields(ui, n, known, out),
        Ty::Random => random_fields(ui, n, out),
        Ty::Wait => prop_row(ui, "Seconds", "", |ui| {
            out.changed |= ui.add(crate::theme::drag_value(&mut n.seconds).speed(0.05).range(0.0..=3600.0)).changed();
        }),
        Ty::Comment => {
            let r = ui.add(crate::theme::kit::TextEdit::multiline(&mut n.text).desired_rows(4).desired_width(f32::INFINITY));
            out.changed |= r.changed();
            out.main = Some(r);
        }
        Ty::End => {
            ui.label(RichText::new("The conversation ends here.").small().color(DIM));
        }
        Ty::Start => {}
    }
}

fn line_fields(ui: &mut egui::Ui, n: &mut Node, known: &Known, out: &mut Edited) {
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(84.0, 84.0), egui::Sense::hover());
        ui.painter().rect_filled(r, 0.0, crate::theme::BAR);
        if let Some(t) = known.face {
            ui.painter().image(t, r, egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
        }
        ui.vertical(|ui| {
            let cur = known.chars.iter().find(|c| c.0 == n.speaker).map(|c| c.1.clone()).unwrap_or_else(|| "(narrator)".into());
            prop_row(ui, "Speaker", "", |ui| {
                crate::theme::kit::ComboBox::from_id_salt("insp_spk").selected_text(cur).show_ui(ui, |ui| {
                    if crate::theme::kit::selectable_value(ui, &mut n.speaker, String::new(), "(narrator)").changed() {
                        out.changed = true;
                    }
                    for (id, nm) in &known.chars {
                        if crate::theme::kit::selectable_value(ui, &mut n.speaker, id.clone(), nm).changed() {
                            out.changed = true;
                        }
                    }
                });
            });
            let missing = !known.moods.contains(&n.expression);
            prop_row(ui, "Face", "", |ui| {
                if missing {
                    warning(ui)
                        .on_hover_text("This speaker has no portrait with this name; the first portrait is used. Pick a face to fix it.");
                }
                crate::theme::kit::ComboBox::from_id_salt("insp_face").selected_text(&n.expression).show_ui(ui, |ui| {
                    for e in &known.moods {
                        if crate::theme::kit::selectable_value(ui, &mut n.expression, e.clone(), e).changed() {
                            out.changed = true;
                        }
                    }
                });
            });
            prop_row(ui, "Side", "", |ui| {
                crate::theme::kit::ComboBox::from_id_salt("insp_side").selected_text(&n.side).show_ui(ui, |ui| {
                    for s in ["left", "right"] {
                        if crate::theme::kit::selectable_value(ui, &mut n.side, s.to_string(), s).changed() {
                            out.changed = true;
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
    out.changed |= r.changed();
    out.main = Some(r);
    out.changed |=
        prop_row(ui, "Tags", "", |ui| ui.add(crate::theme::kit::TextEdit::singleline(&mut n.tags).hint_text("key=value, flag")).changed());
}

fn choice_fields(ui: &mut egui::Ui, n: &mut Node, known: &Known, out: &mut Edited) {
    let mut del = None;
    for (i, o) in n.options.iter_mut().enumerate() {
        crate::theme::kit::group(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("#{}", i + 1));
                let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut o.text).desired_width(ui.available_width() - 34.0));
                out.changed |= r.changed();
                out.main.get_or_insert(r);
                if crate::theme::icon_btn(ui, "delete", "Remove").clicked() {
                    del = Some(i);
                }
            });
            out.changed |= expr_field(ui, "", &mut o.cond, &known.vars, "show only if... (optional)").changed();
            out.changed |= crate::theme::kit::checkbox(ui, &mut o.once, "Hide once picked")
                .on_hover_text("Like ink's * choice: gone for the rest of the play-through. Unticked is ink's + choice")
                .changed();
        });
    }
    if let Some(i) = del {
        remove_way(n, i);
        out.changed = true;
    }
    if crate::theme::btn(ui, "Add option").clicked() {
        n.options.push(Opt { text: "New option".into(), ..Default::default() });
        out.changed = true;
    }
}

fn condition_fields(ui: &mut egui::Ui, n: &mut Node, known: &Known, out: &mut Edited) {
    let r = expr_field(ui, "If", &mut n.expr, &known.vars, "expression");
    out.changed |= r.changed();
    out.main = Some(r);
    ui.label(RichText::new("== != < > <= >= and or not + - * /").small().color(DIM));
}

fn set_fields(ui: &mut egui::Ui, n: &mut Node, known: &Known, out: &mut Edited) {
    let r = prop_row(ui, "Variable", "", |ui| ui.add(crate::theme::kit::TextEdit::singleline(&mut n.variable).hint_text("name")));
    out.changed |= r.changed();
    out.main = Some(r);
    if !known.names.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for v in &known.names {
                if crate::theme::small(ui, v).clicked() {
                    n.variable = v.clone();
                    out.changed = true;
                }
            }
        });
    }
    prop_row(ui, "Operator", "", |ui| {
        crate::theme::kit::ComboBox::from_id_salt("insp_op").selected_text(&n.op).show_ui(ui, |ui| {
            for o in ["=", "+=", "-="] {
                if crate::theme::kit::selectable_value(ui, &mut n.op, o.to_string(), o).changed() {
                    out.changed = true;
                }
            }
        });
    });
    out.changed |= expr_field(ui, "Value", &mut n.value, &known.vars, "expression").changed();
    if !n.variable.is_empty() && !known.names.contains(&n.variable) {
        trouble(ui, "Not in Variables. The game makes it when it gets here");
    }
}

fn call_fields(ui: &mut egui::Ui, n: &mut Node, known: &Known, out: &mut Edited) {
    let cur = if n.func.is_empty() { "- function -".to_string() } else { n.func.clone() };
    prop_row(ui, "Function", "", |ui| {
        crate::theme::kit::ComboBox::from_id_salt("insp_fn").selected_text(cur).show_ui(ui, |ui| {
            for f in &known.funcs {
                if crate::theme::kit::selectable_label(ui, n.func == f.name, format!("{}({})", f.name, f.args.join(", "))).clicked() {
                    n.func = f.name.clone();
                    let old = n.args.clone();
                    n.args =
                        (0..f.args.len()).map(|i| old.get(i).cloned().filter(|s| !s.is_empty()).unwrap_or_else(|| "\"\"".into())).collect();
                    out.changed = true;
                }
            }
        });
    });
    let labels: Vec<String> = match known.funcs.iter().find(|f| f.name == n.func) {
        Some(f) if !f.args.is_empty() => f.args.clone(),
        _ => (0..n.args.len()).map(|i| format!("arg{i}")).collect(),
    };
    if n.args.len() < labels.len() {
        n.args.resize(labels.len(), String::new());
    }
    for (i, l) in labels.iter().enumerate() {
        out.changed |= expr_field(ui, l, &mut n.args[i], &known.vars, "e.g. \"sword\" or gold").changed();
    }
    ui.label(RichText::new("Declare functions in the Functions panel.").small().color(DIM))
        .on_hover_text("In your game: dlg.register_function(name, callable)");
}

fn jump_fields(ui: &mut egui::Ui, n: &mut Node, known: &Known, out: &mut Edited) {
    let cur = known.graphs.iter().find(|g| g.0 == n.graph).map(|g| g.1.clone()).unwrap_or_else(|| "- conversation -".into());
    prop_row(ui, "Go to", "", |ui| {
        crate::theme::kit::ComboBox::from_id_salt("insp_jg").selected_text(cur).show_ui(ui, |ui| {
            for (id, nm) in &known.graphs {
                if crate::theme::kit::selectable_label(ui, &n.graph == id, nm).clicked() {
                    n.graph = id.clone();
                    n.node.clear();
                    out.changed = true;
                }
            }
        });
    });
    if known.graphs.iter().any(|g| g.0 == n.graph) {
        let cur = known.jump_nodes.iter().find(|j| j.0 == n.node).map(|j| j.1.clone()).unwrap_or_else(|| "(its start)".into());
        prop_row(ui, "At node", "", |ui| {
            crate::theme::kit::ComboBox::from_id_salt("insp_jn").selected_text(cur).show_ui(ui, |ui| {
                if crate::theme::kit::selectable_label(ui, n.node.is_empty(), "(its start)").clicked() {
                    n.node.clear();
                    out.changed = true;
                }
                for (id, nm) in &known.jump_nodes {
                    if crate::theme::kit::selectable_label(ui, &n.node == id, nm).clicked() {
                        n.node = id.clone();
                        out.changed = true;
                    }
                }
            });
        });
    }
}

fn random_fields(ui: &mut egui::Ui, n: &mut Node, out: &mut Edited) {
    let mut del = None;
    for (i, o) in n.outs.iter_mut().enumerate() {
        prop_row(ui, &format!("Branch {}", i + 1), "How often it is taken, next to the others", |ui| {
            out.changed |= ui.add(crate::theme::drag_value(&mut o.weight).speed(0.1).range(0.0..=1000.0).prefix("Weight ")).changed();
            if crate::theme::icon_btn(ui, "delete", "Remove").clicked() {
                del = Some(i);
            }
        });
    }
    if let Some(i) = del {
        remove_way(n, i);
        out.changed = true;
    }
    if crate::theme::btn(ui, "Add branch").clicked() {
        n.outs.push(Out::default());
        out.changed = true;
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
