//! What the selected node sets off in other nodes: its connected signals as sentences, and a form to connect one more.
use super::sections::friendly;
use super::*;
use crate::theme::{kit, size};
use eframe::egui::RichText;

/// Godot's own numbers for how a connection runs.
const AFTER_FRAME: i64 = 1;
const ONCE: i64 = 4;

/// Signals in words, after "When".
const SIGNALS: &[(&str, &str)] = &[
    ("body_entered", "a body enters"),
    ("body_exited", "a body leaves"),
    ("area_entered", "an area enters"),
    ("area_exited", "an area leaves"),
    ("mouse_entered", "the mouse enters"),
    ("mouse_exited", "the mouse leaves"),
    ("focus_entered", "it gets the keyboard"),
    ("focus_exited", "it loses the keyboard"),
    ("button_down", "the button goes down"),
    ("button_up", "the button comes up"),
    ("value_changed", "the value changes"),
    ("text_changed", "the text changes"),
    ("text_submitted", "Enter is pressed"),
    ("item_selected", "an item is picked"),
    ("animation_started", "an animation starts"),
    ("animation_finished", "an animation ends"),
    ("visibility_changed", "it is shown or hidden"),
    ("finished", "it finishes"),
    ("timeout", "the time is up"),
    ("ready", "it is ready"),
];

/// The engine's own methods that read badly as a verb.
const METHODS: &[(&str, &str)] = &[("queue_free", "is removed"), ("grab_focus", "takes the keyboard")];

/// Signals every node has: rarely the one that is looked for, so they stand under More.
const EVERY_NODE: &[&str] = &[
    "ready",
    "renamed",
    "tree_entered",
    "tree_exiting",
    "tree_exited",
    "child_entered_tree",
    "child_exiting_tree",
    "child_order_changed",
    "replacing_by",
    "editor_description_changed",
    "editor_state_changed",
    "script_changed",
    "property_list_changed",
    "draw",
    "hidden",
    "visibility_changed",
    "item_rect_changed",
];

/// The link being made.
#[derive(Default)]
pub struct LinkForm {
    /// The node whose signal it is: another selection starts anew.
    from: String,
    signal: String,
    target: String,
    method: String,
    after_frame: bool,
    once: bool,
    /// Do not write the method into the script when it is missing.
    leave_script: bool,
    extra: String,
}

/// "pressed" to "When pressed".
fn when(signal: &str) -> String {
    match SIGNALS.iter().find(|(name, _)| *name == signal) {
        Some((_, words)) => format!("When {words}"),
        None => format!("When {}", signal.replace('_', " ")),
    }
}

/// What a method does to its node: "open" to "opens". A name of several words stays as it is written.
fn does(method: &str) -> String {
    if let Some((_, words)) = METHODS.iter().find(|(name, _)| *name == method) {
        return (*words).to_string();
    }
    if method.is_empty() || !method.chars().all(|c| c.is_ascii_lowercase()) {
        return format!("runs {method}");
    }
    let stem = &method[..method.len() - 1];
    let vowel_before = stem.ends_with(['a', 'e', 'i', 'o', 'u']);
    match method.chars().last() {
        Some('y') if !vowel_before => format!("{stem}ies"),
        Some('s' | 'x' | 'z' | 'o') => format!("{method}es"),
        Some('h') if method.ends_with("ch") || method.ends_with("sh") => format!("{method}es"),
        _ => format!("{method}s"),
    }
}

/// "When pressed, Door opens".
pub(super) fn sentence(signal: &str, target: &str, method: &str) -> String {
    format!("{}, {target} {}", when(signal), does(method))
}

/// What is special about a connection, in words; empty for an ordinary one.
fn remarks(flags: i64, extra: &str) -> String {
    let mut out: Vec<String> = vec![];
    if flags & ONCE != 0 {
        out.push("only once".into());
    }
    if flags & AFTER_FRAME != 0 {
        out.push("at the end of the frame".into());
    }
    if !extra.is_empty() {
        out.push(format!("with {extra}"));
    }
    out.join(", ")
}

