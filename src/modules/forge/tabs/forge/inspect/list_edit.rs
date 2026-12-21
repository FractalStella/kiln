use crate::theme;
use eframe::egui;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Literal {
    pub head: String,
    pub items: Vec<String>,
    pub tail: String,
    pub keyed: bool,
}

pub(crate) fn split_top(text: &str, separator: char) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for c in text.chars() {
        if let Some(open) = quote {
            current.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == open {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return None;
        }
        if c == separator && depth == 0 {
            parts.push(std::mem::take(&mut current).trim().to_string());
        } else {
            current.push(c);
        }
    }
    if depth != 0 || quote.is_some() {
        return None;
    }
    let last = current.trim();
    if !last.is_empty() {
        parts.push(last.to_string());
    }
    Some(parts)
}

pub(crate) fn read(text: &str) -> Option<Literal> {
    let text = text.trim();
    let open = match text.chars().last()? {
        ']' => '[',
        '}' => '{',
        ')' => '(',
        _ => return None,
    };
    let mut start = text.find(open)?;
    let mut end = text.len() - 1;
    if open == '(' {
        let inner = text[start + 1..end].trim();
        if inner.starts_with('[') && inner.ends_with(']') {
            start = text.find("([")? + 1;
            end = text.rfind(']')?;
        } else if inner.starts_with('{') && inner.ends_with('}') {
            start = text.find("({")? + 1;
            end = text.rfind('}')?;
        }
    } else if text[..start].ends_with("Array") {
        start = text.find("](").map(|i| i + 2).filter(|i| text[*i..].starts_with(open)).unwrap_or(start);
    }
    let items = split_top(&text[start + 1..end], ',')?;
    let keyed = text[start..].starts_with('{');
    Some(Literal { head: text[..=start].to_string(), items, tail: text[end..].to_string(), keyed })
}

pub(crate) fn write(literal: &Literal) -> String {
    format!("{}{}{}", literal.head, literal.items.join(", "), literal.tail)
}

pub(crate) fn pair(item: &str) -> (String, String) {
    match split_top(item, ':') {
        Some(parts) if parts.len() >= 2 => (parts[0].clone(), parts[1..].join(":")),
        _ => (item.to_string(), String::new()),
    }
}

fn blank_for(literal: &Literal) -> String {
    let like = literal.items.last().map(|s| if literal.keyed { pair(s).1 } else { s.clone() });
    let value = match like.as_deref() {
        Some(v) if v.starts_with('"') => "\"\"".to_string(),
        Some("true" | "false") => "false".to_string(),
        Some(v) if v.parse::<i64>().is_ok() => "0".to_string(),
        Some(v) if v.parse::<f64>().is_ok() => "0.0".to_string(),
        Some(v) => v.to_string(),
        None => {
            if literal.head.contains("String") {
                "\"\"".to_string()
            } else if literal.head.contains("Vector2") {
                "Vector2(0, 0)".to_string()
            } else if literal.head.contains("Vector3") {
                "Vector3(0, 0, 0)".to_string()
            } else if literal.head.contains("Color") {
                "Color(1, 1, 1, 1)".to_string()
            } else {
                "0".to_string()
            }
        }
    };
    if literal.keyed { format!("\"key{}\": {value}", literal.items.len() + 1) } else { value }
}

/// A full-width, field-looking dropdown (text on the left, ▾ on the right), the way Godot draws its pickers.
pub(crate) fn field_menu(ui: &mut egui::Ui, text: &str, add: impl FnOnce(&mut egui::Ui)) -> egui::Response {
    let width = ui.available_width().max(60.0);
    let button = crate::theme::kit::Button::new(egui::RichText::new(text).size(crate::theme::text::BODY))
        .right_text(egui::RichText::new("▾").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED))
        .min_size(egui::vec2(width, theme::ROW_H - 4.0))
        .fill(theme::FIELD)
        .corner_radius(2.0)
        .truncate();
    crate::theme::kit::MenuButton::from_button(button)
        .config(egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside))
        .ui(ui, |ui| {
            ui.set_min_width(width.max(200.0));
            add(ui)
        })
        .0
}

