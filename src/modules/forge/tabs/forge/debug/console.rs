use super::*;
use eframe::egui::{Color32, RichText};

#[derive(Clone, Copy, PartialEq)]
enum Level {
    Info,
    Warn,
    Error,
}

fn level_of(line: &str) -> Level {
    if line.contains("ERROR") {
        Level::Error
    } else if line.contains("WARNING") {
        Level::Warn
    } else {
        Level::Info
    }
}

pub(super) fn source_of(line: &str) -> Option<(String, u32)> {
    let start: usize = line.find("res://")?;
    let rest: &str = &line[start..];
    let end: usize = rest.find(|letter: char| letter.is_whitespace() || letter == ')' || letter == '"').unwrap_or(rest.len());
    let token: &str = &rest[..end];
    let (path, number): (&str, &str) = token.rsplit_once(':')?;
    let line_number: u32 = number.trim_end_matches(|letter: char| !letter.is_ascii_digit()).parse().ok()?;
    Some((path.to_string(), line_number))
}

const TRACE: &str = "[trace] ";

type LineMaps = std::sync::Mutex<HashMap<PathBuf, (std::time::SystemTime, std::sync::Arc<Vec<u32>>)>>;
static LINE_MAPS: std::sync::LazyLock<LineMaps> = std::sync::LazyLock::new(Default::default);

pub(super) fn written_source(project: &Path, res: &str, line: u32) -> Option<(String, u32)> {
    let ember = format!("{}.kn", res.strip_suffix(".gd")?);
    let file = project.join(ember.trim_start_matches("res://"));
    let changed = std::fs::metadata(&file).ok()?.modified().ok()?;
    let mut maps = LINE_MAPS.lock().unwrap_or_else(|e| e.into_inner());
    let map = match maps.get(&file) {
        Some((at, map)) if *at == changed => map.clone(),
        _ => {
            let text = std::fs::read_to_string(&file).ok()?;
            let map = std::sync::Arc::new(crate::ember::compile(&text, crate::ember::detect(&text)).ok()?.1);
            maps.insert(file, (changed, map.clone()));
            map
        }
    };
    let at = *map.get(line.checked_sub(1)? as usize)?;
    Some((ember, at + 1))
}

pub(super) fn is_continuation(line: &str) -> bool {
    let trimmed: &str = line.trim_start();
    (line.starts_with(char::is_whitespace)
        && (trimmed.starts_with("at:") || trimmed.starts_with("GDScript backtrace") || trimmed.starts_with('[')))
        || trimmed.starts_with("<GDScript")
        || trimmed.starts_with("<C++")
}

pub(super) fn group(lines: &[String]) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if is_continuation(line) {
            if let Some(last) = out.last_mut() {
                if level_of(&last[0]) != Level::Info || line.trim_start().starts_with(TRACE) {
                    last.push(line.clone());
                    continue;
                }
            }
        }
        out.push(vec![line.clone()]);
    }
    out
}

pub(super) fn group_source(lines: &[String]) -> Option<(String, u32)> {
    lines.iter().skip(1).find_map(|line| source_of(line)).or_else(|| lines.first().and_then(|line| source_of(line)))
}

#[cfg(test)]
pub(super) fn collapse(lines: &[String]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for line in lines {
        match out.last_mut() {
            Some((last, count)) if last == line => *count += 1,
            _ => out.push((line.clone(), 1)),
        }
    }
    out
}

type OutKey = ((usize, u64), bool, [bool; 4], String);

thread_local! {
    static OUT_CACHE: std::cell::RefCell<Option<(OutKey, std::rc::Rc<Vec<Row>>, [usize; 3])>> = const { std::cell::RefCell::new(None) };
}

struct Row {
    lines: Vec<String>,
    count: usize,
    later: usize,
    nth: usize,
}