impl Engine {
    pub(super) fn links_page(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if self.xf.x.insp.link.from != self.sel {
            self.xf.x.insp.link = LinkForm { from: self.sel.clone(), ..Default::default() };
        }
        let signals: Vec<Value> = self.groups["signals"].as_array().cloned().unwrap_or_default();
        egui::ScrollArea::vertical().id_salt("eng_sigs").auto_shrink([false, false]).show(ui, |ui| {
            theme::section(ui, "Connected");
            let mut any = false;
            for signal in &signals {
                for link in signal["c"].as_array().into_iter().flatten() {
                    any = true;
                    // What is special about a link stands close to its sentence, away from the next one.
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        self.link_row(ui, signal["n"].as_str().unwrap_or(""), link, acts);
                    });
                }
            }
            if !any {
                ui.label(RichText::new("Nothing connected yet").color(theme::TEXT_MUTED));
            }
            theme::section(ui, "Connect");
            let names = signals.iter().filter_map(|s| s["n"].as_str());
            let (rare, own): (Vec<&str>, Vec<&str>) = names.partition(|name| EVERY_NODE.contains(name));
            for name in own {
                self.signal_row(ui, name, acts);
            }
            if !rare.is_empty() {
                kit::Fold::new("More").id_salt("rare_signals").plain().show(ui, |ui| {
                    for name in rare {
                        self.signal_row(ui, name, acts);
                    }
                });
            }
        });
    }

    /// A node of the scene by its own name, for a sentence.
    fn node_name(&self, path: &str) -> String {
        let node = self.scene.as_ref().and_then(|scene| find(&scene.tree, path));
        node.and_then(|n| n["n"].as_str()).unwrap_or(if path == "?" { "something else" } else { path }).to_string()
    }

    fn link_row(&self, ui: &mut egui::Ui, signal: &str, link: &Value, acts: &mut Vec<Act>) {
        let text = |key: &str| link[key].as_str().unwrap_or("");
        let (to, method, script) = (text("to"), text("m"), text("sc"));
        let remarks = remarks(link["f"].as_i64().unwrap_or(0), text("b"));
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::icon_btn(ui, "delete", "Remove this link").clicked() {
                    acts.push(Act::Call("connect", json!([self.sel, signal, to, method, false]), Rk::Quiet));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    let line = sentence(signal, &self.node_name(to), method);
                    let tip = format!("{line}\n{signal} runs {method} on {to}\nClick to open the script there");
                    let clicked = kit::link(ui, RichText::new(line).color(theme::TEXT)).on_hover_text(tip).clicked();
                    if clicked && let Some(project) = self.project().filter(|_| script.ends_with(".gd") || script.ends_with(".ember")) {
                        let file: PathBuf = project.join(script.trim_start_matches("res://"));
                        let line: u32 = super::wiring::method_line(&file, method).unwrap_or(0);
                        let source: PathBuf = super::scripts::source_for(&file);
                        // The line is one of the generated file: in another source it would point anywhere.
                        let line = if source == file { line } else { 0 };
                        acts.push(Act::OpenAt(source, line, 0));
                    }
                });
            });
        });
        if !remarks.is_empty() {
            let small = RichText::new(remarks).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED);
            ui.add(egui::Label::new(small).truncate());
            ui.add_space(size::GAP_M);
        }
    }

    fn signal_row(&mut self, ui: &mut egui::Ui, signal: &str, acts: &mut Vec<Act>) {
        let open = self.xf.x.insp.link.signal == signal;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button = theme::btn(ui, "Connect…");
                if theme::named(button, &format!("Connect {signal}")).clicked() {
                    self.xf.x.insp.link.signal = if open { String::new() } else { signal.to_string() };
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let name = RichText::new(friendly(signal)).color(if open { theme::TEXT } else { theme::TEXT_SECONDARY });
                    ui.add(egui::Label::new(name).truncate()).on_hover_text(format!("{}\nIn scripts: {signal}", when(signal)));
                });
            });
        });
        if open {
            kit::group(ui, |ui| self.link_form(ui, acts));
        }
    }

    fn link_form(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let paths: Vec<String> = self.scene.as_ref().map(|scene| tree_paths(&scene.tree).collect()).unwrap_or_default();
        let methods: Vec<String> =
            self.groups["methods"].as_array().into_iter().flatten().filter_map(|m| m.as_str().map(String::from)).collect();
        let shown =
            if self.xf.x.insp.link.target.is_empty() { "Pick a node".to_string() } else { self.node_name(&self.xf.x.insp.link.target) };
        let form = &mut self.xf.x.insp.link;
        kit::prop_row(ui, "Node", "The node that answers", |ui| {
            crate::ui::menu::field(ui, &shown, |ui| {
                egui::ScrollArea::vertical().max_height(theme::size::MENU_ROW * MENU_ROWS).show(ui, |ui| {
                    for path in &paths {
                        let name = if path == "." { "The scene root" } else { path.as_str() };
                        if crate::ui::menu::choice(ui, form.target == *path, name).clicked() {
                            form.target = path.clone();
                            acts.push(Act::Call("node_methods", json!([path]), Rk::Methods));
                            ui.close();
                        }
                    }
                });
            });
        });
        let usual = super::wiring::default_method(&form.target, &form.signal);
        kit::prop_row(ui, "Runs", "The method of that node. Leave it empty for a new one with the name shown", |ui| {
            let room = ui.available_width() - if methods.is_empty() { 0.0 } else { size::ICON_BUTTON + ui.spacing().item_spacing.x };
            ui.add(kit::TextEdit::singleline(&mut form.method).hint_text(usual.as_str()).desired_width(room.max(0.0)));
            if !methods.is_empty() {
                crate::ui::menu::icon(ui, "down", "Pick one of its methods", |ui| {
                    egui::ScrollArea::vertical().max_height(theme::size::MENU_ROW * MENU_ROWS).show(ui, |ui| {
                        for method in &methods {
                            if crate::ui::menu::choice(ui, form.method == *method, method).clicked() {
                                form.method = method.clone();
                                ui.close();
                            }
                        }
                    });
                });
            }
        });
        kit::Fold::new("Advanced").id_salt("link_advanced").plain().show(ui, |ui| {
            kit::checkbox(ui, &mut form.once, "Only once").on_hover_text("Disconnect after the first time");
            kit::checkbox(ui, &mut form.after_frame, "At the end of the frame").on_hover_text("Deferred: run it once the frame is done");
            let mut write = !form.leave_script;
            kit::checkbox(ui, &mut write, "Write the method").on_hover_text("Add an empty method to the script when it is missing");
            form.leave_script = !write;
            kit::prop_row(ui, "Extra values", "Passed to the method after the signal's own values", |ui| {
                ui.add(kit::TextEdit::singleline(&mut form.extra).hint_text("1, \"fire\"").desired_width(ui.available_width()));
            });
        });
        let ready = !form.target.is_empty();
        ui.horizontal(|ui| {
            if theme::btn_if(ui, ready, "Connect").on_disabled_hover_text("Pick a node first").clicked() {
                let method: String = if form.method.trim().is_empty() { usual } else { form.method.trim().to_string() };
                let flags: i64 = if form.after_frame { AFTER_FRAME } else { 0 } | if form.once { ONCE } else { 0 };
                let after: Rk = if form.leave_script { Rk::Quiet } else { Rk::Connected(method.clone()) };
                acts.push(Act::Call("connect", json!([form.from, form.signal, form.target, method, true, flags, form.extra]), after));
                *form = LinkForm { from: form.from.clone(), ..Default::default() };
            }
            if theme::btn(ui, "Cancel").clicked() {
                form.signal.clear();
            }
        });
    }
}

/// The rows a list of nodes or methods shows before it scrolls.
const MENU_ROWS: f32 = 12.0;

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/links/tests.rs"]
mod tests;