pub(crate) fn editor_with(ui: &mut egui::Ui, id: egui::Id, label: &str, text: &str, choices: &[String]) -> Option<String> {
    let mut literal = read(text)?;
    let before = literal.clone();
    let count = literal.items.len();
    let title = format!(
        "{count} {}",
        if literal.keyed {
            "entries"
        } else if count == 1 {
            "item"
        } else {
            "items"
        }
    );
    let kind: String = text.split('(').next().unwrap_or("").trim().to_string();
    let kind = if kind.is_empty() { if literal.keyed { "Dictionary".to_string() } else { "Array".to_string() } } else { kind };
    let _ = title;
    field_menu(ui, &format!("{kind} (size {count})"), |ui| {
        ui.set_min_width(300.0);
        egui::ScrollArea::vertical().id_salt(id.with("list")).max_height(280.0).show(ui, |ui| {
            let mut remove = None;
            let mut swap = None;
            for i in 0..literal.items.len() {
                ui.horizontal(|ui| {
                    let field = |ui: &mut egui::Ui, value: &mut String, salt: usize, wide: f32| {
                        let key = id.with(("item", i, salt));
                        let mut typed: String = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| value.clone());
                        let shown = ui.add(crate::theme::kit::TextEdit::singleline(&mut typed).desired_width(wide));
                        let named = theme::named(shown, &format!("{label} {i}"));
                        if named.lost_focus() {
                            *value = typed.trim().to_string();
                            ui.data_mut(|d| d.remove::<String>(key));
                        } else if named.has_focus() {
                            ui.data_mut(|d| d.insert_temp(key, typed));
                        }
                    };
                    if literal.keyed {
                        let (mut k, mut v) = pair(&literal.items[i]);
                        field(ui, &mut k, 0, 90.0);
                        field(ui, &mut v, 1, 130.0);
                        let joined = format!("{k}: {v}");
                        if pair(&literal.items[i]) != (k, v) {
                            literal.items[i] = joined;
                        }
                    } else {
                        ui.label(egui::RichText::new(i.to_string()).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                        field(ui, &mut literal.items[i], 0, if choices.is_empty() { 200.0 } else { 176.0 });
                        if !choices.is_empty() {
                            crate::theme::kit::menu_button(ui, "▾", |ui| {
                                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                                    if crate::theme::btn(ui, "<empty>").clicked() {
                                        literal.items[i] = "null".to_string();
                                        ui.close();
                                    }
                                    for c in choices {
                                        if crate::theme::btn_any(ui, c).clicked() {
                                            literal.items[i] = format!("Resource(\"{c}\")");
                                            ui.close();
                                        }
                                    }
                                });
                            });
                        }
                        if i > 0 && theme::sbtn(ui, "↑").on_hover_text("Move up").clicked() {
                            swap = Some(i);
                        }
                    }
                    if theme::sbtn(ui, "×").on_hover_text("Remove").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = swap {
                literal.items.swap(i, i - 1);
            }
            if let Some(i) = remove {
                literal.items.remove(i);
            }
        });
        if crate::theme::btn(ui, "+ Add").clicked() {
            let next = if choices.is_empty() { blank_for(&literal) } else { "null".to_string() };
            literal.items.push(next);
        }
    });
    (literal != before).then(|| write(&literal))
}

pub(crate) fn flag_names(hint: &str) -> Vec<(String, i64)> {
    let mut bit = 1i64;
    hint.split(',')
        .filter(|part| !part.trim().is_empty())
        .map(|part| {
            let (name, value) = match part.rsplit_once(':') {
                Some((name, value)) => (name.to_string(), value.trim().parse().unwrap_or(bit)),
                None => (part.to_string(), bit),
            };
            bit <<= 1;
            (name, value)
        })
        .collect()
}

pub(crate) fn flags_editor(ui: &mut egui::Ui, value: i64, names: &[(String, i64)]) -> Option<i64> {
    let mut now = value;
    let chosen: Vec<&str> = names.iter().filter(|f| f.1 != 0 && value & f.1 == f.1).map(|f| f.0.as_str()).collect();
    let title = if chosen.is_empty() { "None".to_string() } else { chosen.join(", ") };
    let short: String = if title.chars().count() > 28 { format!("{}…", title.chars().take(27).collect::<String>()) } else { title };
    field_menu(ui, &short, |ui| {
        for (name, bits) in names {
            let mut on = *bits != 0 && now & bits == *bits;
            if crate::theme::kit::checkbox(ui, &mut on, name).changed() {
                now = if on { now | bits } else { now & !bits };
            }
        }
    });
    (now != value).then_some(now)
}

pub(crate) fn layers_editor(ui: &mut egui::Ui, value: i64) -> Option<i64> {
    let mut now = value;
    let on: Vec<String> = (0..32).filter(|i| value & (1i64 << i) != 0).map(|i| (i + 1).to_string()).collect();
    let title = match on.len() {
        0 => "No layers".to_string(),
        1..=6 => format!("Layers {}", on.join(", ")),
        n => format!("{n} layers"),
    };
    field_menu(ui, &title, |ui| {
        egui::Grid::new("layer_bits").spacing(egui::vec2(2.0, 2.0)).show(ui, |ui| {
            for i in 0..32 {
                let bit = 1i64 << i;
                if ui.add_sized([28.0, 22.0], crate::theme::kit::Button::selectable(now & bit != 0, (i + 1).to_string())).clicked() {
                    now ^= bit;
                }
                if i % 8 == 7 {
                    ui.end_row();
                }
            }
        });
    });
    (now != value).then_some(now)
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/inspect/list_edit/list_edit.rs"]
mod tests;
