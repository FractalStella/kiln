use super::{Host, Ide, Level, Peek};
use crate::ui::theme;
use eframe::egui::{self, Key, RichText, vec2};
use std::path::PathBuf;

pub fn subsequence(query: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    let mut at = text.chars();
    query.to_lowercase().chars().filter(|c| !c.is_whitespace()).all(|q| at.any(|t| t == q))
}

fn relative(root: &Option<PathBuf>, p: &std::path::Path) -> String {
    let base = root.as_deref().unwrap_or(std::path::Path::new(""));
    p.strip_prefix(base).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

impl Ide {
    pub fn popups(&mut self, ctx: &egui::Context, host: &mut dyn Host, caret: Option<egui::Pos2>) {
        self.fixes_window(ctx, host);
        self.rename_window(ctx, host);
        self.peek_window(ctx, host, caret);
        self.picker_window(ctx, host);
        self.preview_window(ctx, host);
    }

    fn fixes_window(&mut self, ctx: &egui::Context, host: &mut dyn Host) {
        let Some((file, actions)) = self.actions.clone() else { return };
        let mut run: Option<serde_json::Value> = None;
        let mut close = false;
        egui::Window::new("Quick fixes").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).show(
            ctx,
            |ui| {
                theme::dialog_look(ui);
                ui.set_min_width(360.0);
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for a in &actions {
                        let title = a.get("title").and_then(|t| t.as_str()).unwrap_or("Fix");
                        if crate::theme::btn_any(ui, title).clicked() {
                            run = Some(a.clone());
                        }
                    }
                });
                if crate::theme::btn(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    close = true;
                }
            },
        );
        if let Some(a) = run {
            self.run_action(host, &file, &a);
            close = true;
        }
        if close {
            self.actions = None;
        }
    }

    fn rename_window(&mut self, ctx: &egui::Context, host: &mut dyn Host) {
        let Some(mut to) = self.rename.clone() else { return };
        let (mut go, mut close) = (false, false);
        egui::Window::new("Rename").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).show(ctx, |ui| {
            theme::dialog_look(ui);
            let r = ui.add(egui::TextEdit::singleline(&mut to).desired_width(280.0));
            r.request_focus();
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                go = true;
            }
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new("Rename").fill(theme::ACTION_FILL)).clicked() {
                    go = true;
                }
                if crate::theme::btn(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    close = true;
                }
            });
        });
        if go && !to.trim().is_empty() {
            self.rename_to(host, to.trim());
            close = true;
        }
        self.rename = if close { None } else { Some(to) };
    }

    fn peek_window(&mut self, ctx: &egui::Context, host: &mut dyn Host, caret: Option<egui::Pos2>) {
        let Some(p) = self.peek.clone() else { return };
        let at = caret.map_or(egui::pos2(240.0, 160.0), |c| c + vec2(0.0, 4.0));
        let mut open = false;
        egui::Area::new(egui::Id::unique("ide_peek")).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
            theme::card().show(ui, |ui| {
                ui.set_max_width(640.0);
                ui.horizontal(|ui| {
                    let name = p.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    ui.label(RichText::new(format!("{name}:{}", p.line + 1)).color(theme::BONE2));
                    if theme::quiet_button(ui, "Open", "Open the file there").clicked() {
                        open = true;
                    }
                });
                show_lines(ui, &p);
            });
        });
        if open {
            self.peek = None;
            host.jumped();
            host.open_at(&p.file, p.line, 0);
        }
    }

    fn picker_window(&mut self, ctx: &egui::Context, host: &mut dyn Host) {
        let Some(mut pk) = self.picker.clone() else { return };
        let items: Vec<(String, String, PathBuf, usize)> = if pk.project {
            if pk.asked.as_deref() != Some(pk.query.as_str()) && !pk.query.trim().is_empty() {
                let q = pk.query.clone();
                let cur = host.current().map(|c| c.path);
                if let Some(s) = cur.and_then(|p| self.ready(&p)) {
                    s.symbols(&q);
                }
                pk.asked = Some(q);
            }
            self.project_syms.iter().map(|(n, d, s)| (n.clone(), d.clone(), s.file.clone(), s.line as usize)).collect()
        } else {
            host.symbols_here()
                .into_iter()
                .filter(|(n, _)| subsequence(&pk.query, n))
                .map(|(n, l)| (n, String::new(), PathBuf::new(), l))
                .collect()
        };
        let mut go: Option<(PathBuf, usize)> = None;
        let mut close = false;
        let title = if pk.project { "Symbols in the project" } else { "Symbols in this file" };
        egui::Window::new(title).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0)).show(ctx, |ui| {
            theme::dialog_look(ui);
            let r = ui.add(egui::TextEdit::singleline(&mut pk.query).desired_width(480.0));
            r.request_focus();
            if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                pk.sel = (pk.sel + 1).min(items.len().saturating_sub(1));
            }
            if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                pk.sel = pk.sel.saturating_sub(1);
            }
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                close = true;
            }
            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (i, (name, detail, file, line)) in items.iter().take(80).enumerate() {
                    let text = if detail.is_empty() { name.clone() } else { format!("{name}   {detail}") };
                    if ui.selectable_label(i == pk.sel, text).clicked() || (enter && i == pk.sel) {
                        go = Some((file.clone(), *line));
                    }
                }
            });
        });
        if let Some((file, line)) = go {
            host.jumped();
            if file.as_os_str().is_empty() {
                host.goto_here(line);
            } else {
                host.open_at(&file, line, 0);
            }
            close = true;
        }
        self.picker = if close { None } else { Some(pk) };
    }

    fn preview_window(&mut self, ctx: &egui::Context, host: &mut dyn Host) {
        let Some(edits) = self.rename_preview.clone() else { return };
        let (mut apply, mut close) = (false, false);
        let root = host.root();
        egui::Window::new("Rename").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0)).show(ctx, |ui| {
            theme::dialog_look(ui);
            let n: usize = edits.iter().map(|(_, e)| e.len()).sum();
            ui.label(RichText::new(format!("{n} changes in {} files", edits.len())).color(theme::BONE));
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for (file, list) in &edits {
                    let text = host.text_of(file).or_else(|| std::fs::read_to_string(file).ok()).unwrap_or_default();
                    let lines: Vec<&str> = text.lines().collect();
                    ui.label(RichText::new(relative(&root, file)).strong().color(theme::BONE2));
                    for e in list.iter().take(30) {
                        let l = lines.get(e.from.0 as usize).map(|l| l.trim()).unwrap_or("");
                        ui.label(
                            RichText::new(format!("{:>5}  {l}", e.from.0 + 1))
                                .monospace()
                                .size(crate::theme::text::BODY)
                                .color(theme::BONE3),
                        );
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new("Apply").fill(theme::ACTION_FILL)).clicked() {
                    apply = true;
                }
                if crate::theme::btn(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    close = true;
                }
            });
        });
        if apply {
            let n = self.apply_files(host, edits);
            host.say(Level::Success, format!("Renamed in {n} file{}", if n == 1 { "" } else { "s" }));
            close = true;
        }
        if close {
            self.rename_preview = None;
        }
    }
}

