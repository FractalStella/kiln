use super::{Host, Ide, Level, Peek};
use crate::ui::theme;
use crate::ui::window;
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
        window::Window::new("Quick fixes").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).show(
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
        window::Window::new("Rename").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, [0.0, 80.0]).show(ctx, |ui| {
            theme::dialog_look(ui);
            let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut to).desired_width(280.0));
            r.request_focus();
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                go = true;
            }
            ui.horizontal(|ui| {
                if ui.add(crate::theme::kit::Button::new("Rename").fill(theme::ACCENT_FILL)).clicked() {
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
                    ui.label(RichText::new(format!("{name}:{}", p.line + 1)).color(theme::TEXT_SECONDARY));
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
        window::Window::new(title)
            .min_height(crate::theme::size::CARD_H)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0))
            .show(ctx, |ui| {
                theme::dialog_look(ui);
                let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut pk.query).desired_width(480.0));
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
                        if crate::theme::kit::selectable_label(ui, i == pk.sel, text).clicked() || (enter && i == pk.sel) {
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
        window::Window::new("Rename").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0)).show(
            ctx,
            |ui| {
                theme::dialog_look(ui);
                let n: usize = edits.iter().map(|(_, e)| e.len()).sum();
                ui.label(RichText::new(format!("{n} changes in {} files", edits.len())).color(theme::TEXT));
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for (file, list) in &edits {
                        let text = host.text_of(file).or_else(|| std::fs::read_to_string(file).ok()).unwrap_or_default();
                        let lines: Vec<&str> = text.lines().collect();
                        ui.label(RichText::new(relative(&root, file)).strong().color(theme::TEXT_SECONDARY));
                        for e in list.iter().take(30) {
                            let l = lines.get(e.from.0 as usize).map(|l| l.trim()).unwrap_or("");
                            ui.label(
                                RichText::new(format!("{:>5}  {l}", e.from.0 + 1))
                                    .monospace()
                                    .size(crate::theme::text::BODY)
                                    .color(theme::TEXT_MUTED),
                            );
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if ui.add(crate::theme::kit::Button::new("Apply").fill(theme::ACCENT_FILL)).clicked() {
                        apply = true;
                    }
                    if crate::theme::btn(ui, "Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            },
        );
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
        ui.label(RichText::new(l).monospace().size(crate::theme::text::BODY).color(if here { theme::TEXT } else { theme::TEXT_MUTED }));
    }
}

pub fn kind_colour(kind: char) -> egui::Color32 {
    match kind {
        'f' | 'm' => theme::TEXT_SECONDARY,
        'p' | 'v' => theme::TEXT,
        's' => theme::GROUP_7,
        't' => theme::GROUP_6,
        'k' => theme::GROUP_2,
        _ => theme::TEXT_SECONDARY,
    }
}

pub fn completion_window(sel: usize, len: usize) -> std::ops::Range<usize> {
    let from = sel.saturating_sub(5);
    from..(from + 10).min(len)
}

/// The icon and the short kind word shown on a completion row.
pub fn kind_mark(kind: char) -> (&'static str, &'static str) {
    match kind {
        'f' => ("effect", "func"),
        'm' => ("effect", "method"),
        'p' => ("box", "property"),
        'v' => ("box", "var"),
        's' => ("trigger", "signal"),
        't' => ("obj", "type"),
        'k' => ("key", "keyword"),
        _ => ("text", ""),
    }
}

/// The completion list under the caret: a kind icon in its colour, the name, the kind at the right and the picked
/// row's detail under a line. Returns the clicked row.
pub fn completion_popup(ctx: &egui::Context, id: egui::Id, at: egui::Pos2, rows: &[(char, &str, &str)], sel: usize) -> Option<usize> {
    use theme::size;
    let mut chosen = None;
    egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
        theme::card().inner_margin(egui::Margin::same(size::GAP_S as i8)).show(ui, |ui| {
            let mono = egui::FontId::monospace(theme::text::PANEL);
            let small = egui::FontId::proportional(theme::text::SMALL);
            let shown = completion_window(sel, rows.len());
            let measure = |t: &str, f: &egui::FontId| ui.painter().layout_no_wrap(t.to_string(), f.clone(), theme::TEXT).size().x;
            let name_w = shown.clone().map(|k| measure(rows[k].1, &mono)).fold(0.0, f32::max);
            let kind_w = shown.clone().map(|k| measure(kind_mark(rows[k].0).1, &small)).fold(0.0, f32::max);
            let width = size::GAP_M + size::ICON + size::GAP_M + name_w + size::GAP_L + kind_w + size::GAP_M;
            ui.spacing_mut().item_spacing.y = 0.0;
            for k in shown {
                let (kind, label, _) = rows[k];
                let (glyph, word) = kind_mark(kind);
                let (row, resp) = ui.allocate_exact_size(vec2(width, size::CONTROL), egui::Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, k == sel, label));
                let p = ui.painter();
                if k == sel {
                    let (fill, bar) = theme::selected_row_rects(row, row.left(), row.right());
                    p.rect_filled(fill, size::SPLIT, theme::SELECTED);
                    p.rect_filled(bar, size::SPLIT, theme::TEXT_SECONDARY);
                } else if resp.hovered() {
                    p.rect_filled(row, size::SPLIT, theme::HOVER);
                }
                let mut x = row.left() + size::GAP_M;
                theme::glyph(p, glyph, egui::pos2(x + size::ICON / 2.0, row.center().y), kind_colour(kind));
                x += size::ICON + size::GAP_M;
                let text = if k == sel { theme::TEXT } else { theme::TEXT_SECONDARY };
                p.text(egui::pos2(x, row.center().y), egui::Align2::LEFT_CENTER, label, mono.clone(), text);
                p.text(
                    egui::pos2(row.right() - size::GAP_M, row.center().y),
                    egui::Align2::RIGHT_CENTER,
                    word,
                    small.clone(),
                    theme::TEXT_MUTED,
                );
                if resp.clicked() {
                    chosen = Some(k);
                }
            }
            if let Some((_, _, detail)) = rows.get(sel).filter(|r| !r.2.is_empty()) {
                ui.add_space(size::GAP_S);
                let (line, _) = ui.allocate_exact_size(vec2(width, size::SPLIT / 2.0), egui::Sense::hover());
                ui.painter().rect_filled(line, 0.0, theme::SEPARATOR);
                ui.add_space(size::GAP_S);
                ui.horizontal(|ui| {
                    ui.add_space(size::GAP_M);
                    ui.set_max_width(width - size::GAP_M * 2.0);
                    ui.add(
                        egui::Label::new(RichText::new(*detail).font(egui::FontId::monospace(theme::text::SMALL)).color(theme::TEXT_MUTED))
                            .wrap(),
                    );
                });
                ui.add_space(size::GAP_S);
            }
        });
    });
    chosen
}

