use super::{Host, Ide, Level, Peek};
use crate::csharp::server::{Edit, offset};
use crate::ui::dialog::{self, Answer, Dialog};
use crate::ui::theme;
use eframe::egui::{self, Key, RichText, vec2};
use std::path::PathBuf;

pub fn subsequence(query: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    let mut at = text.chars();
    query.to_lowercase().chars().filter(|c| !c.is_whitespace()).all(|q| at.any(|t| t == q))
}

/// Rows of the symbol picker: more are found by typing.
const PICKS: usize = 80;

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
        let Some((file, actions, asked)) = self.actions.clone() else { return };
        let mut run: Option<serde_json::Value> = None;
        let answer = Dialog::new("Quick fixes").show(ctx, |ui, buttons| {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for a in &actions {
                    let title = a.get("title").and_then(|t| t.as_str()).unwrap_or("Fix");
                    if crate::theme::btn_any(ui, title).clicked() {
                        run = Some(a.clone());
                        buttons.pick(Answer::Main);
                    }
                }
            });
        });
        if let Some(a) = run {
            self.run_action(host, &file, &a, asked);
        }
        if !answer.waiting() {
            self.actions = None;
        }
    }

    fn rename_window(&mut self, ctx: &egui::Context, host: &mut dyn Host) {
        let Some(mut to) = self.rename.clone() else { return };
        let answer = dialog::ask_text(ctx, "Rename", &mut to, "New name", "Rename");
        if answer == Answer::Main {
            self.rename_to(host, to.trim());
        }
        self.rename = answer.waiting().then_some(to);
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
        let title = if pk.project { "Symbols in the project" } else { "Symbols in this file" };
        let shown = items.len().min(PICKS);
        let form = Dialog::new(title).main("Open").wide().height(crate::theme::size::CARD_H);
        let answer = form.show(ctx, |ui, buttons| {
            buttons.off_when(shown == 0, "No symbol has that name");
            let r = ui.add(crate::theme::kit::TextEdit::singleline(&mut pk.query).desired_width(f32::INFINITY));
            r.request_focus();
            if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                pk.sel = (pk.sel + 1).min(shown.saturating_sub(1));
            }
            if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                pk.sel = pk.sel.saturating_sub(1);
            }
            let mut picked = ui.input(|i| i.key_pressed(Key::Enter)) && shown > 0;
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for (i, (name, detail, ..)) in items.iter().take(PICKS).enumerate() {
                    let text = if detail.is_empty() { name.clone() } else { format!("{name}   {detail}") };
                    if crate::theme::kit::selectable_label(ui, i == pk.sel, text).clicked() {
                        pk.sel = i;
                        picked = true;
                    }
                }
            });
            if picked {
                buttons.pick(Answer::Main);
            }
        });
        if answer == Answer::Main
            && let Some((_, _, file, line)) = items.get(pk.sel.min(shown.saturating_sub(1)))
        {
            host.jumped();
            if file.as_os_str().is_empty() {
                host.goto_here(*line);
            } else {
                host.open_at(file, *line, 0);
            }
        }
        self.picker = answer.waiting().then_some(pk);
    }

    pub(super) fn preview_window(&mut self, ctx: &egui::Context, host: &mut dyn Host) {
        let Some((mut edits, asked)) = self.rename_preview.clone() else { return };
        let root = host.root();
        let answer = Dialog::new("Check the new names").main("Rename").wide().show(ctx, |ui, buttons| {
            let counts = edits.iter().map(|(_, e)| e.iter().filter(|e| e.ticked != Some(false)).count());
            let (files, n) = counts.filter(|n| *n > 0).fold((0, 0), |(files, all), n| (files + 1, all + n));
            let asks_any = edits.iter().any(|(_, e)| e.iter().any(|e| e.ticked.is_some()));
            buttons.off_when(n == 0, "Tick a place first");
            ui.label(RichText::new(crate::util::text::pl(format!("{n} change(s) in {files} file(s)"))).color(theme::TEXT));
            if asks_any {
                ui.label(RichText::new("Tick the ones that are the same thing").color(theme::TEXT_SECONDARY));
            }
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for (file, list) in &mut edits {
                    let text = host.text_of(file).or_else(|| std::fs::read_to_string(&*file).ok()).unwrap_or_default();
                    let lines: Vec<&str> = text.lines().collect();
                    ui.label(RichText::new(relative(&root, file)).strong().color(theme::TEXT_SECONDARY));
                    // Those the user has to decide about come first, so none is left out.
                    list.sort_by_key(|e| (e.ticked.is_none(), e.from));
                    let asks = list.iter().filter(|e| e.ticked.is_some()).count();
                    for e in list.iter_mut().take(asks.max(30)) {
                        let row = renamed_row(ui, e, lines.get(e.from.0 as usize).copied().unwrap_or(""));
                        match &mut e.ticked {
                            Some(on) => theme::kit::checkbox(ui, on, row).on_hover_text("This may be something else with the same name"),
                            // Under each other, with or without a box.
                            None if asks_any => {
                                let indent = ui.spacing().icon_width + ui.spacing().icon_spacing;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.add_space(indent);
                                    ui.add(egui::Label::new(row).wrap())
                                })
                                .inner
                            }
                            None => ui.label(row),
                        };
                    }
                }
            });
        });
        let shown = edits.clone();
        if answer == Answer::Main {
            let n = self.apply_files(host, edits, &asked);
            if n > 0 {
                host.say(Level::Success, format!("Renamed in {n} file{}", if n == 1 { "" } else { "s" }));
            }
        }
        self.rename_preview = answer.waiting().then_some((shown, asked));
    }
}

/// A line as it will be, in its parts: before the new text, the new text, and after it.
pub(super) fn renamed_line(line: &str, edit: &Edit) -> [String; 3] {
    let at = |col: u32| offset(line, 0, col);
    let (from, to) = (at(edit.from.1), if edit.to.0 == edit.from.0 { at(edit.to.1) } else { line.len() });
    [line[..from].trim_start().into(), edit.text.clone(), line[to.max(from)..].trim_end().into()]
}

/// A row of the rename window: the line's number and the line, with the new name picked out.
fn renamed_row(ui: &egui::Ui, edit: &Edit, line: &str) -> egui::text::LayoutJob {
    let part = |color| egui::TextFormat {
        valign: ui.text_valign(),
        ..egui::TextFormat::simple(egui::FontId::monospace(theme::text::BODY), color)
    };
    let [before, new, after] = renamed_line(line, edit);
    let mut row = egui::text::LayoutJob::default();
    row.append(&format!("{:>5}  {before}", edit.from.0 + 1), 0.0, part(theme::TEXT_MUTED));
    row.append(&new, 0.0, part(theme::TEXT));
    row.append(&after, 0.0, part(theme::TEXT_MUTED));
    row
}

fn show_lines(ui: &mut egui::Ui, p: &Peek) {
    for (i, l) in p.lines.iter().enumerate() {
        let here = p.first + i == p.line;
        ui.label(RichText::new(l).monospace().size(crate::theme::text::BODY).color(if here { theme::TEXT } else { theme::TEXT_MUTED }));
    }
}

// The list of suggestions, the call hint and the signature card are in crates/code/src/suggest.rs.