fn later_repeats(groups: Vec<Vec<String>>) -> Vec<Row> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Row> = Vec::with_capacity(groups.len());
    for lines in groups.into_iter().rev() {
        let mut later: usize = 0;
        for (at, line) in lines.iter().enumerate().rev() {
            if at == 0 {
                later = seen.get(line).copied().unwrap_or(0);
            }
            *seen.entry(line.clone()).or_insert(0) += 1;
        }
        out.push(Row { lines, count: 1, later, nth: 0 });
    }
    out.reverse();
    let mut before: HashMap<String, usize> = HashMap::new();
    for row in &mut out {
        let count = before.entry(row.lines[0].clone()).or_insert(0);
        row.nth = *count;
        *count += 1;
    }
    out
}

fn collapse_groups(rows: Vec<Row>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    // Errors and warnings fold wherever they repeat, so an engine error that alternates with another is still one line.
    // Plain messages fold only when they follow each other: their order is what the game printed.
    let mut seen: HashMap<Vec<String>, usize> = HashMap::new();
    for row in rows {
        let before = if level_of(&row.lines[0]) == Level::Info {
            out.len().checked_sub(1).filter(|at| out[*at].lines == row.lines)
        } else {
            seen.get(&row.lines).copied()
        };
        match before {
            Some(at) => out[at].count += row.count,
            None => {
                seen.insert(row.lines.clone(), out.len());
                out.push(row);
            }
        }
    }
    out
}

fn plain_message(line: &str) -> &str {
    if line.starts_with("Godot Engine v") {
        return "The engine started";
    }
    let mut text = line.trim();
    for prefix in ["SCRIPT ERROR: ", "USER SCRIPT ERROR: ", "USER ERROR: ", "USER WARNING: ", "ERROR: ", "WARNING: "] {
        if let Some(rest) = text.strip_prefix(prefix) {
            text = rest.trim_start();
        }
    }
    text
}

fn level_mark(painter: &egui::Painter, level: Level, c: egui::Pos2) {
    let colour = level_colour(level);
    let stroke = egui::Stroke::new(1.3, colour);
    match level {
        Level::Info => {
            painter.circle_stroke(c, 5.5, stroke);
            painter.line_segment([c + egui::vec2(0.0, -0.5), c + egui::vec2(0.0, 2.8)], stroke);
            painter.circle_filled(c + egui::vec2(0.0, -2.8), 0.9, colour);
        }
        Level::Warn => {
            painter.add(egui::Shape::closed_line(
                vec![c + egui::vec2(0.0, -6.0), c + egui::vec2(6.5, 5.0), c + egui::vec2(-6.5, 5.0)],
                stroke,
            ));
            painter.line_segment([c + egui::vec2(0.0, -2.0), c + egui::vec2(0.0, 1.4)], stroke);
            painter.circle_filled(c + egui::vec2(0.0, 3.2), 0.8, colour);
        }
        Level::Error => {
            painter.circle_stroke(c, 5.8, stroke);
            for (x, y) in [(1.0, 1.0), (1.0, -1.0)] {
                painter.line_segment([c + egui::vec2(-2.4 * x, -2.4 * y), c + egui::vec2(2.4 * x, 2.4 * y)], stroke);
            }
        }
    }
}

fn level_colour(level: Level) -> Color32 {
    match level {
        Level::Info => theme::TEXT_MUTED,
        Level::Warn => theme::DECORATION,
        Level::Error => theme::DANGER,
    }
}

fn count_pill(ui: &mut egui::Ui, on: &mut bool, level: Level, count: usize, name: &str) {
    let font = egui::FontId::new(crate::theme::text::BODY, theme::semibold());
    let text = count.to_string();
    let width = ui.painter().layout_no_wrap(text.clone(), font.clone(), theme::TEXT).size().x + 36.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 25.0), egui::Sense::click());
    let selected = *on;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, format!("{name} {count}")));
    let edge = if selected && level != Level::Info && count > 0 { level_colour(level).gamma_multiply(0.7) } else { theme::SEPARATOR };
    ui.painter().rect(
        rect,
        12.5,
        if selected { theme::DOCK } else { Color32::TRANSPARENT },
        egui::Stroke::new(1.0, edge),
        egui::StrokeKind::Inside,
    );
    level_mark(ui.painter(), level, egui::pos2(rect.left() + 15.0, rect.center().y));
    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        if selected { theme::TEXT } else { theme::TEXT_MUTED },
    );
    if response.on_hover_text(format!("{} {}", if selected { "Hide" } else { "Show" }, name.to_lowercase())).clicked() {
        *on = !*on;
    }
}