/// The call being typed, over the caret line, with the parameter the caret is in picked out.
pub fn call_hint(ctx: &egui::Context, id: egui::Id, above: egui::Pos2, (before, active, after): (&str, &str, &str)) {
    let gap = egui::vec2(0.0, theme::size::GAP_S);
    let area = egui::Area::new(id).order(egui::Order::Foreground).pivot(egui::Align2::LEFT_BOTTOM);
    area.fixed_pos(above - gap).interactable(false).show(ctx, |ui| {
        theme::card().inner_margin(egui::Margin::symmetric(theme::size::GAP_M as i8, theme::size::GAP_S as i8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let part = |text: &str| RichText::new(text).font(egui::FontId::monospace(theme::text::PANEL));
                ui.label(part(before).color(theme::TEXT_SECONDARY));
                ui.label(part(active).strong().color(theme::ACCENT));
                ui.label(part(after).color(theme::TEXT_SECONDARY));
            });
        });
    });
}

pub fn signature_card(ctx: &egui::Context, id: egui::Id, at: egui::Pos2, text: &str) {
    egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(at).interactable(false).show(ctx, |ui| {
        theme::card().inner_margin(egui::Margin::symmetric(theme::size::GAP_M as i8, theme::size::GAP_S as i8)).show(ui, |ui| {
            ui.set_max_width(ui.ctx().content_rect().width() / 2.0);
            ui.label(RichText::new(text).font(egui::FontId::monospace(theme::text::PANEL)).color(theme::TEXT_SECONDARY));
        });
    });
}