fn show_lines(ui: &mut egui::Ui, p: &Peek) {
    for (i, l) in p.lines.iter().enumerate() {
        let here = p.first + i == p.line;
        ui.label(RichText::new(l).monospace().size(crate::theme::text::BODY).color(if here { theme::BONE } else { theme::BONE3 }));
    }
}

pub fn kind_colour(kind: char) -> egui::Color32 {
    match kind {
        'f' | 'm' => egui::Color32::from_rgb(235, 220, 170),
        'p' | 'v' => theme::BONE,
        's' => egui::Color32::from_rgb(190, 150, 230),
        't' => egui::Color32::from_rgb(110, 175, 240),
        'k' => egui::Color32::from_rgb(240, 140, 90),
        _ => theme::BONE2,
    }
}

pub fn completion_window(sel: usize, len: usize) -> std::ops::Range<usize> {
    let from = sel.saturating_sub(5);
    from..(from + 10).min(len)
}

pub fn completion_popup(ctx: &egui::Context, id: egui::Id, at: egui::Pos2, rows: &[(char, &str, &str)], sel: usize) -> Option<usize> {
    let mut chosen = None;
    egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_min_width(280.0);
            for k in completion_window(sel, rows.len()) {
                let (kind, label, _) = rows[k];
                let text = RichText::new(format!("{kind}  {label}")).monospace().color(kind_colour(kind));
                if ui.selectable_label(k == sel, text).clicked() {
                    chosen = Some(k);
                }
            }
            if let Some((_, _, detail)) = rows.get(sel) {
                ui.separator();
                ui.label(RichText::new(*detail).size(crate::theme::text::BODY).color(theme::BONE3));
            }
        });
    });
    chosen
}

pub fn signature_card(ctx: &egui::Context, id: egui::Id, at: egui::Pos2, text: &str) {
    egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(at).interactable(false).show(ctx, |ui| {
        theme::card().show(ui, |ui| {
            ui.set_max_width(520.0);
            ui.label(RichText::new(text).monospace().size(crate::theme::text::BODY).color(theme::BONE2));
        });
    });
}