impl Engine {
    pub(super) fn output_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        self.output_view(ui, acts, false);
    }

    pub(super) fn output_view(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, tabbed: bool) {
        // Unlimited logs: the grouped rows are rebuilt only when the log or a filter changed, not every frame.
        let needle = self.xf.x.out_find.trim().to_lowercase();
        let signature: (usize, u64) = self
            .host
            .as_ref()
            .and_then(|host| {
                host.log.lock().ok().map(|log| {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    log.last().hash(&mut h);
                    (log.len(), h.finish())
                })
            })
            .unwrap_or((0, 0));
        let key: OutKey = (
            signature,
            self.xf.x.ep.prefs.show_known_godot_messages,
            [self.xf.x.out_info, self.xf.x.out_warn, self.xf.x.out_err, self.xf.x.out_collapse],
            needle.clone(),
        );
        let cached = OUT_CACHE.with(|c| c.borrow().as_ref().filter(|(k, _, _)| *k == key).map(|(_, r, n)| (r.clone(), *n)));
        let (rows, counts): (std::rc::Rc<Vec<Row>>, [usize; 3]) = match cached {
            Some(hit) => hit,
            None => {
                let all: Vec<String> = self.visible_log();
                let groups: Vec<Vec<String>> = group(&all);
                let mut counts: [usize; 3] = [0, 0, 0];
                for g in &groups {
                    counts[level_of(&g[0]) as usize] += 1;
                }
                let shown: Vec<Row> = later_repeats(groups)
                    .into_iter()
                    .filter(|g| match level_of(&g.lines[0]) {
                        Level::Info => self.xf.x.out_info,
                        Level::Warn => self.xf.x.out_warn,
                        Level::Error => self.xf.x.out_err,
                    })
                    .filter(|g| needle.is_empty() || g.lines.iter().any(|line| line.to_lowercase().contains(&needle)))
                    .collect();
                let rows: Vec<Row> = if self.xf.x.out_collapse { collapse_groups(shown) } else { shown };
                let rows = std::rc::Rc::new(rows);
                OUT_CACHE.with(|c| *c.borrow_mut() = Some((key, rows.clone(), counts)));
                (rows, counts)
            }
        };
        let one_row = ui.available_width() >= if tabbed { 760.0 } else { 440.0 };
        let toolbar = |this: &mut Engine, ui: &mut egui::Ui| {
            if theme::quiet_button(ui, "Clear", "Empty this list").clicked() {
                if let Some(host) = &this.host {
                    if let Ok(mut log) = host.log.lock() {
                        log.clear();
                    }
                }
            }
            crate::theme::kit::menu_button(ui, "⋯", |ui| {
                crate::ui::menu::check(ui, &mut this.xf.x.out_collapse, "Fold repeats");
                this.break_on_errors_toggle(ui);
                if crate::ui::menu::item(ui, "duplicate", "Copy everything").clicked() {
                    ui.ctx().copy_text(this.visible_log().join("\n"));
                    ui.close();
                }
            })
            .response
            .on_hover_text("Fold repeats, break on errors, copy everything");
            let room = (ui.available_width() - 190.0).clamp(90.0, 230.0);
            ui.add(crate::theme::kit::TextEdit::singleline(&mut this.xf.x.out_find).hint_text("Search messages").desired_width(room));
            count_pill(ui, &mut this.xf.x.out_err, Level::Error, counts[2], "Errors");
            count_pill(ui, &mut this.xf.x.out_warn, Level::Warn, counts[1], "Warnings");
            count_pill(ui, &mut this.xf.x.out_info, Level::Info, counts[0], "Messages");
        };
        if one_row {
            ui.horizontal(|ui| {
                if tabbed {
                    self.sub_tabs(ui);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| toolbar(self, ui));
            });
        } else {
            if tabbed {
                self.sub_tabs(ui);
            }
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| toolbar(self, ui));
            });
        }
        ui.add_space(4.0);
        ui.set_min_height(ui.available_height());
        let hidden = self.hidden_messages();
        if hidden > 0 {
            ui.horizontal(|ui| {
                let words = format!("{hidden} known engine message{} hidden", if hidden == 1 { "" } else { "s" });
                ui.label(egui::RichText::new(words).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                if crate::theme::btn_icon(ui, "eye", crate::theme::glyph_tint("eye"), "Show them")
                    .on_hover_text("Also in Settings > Editor")
                    .clicked()
                {
                    self.xf.x.ep.prefs.show_known_godot_messages = true;
                }
            });
        }
        let project: PathBuf = self.project().unwrap_or_default();
        if rows.is_empty() {
            crate::forge_ui::empty(
                ui,
                "text",
                if needle.is_empty() { "No messages" } else { "Nothing matches" },
                if needle.is_empty() { "" } else { "Check the search box and the three counters." },
            );
            return;
        }
        let opened_id = ui.scope_id().with("out_open");
        let mut opened: Option<String> = ui.data(|d| d.get_temp(opened_id));
        egui::Frame::NONE.fill(theme::BACKGROUND).corner_radius(6).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("eng_out").stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let mono = egui::FontId::monospace(crate::theme::text::BODY);
                for (index, Row { lines, count, later, nth }) in rows.iter().enumerate() {
                    let level: Level = level_of(&lines[0]);
                    let key = format!("{nth}\u{2}{}", lines[0]);
                    let expanded = opened.as_ref() == Some(&key);
                    let (rect, row) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 25.0), egui::Sense::click());
                    let source: Option<(String, u32)> = group_source(lines)
                        .filter(|_| ui.is_rect_visible(rect))
                        .map(|(p, n)| written_source(&project, &p, n).unwrap_or((p, n)));
                    let text = plain_message(&lines[0]).to_string();
                    row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
                    let shade = match level {
                        Level::Error => Some(theme::a(theme::DANGER, 26)),
                        Level::Warn => Some(theme::a(theme::DECORATION, 16)),
                        Level::Info => None,
                    };
                    if ui.is_rect_visible(rect) {
                        let painter = ui.painter();
                        if let Some(shade) = shade {
                            painter.rect_filled(rect, 0.0, shade);
                        }
                        if row.hovered() {
                            painter.rect_filled(rect, 0.0, theme::a(crate::theme::TEXT, 8));
                        }
                        painter.hline(rect.x_range(), rect.bottom() - 0.5, egui::Stroke::new(1.0, theme::a(theme::SEPARATOR, 120)));
                        let time = super::host::stamp_of(&lines[0], *later).map(|seconds| format!("{seconds:.1}s")).unwrap_or_default();
                        painter.text(
                            egui::pos2(rect.left() + 8.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            time,
                            egui::FontId::monospace(crate::theme::text::SMALL),
                            theme::TEXT_MUTED,
                        );
                        level_mark(painter, level, egui::pos2(rect.left() + 66.0, rect.center().y));
                    }
                    let mut right = rect.right() - 8.0;
                    if let Some((path, number)) = &source {
                        let name = path.rsplit('/').next().unwrap_or(path);
                        let label = theme::elide(ui.painter(), &format!("{name} : {number}"), &mono, (rect.width() * 0.3).max(70.0), true);
                        let width = ui.painter().layout_no_wrap(label.clone(), mono.clone(), theme::INFO).size().x;
                        let spot = egui::Rect::from_min_max(egui::pos2(right - width, rect.top()), egui::pos2(right, rect.bottom()));
                        let link = crate::theme::kit::name(
                            ui,
                            ui.interact(spot, ui.scope_id().with(("out_link", index)), egui::Sense::click()),
                            "Open at line",
                        )
                        .on_hover_text(format!("Open {path} at line {number}"))
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let used = ui.painter().text(
                            egui::pos2(right, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            label,
                            mono.clone(),
                            if link.hovered() { theme::TEXT } else { theme::INFO },
                        );
                        ui.painter().hline(used.x_range(), used.bottom() - 0.5, egui::Stroke::new(1.0, theme::a(theme::INFO, 110)));
                        if link.clicked() {
                            acts.push(Act::OpenAt(project.join(path.trim_start_matches("res://")), number.saturating_sub(1), 0));
                        }
                        right -= width + 14.0;
                    }
                    if *count > 1 {
                        let used = ui.painter().text(
                            egui::pos2(right, rect.center().y),
                            egui::Align2::RIGHT_CENTER,
                            format!("×{count}"),
                            mono.clone(),
                            theme::ACCENT,
                        );
                        right = used.left() - 12.0;
                    }
                    let room = (right - (rect.left() + 82.0)).max(20.0);
                    let short = theme::elide(ui.painter(), &text, &mono, room, false);
                    ui.painter().text(
                        egui::pos2(rect.left() + 82.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        short,
                        mono.clone(),
                        if level == Level::Info { theme::TEXT_SECONDARY } else { theme::TEXT },
                    );
                    let row = row.on_hover_text(if lines.len() > 1 {
                        format!("Click to see where it came from ({} more lines)", lines.len() - 1)
                    } else {
                        "Click to see the whole message".to_string()
                    });
                    crate::ui::menu::right_click(&row, |ui| {
                        if crate::ui::menu::item(ui, "duplicate", "Copy this message").clicked() {
                            ui.ctx().copy_text(lines.join("\n"));
                            ui.close();
                        }
                    });
                    if row.clicked() {
                        opened = if expanded { None } else { Some(key.clone()) };
                    }
                    if expanded {
                        egui::Frame::NONE.inner_margin(egui::Margin { left: 82, right: 8, top: 3, bottom: 6 }).show(ui, |ui| {
                            for line in lines {
                                let at = source_of(line);
                                let mapped = at.as_ref().and_then(|(p, n)| written_source(&project, p, *n));
                                if let Some((path, number)) =
                                    mapped.clone().or(at.clone()).filter(|_| level == Level::Info || is_continuation(line))
                                {
                                    let name = line.trim_start().trim_start_matches(TRACE).trim_start_matches("at: ");
                                    let text = match &mapped {
                                        Some((kn, k)) => format!("{name}\n    written in {kn}:{k}"),
                                        None => name.to_string(),
                                    };
                                    let link = ui
                                        .add(
                                            egui::Label::new(RichText::new(text).font(mono.clone()).color(theme::INFO))
                                                .wrap()
                                                .sense(egui::Sense::click()),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(format!("Open {path} at line {number}"));
                                    if link.clicked() {
                                        acts.push(Act::OpenAt(
                                            project.join(path.trim_start_matches("res://")),
                                            number.saturating_sub(1),
                                            0,
                                        ));
                                    }
                                    continue;
                                }
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(if line.starts_with("Godot Engine v") {
                                            "The engine started"
                                        } else {
                                            line.trim_start()
                                        })
                                        .font(mono.clone())
                                        .color(theme::TEXT_SECONDARY),
                                    )
                                    .wrap()
                                    .selectable(true),
                                );
                            }
                        });
                    }
                }
            });
        });
        ui.data_mut(|d| match opened {
            Some(text) => {
                d.insert_temp(opened_id, text);
            }
            None => {
                d.remove::<String>(opened_id);
            }
        });
    }
}

pub(super) fn runtime_errors(lines: &[String]) -> Vec<(String, u32, String)> {
    let mut found: Vec<(String, u32, String)> = Vec::new();
    for entry in group(lines) {
        if level_of(&entry[0]) != Level::Error {
            continue;
        }
        let Some((path, line)) = group_source(&entry) else { continue };
        if !path.ends_with(".gd") && !path.ends_with(".em") {
            continue;
        }
        let text = plain_message(&entry[0]).to_string();
        if !found.iter().any(|(p, l, t)| *p == path && *l == line && *t == text) {
            found.push((path, line, text));
        }
    }
    found
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/debug/console/tests.rs"]
mod tests;
