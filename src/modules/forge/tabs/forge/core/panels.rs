use super::*;
use crate::ember::ide as eide;
use eframe::egui::{Rect, Stroke, pos2, vec2};

pub(super) fn open_path(p: &Path) {
    let _ = crate::open_target::open_target(&p.to_string_lossy());
}

fn text_field(ui: &mut egui::Ui, id: egui::Id, cur: &str, multiline: bool) -> Option<String> {
    let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| cur.to_string());
    if !ui.memory(|m| m.has_focus(id)) {
        buf = cur.to_string();
    }
    let r = if multiline {
        egui::ScrollArea::vertical()
            .id_salt(id.with("ml"))
            .max_height(96.0)
            .show(ui, |ui| ui.add(crate::theme::kit::TextEdit::multiline(&mut buf).id(id).desired_width(f32::INFINITY).desired_rows(2)))
            .inner
    } else {
        ui.add(crate::theme::kit::TextEdit::singleline(&mut buf).id(id).desired_width(f32::INFINITY))
    };
    if let Some(name) = ui.data(|d| d.get_temp::<String>(id.with("label"))) {
        theme::named(r.clone(), &name);
    }
    ui.data_mut(|d| d.insert_temp(id, buf.clone()));
    if r.lost_focus() && buf != cur { Some(buf) } else { None }
}

fn vec_parts(s: &str) -> Option<(String, Vec<f32>)> {
    let (name, rest) = s.split_once('(')?;
    let inner = rest.strip_suffix(')')?;
    let v: Option<Vec<f32>> = inner.split(',').map(|x| x.trim().parse::<f32>().ok()).collect();
    Some((name.trim().to_string(), v?))
}

pub(super) fn unit_of(hint: &str) -> (String, f32) {
    if hint.split(',').any(|part| part.trim() == "radians_as_degrees") {
        return ("°".to_string(), 180.0 / std::f32::consts::PI);
    }
    let suffix: String =
        hint.split(',').find_map(|part| part.trim().strip_prefix("suffix:")).map(|text| format!(" {text}")).unwrap_or_default();
    (suffix, 1.0)
}

pub(super) fn linked_values(values: &mut [f32], changed: usize, before: f32) {
    let now: f32 = values[changed];
    for (index, value) in values.iter_mut().enumerate() {
        if index != changed {
            *value = if before.abs() > 1e-6 { *value * (now / before) } else { now };
        }
    }
}

fn turn_line(ui: &egui::Ui, rect: Rect, degrees: f32, color: Color32) {
    let (left, right, y): (f32, f32, f32) = (rect.left() + 2.0, rect.right() - 2.0, rect.bottom() - 1.0);
    let middle: f32 = (left + right) * 0.5;
    let at: f32 = middle + (degrees / 360.0).clamp(-1.0, 1.0) * (right - left) * 0.5;
    ui.painter().line_segment([pos2(left, y), pos2(right, y)], Stroke::new(1.0, theme::SEPARATOR));
    ui.painter().line_segment([pos2(middle, y), pos2(at, y)], Stroke::new(2.0, color));
}

pub(super) enum Out {
    None,
    Set(String),
    Clear,
    NewRes(String),
    Toggle,
    Tool,
}

pub(super) struct Pk<'a> {
    pub files: &'a [(PathBuf, usize, bool)],
    pub proj: &'a Path,
    pub tree: Option<&'a Value>,
    pub sel: &'a str,
}

pub(super) fn relative_path(from: &str, to: &str) -> String {
    let f: Vec<&str> = if from == "." { vec![] } else { from.split('/').collect() };
    let t: Vec<&str> = if to == "." { vec![] } else { to.split('/').collect() };
    let c = f.iter().zip(&t).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<&str> = vec![".."; f.len() - c];
    parts.extend(&t[c..]);
    if parts.is_empty() { ".".into() } else { parts.join("/") }
}
pub(super) fn class_exts(hs: &str) -> Vec<&'static str> {
    let mut v = vec![];
    for c in hs.split(',') {
        v.extend(match c.trim() {
            "Texture2D" | "Texture" | "CompressedTexture2D" | "ImageTexture" => vec!["png", "jpg", "jpeg", "webp", "svg"],
            "PackedScene" => vec!["tscn", "scn", "glb", "gltf"],
            "AudioStream" => vec!["ogg", "wav", "mp3"],
            "Script" | "GDScript" => vec!["gd"],
            "Font" | "FontFile" => vec!["ttf", "otf", "woff"],
            "Shader" => vec!["gdshader"],
            "Mesh" | "ArrayMesh" => vec!["glb", "tres", "res"],
            "Material" | "ShaderMaterial" | "StandardMaterial3D" => vec!["tres", "res"],
            "Theme" | "StyleBox" | "Resource" => vec!["tres", "res"],
            _ => vec![],
        });
    }
    v
}

pub(super) fn range_of(hint: &str) -> Option<(f64, f64)> {
    let mut parts = hint.split(',');
    let low: f64 = parts.next()?.trim().parse().ok()?;
    let high: f64 = parts.next()?.trim().parse().ok()?;
    (high > low && (high - low) <= 100_000.0).then_some((low, high))
}

/// Godot-style number field: flat, drag sideways to change, click to type, a thin line shows where it sits in its range.
pub(super) fn spin(
    ui: &mut egui::Ui,
    id: egui::Id,
    value: &mut f64,
    range: Option<(f64, f64)>,
    step: f64,
    decimals: usize,
    suffix: &str,
    axis: Option<(&str, Color32)>,
    width: f32,
) -> egui::Response {
    let height = theme::ROW_H - 4.0;
    let edit_id = id.with("spin_edit");
    let editing: Option<String> = ui.data(|d| d.get_temp(edit_id));
    if let Some(mut text) = editing {
        let field = crate::theme::kit::TextEdit::singleline(&mut text)
            .id(id.with("spin_text"))
            .desired_width(width)
            .font(egui::FontId::proportional(crate::theme::text::BODY));
        let mut r = ui.add_sized([width, height], field);
        if ui.data(|d| d.get_temp::<bool>(edit_id.with("fresh"))).unwrap_or(false) {
            r.request_focus();
            // QA-0111: the whole value is selected, so typing replaces it instead of adding to it.
            let text_id = id.with("spin_text");
            let mut state = egui::TextEdit::load_state(ui.ctx(), text_id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::select_all_str(&text)));
            state.store(ui.ctx(), text_id);
            ui.data_mut(|d| d.remove::<bool>(edit_id.with("fresh")));
        }
        let done = r.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter));
        let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if cancel {
            ui.data_mut(|d| d.remove::<String>(edit_id));
        } else if done {
            let clean: String = text.trim().trim_end_matches(suffix.trim()).trim().replace(',', ".");
            if let Ok(mut parsed) = clean.parse::<f64>() {
                if let Some((low, high)) = range {
                    parsed = parsed.clamp(low, high);
                }
                if parsed != *value {
                    *value = parsed;
                    r.mark_changed();
                }
            }
            ui.data_mut(|d| d.remove::<String>(edit_id));
        } else {
            ui.data_mut(|d| d.insert_temp(edit_id, text));
        }
        return r;
    }
    // A fixed id (not the layout's next one) keeps a drag alive when the row around it changes (QA-0110).
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
    let mut resp = ui.interact(rect, id.with("spin_area"), egui::Sense::click_and_drag());
    let p = ui.painter();
    p.rect_filled(rect, 2.0, if resp.hovered() || resp.dragged() { theme::CONTROL } else { theme::FIELD });
    let mut x = rect.left() + 6.0;
    if let Some((letter, colour)) = axis {
        p.text(pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, letter, egui::FontId::proportional(crate::theme::text::SMALL), colour);
        x += 12.0;
    }
    let mut number = format!("{:.*}", decimals, value);
    if number.contains('.') {
        number = number.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if number == "-0" {
        number = "0".into();
    }
    let shown = format!("{number}{suffix}");
    p.text(
        pos2(x, rect.center().y - if range.is_some() { 1.0 } else { 0.0 }),
        egui::Align2::LEFT_CENTER,
        shown,
        egui::FontId::proportional(crate::theme::text::BODY),
        theme::TEXT,
    );
    if let Some((low, high)) = range {
        let t = ((*value - low) / (high - low)).clamp(0.0, 1.0) as f32;
        let y = rect.bottom() - 2.0;
        p.line_segment([pos2(rect.left() + 3.0, y), pos2(rect.right() - 3.0, y)], egui::Stroke::new(2.0, theme::CONTROL));
        p.line_segment(
            [pos2(rect.left() + 3.0, y), pos2(rect.left() + 3.0 + (rect.width() - 6.0) * t, y)],
            egui::Stroke::new(2.0, theme::TEXT_MUTED),
        );
    }
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    let drag_id = id.with("spin_drag");
    if resp.drag_started() {
        ui.data_mut(|d| d.insert_temp(drag_id, (*value, 0.0f64)));
    }
    if resp.dragged() {
        let (start, moved): (f64, f64) = ui.data(|d| d.get_temp(drag_id)).unwrap_or((*value, 0.0));
        let fine = ui.input(|i| i.modifiers.shift);
        let moved = moved + resp.drag_delta().x as f64 * if fine { 0.1 } else { 1.0 };
        ui.data_mut(|d| d.insert_temp(drag_id, (start, moved)));
        let dx = moved;
        let per_pixel = match range {
            Some((low, high)) => (high - low) / (rect.width() as f64).max(1.0),
            None => {
                if step > 0.0 {
                    step
                } else {
                    0.1
                }
            }
        };
        if dx != 0.0 {
            let mut next = start + dx * per_pixel;
            if step > 0.0 {
                next = (next / step).round() * step;
            }
            if let Some((low, high)) = range {
                next = next.clamp(low, high);
            }
            if next != *value {
                *value = next;
                resp.mark_changed();
            }
        }
    } else if resp.clicked() {
        ui.data_mut(|d| {
            d.insert_temp(edit_id, format!("{:.*}", decimals, value));
            d.insert_temp(edit_id.with("fresh"), true);
        });
    }
    resp
}

pub(super) fn resource_field(ui: &mut egui::Ui, name: &str, class: &str, open: bool) -> egui::Response {
    let w = ui.available_width().max(60.0);
    let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(w, theme::ROW_H - 4.0), egui::Sense::click(), "Resource field");
    let p = ui.painter();
    let fill = if resp.hovered() { theme::CONTROL } else { theme::FIELD };
    p.rect_filled(r, 3.0, fill);
    p.rect_stroke(r, 3.0, egui::Stroke::new(1.0, theme::SEPARATOR), egui::StrokeKind::Inside);
    let arrow = if open { "▾" } else { "▸" };
    p.text(
        r.left_center() + vec2(8.0, 0.0),
        egui::Align2::LEFT_CENTER,
        arrow,
        egui::FontId::proportional(crate::theme::text::SMALL),
        theme::TEXT_MUTED,
    );
    let text = if name.is_empty() { "<empty>".to_string() } else { name.to_string() };
    let shown = theme::elide(p, &text, &egui::FontId::proportional(crate::theme::text::BODY), (r.width() - 28.0).max(10.0), false);
    p.text(
        r.left_center() + vec2(22.0, 0.0),
        egui::Align2::LEFT_CENTER,
        shown,
        egui::FontId::proportional(crate::theme::text::BODY),
        if name.is_empty() { theme::TEXT_MUTED } else { theme::TEXT },
    );
    let spoken = format!("{} {}", if open { "Hide" } else { "Show" }, if name.is_empty() { class } else { name });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &spoken));
    resp
}

fn node_pick(ui: &mut egui::Ui, id: egui::Id, pk: &Pk, cur: &str, label: &str, relative: bool, class: &str) -> Option<Option<String>> {
    let mut out: Option<Option<String>> = None;
    let shown = if cur.is_empty() { "Assign…".to_string() } else { cur.to_string() };
    let resp = super::list_edit::field_menu(ui, &shown, |ui| {
        let find_id = id.with("find");
        let mut find: String = ui.data(|d| d.get_temp(find_id)).unwrap_or_default();
        ui.add(crate::theme::kit::TextEdit::singleline(&mut find).hint_text("Filter nodes").desired_width(f32::INFINITY));
        ui.data_mut(|d| d.insert_temp(find_id, find.clone()));
        let all: Vec<(String, String, String)> = pk
            .tree
            .map(|t| {
                tree_nodes(t)
                    .into_iter()
                    .filter_map(|n| {
                        let p = n["p"].as_str()?;
                        Some((p.to_string(), n["n"].as_str().unwrap_or(p).to_string(), n["c"].as_str().unwrap_or("").to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let find = find.to_lowercase();
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for (path, name, kind) in
                all.iter().filter(|(p, n, _)| find.is_empty() || p.to_lowercase().contains(&find) || n.to_lowercase().contains(&find))
            {
                let depth = if path == "." { 0 } else { path.matches('/').count() + 1 };
                let target = if relative { relative_path(pk.sel, path) } else { path.clone() };
                let same_kind = class.is_empty() || kind == class;
                let text = egui::RichText::new(format!("{}{}", "   ".repeat(depth), name)).color(if same_kind {
                    theme::TEXT
                } else {
                    theme::TEXT_MUTED
                });
                if crate::theme::kit::selectable_label(ui, target == cur, text).on_hover_text(format!("{path}  ({kind})")).clicked() {
                    out = Some(Some(target));
                    ui.close();
                }
            }
        });
        if relative {
            ui.separator();
            if let Some(t) = text_field(ui, id, cur, false) {
                out = Some(Some(t));
            }
        }
        if !cur.is_empty() && crate::theme::btn(ui, "Clear").clicked() {
            out = Some(None);
            ui.close();
        }
    });
    theme::named(resp, label);
    out
}

pub(super) fn prop_edit(
    ui: &mut egui::Ui,
    it: &PropItem,
    salt: &str,
    resclasses: &HashMap<String, Vec<String>>,
    want_classes: &mut Option<String>,
    pk: &Pk,
) -> Out {
    let id = egui::Id::unique((salt, &it.n));
    let mut out = Out::None;
    let label: String = it.n.replace('_', " ");
    ui.data_mut(|d| d.insert_temp(id.with("label"), label.clone()));
    match it.t {
        1 => {
            let mut b = it.s == "true";
            if theme::named(crate::theme::kit::checkbox(ui, &mut b, if it.s == "true" { "On" } else { "Off" }), &label).changed() {
                out = Out::Set(b.to_string());
            }
        }
        2 => {
            let cur: i64 = it.s.trim().parse().unwrap_or(0);
            if it.h == 6 && !it.hs.is_empty() {
                if let Some(next) = super::list_edit::flags_editor(ui, cur, &super::list_edit::flag_names(&it.hs)) {
                    out = Out::Set(next.to_string());
                }
            } else if (7..=12).contains(&it.h) || it.h == 37 {
                if let Some(next) = super::list_edit::layers_editor(ui, cur) {
                    out = Out::Set(next.to_string());
                }
            } else if it.h == 1 && range_of(&it.hs).is_some() {
                let mut v = cur as f64;
                let w = ui.available_width().max(40.0);
                let step: f64 = it.hs.split(',').nth(2).and_then(|x| x.trim().parse::<f64>().ok()).filter(|x| *x >= 1.0).unwrap_or(1.0);
                let open_ended = it.hs.contains("or_greater") || it.hs.contains("or_less");
                if theme::named(spin(ui, id, &mut v, range_of(&it.hs).filter(|_| !open_ended), step, 0, "", None, w), &label).changed() {
                    out = Out::Set((v.round() as i64).to_string());
                }
            } else if it.h == 2 && !it.hs.is_empty() {
                let mut idx = 0i64;
                let items: Vec<(String, i64)> = it
                    .hs
                    .split(',')
                    .map(|e| {
                        let (n, v) = e
                            .split_once(':')
                            .map(|(a, b)| (a.to_string(), b.trim().parse().unwrap_or(idx)))
                            .unwrap_or((e.to_string(), idx));
                        idx = v + 1;
                        (n, v)
                    })
                    .collect();
                let txt = items.iter().find(|(_, v)| *v == cur).map(|(n, _)| n.clone()).unwrap_or_else(|| cur.to_string());
                crate::theme::kit::ComboBox::from_id_salt(id).selected_text(txt).width(ui.available_width() - 6.0).show_ui(ui, |ui| {
                    for (n, v) in &items {
                        if crate::theme::kit::selectable_label(ui, *v == cur, n).on_hover_text(format!("{n} = {v}")).clicked() {
                            out = Out::Set(v.to_string());
                        }
                    }
                });
            } else {
                let mut v = cur as f64;
                let w = ui.available_width().max(40.0);
                if theme::named(spin(ui, id, &mut v, None, 1.0, 0, "", None, w), &label).changed() {
                    out = Out::Set((v.round() as i64).to_string());
                }
            }
        }
        3 => {
            let (suffix, factor): (String, f32) = unit_of(&it.hs);
            let factor: f64 = if factor == 1.0 { 1.0 } else { 180.0 / std::f64::consts::PI };
            let mut v: f64 = it.s.trim().parse::<f64>().unwrap_or(0.0) * factor;
            let step: f64 = it.hs.split(',').nth(2).and_then(|x| x.trim().parse().ok()).unwrap_or(0.0);
            let range = range_of(&it.hs).filter(|_| it.h == 1);
            let open_ended = it.hs.contains("or_greater") || it.hs.contains("or_less");
            let w = ui.available_width().max(40.0);
            let bounds = range.filter(|_| !open_ended);
            let shown = theme::named(spin(ui, id, &mut v, bounds, if step > 0.0 { step } else { 0.0 }, 3, &suffix, None, w), &label);
            let changed: bool = shown.changed();
            if suffix == "°" {
                turn_line(ui, shown.rect, v as f32, theme::ACCENT);
            }
            if changed {
                out = Out::Set(format!("{}", v / factor));
            }
        }
        22 => match node_pick(ui, id, pk, &it.s, &label, true, "") {
            Some(Some(t)) => out = Out::Set(t),
            Some(None) => out = Out::Set(String::new()),
            None => {}
        },
        27 | 28 | 29..=38 => {
            if super::list_edit::read(&it.s).is_some() {
                let res_class: Option<&str> = (it.t == 28)
                    .then(|| it.hs.split_once(':'))
                    .flatten()
                    .filter(|(kind, _)| kind.starts_with("24/17"))
                    .map(|(_, class)| class);
                let choices: Vec<String> = match res_class {
                    Some(class) => {
                        let exts = class_exts(class);
                        pk.files
                            .iter()
                            .filter(|(p, _, dir)| {
                                !*dir && {
                                    let e = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                                    if exts.is_empty() {
                                        matches!(e.as_str(), "tres" | "res")
                                    } else {
                                        exts.contains(&e.as_str()) || e == "tres"
                                    }
                                }
                            })
                            .map(|(p, _, _)| res_path(pk.proj, p))
                            .collect()
                    }
                    None => vec![],
                };
                if let Some(t) = super::list_edit::editor_with(ui, id.with("items"), &label, &it.s, &choices) {
                    out = Out::Set(t);
                }
            } else if let Some(t) = text_field(ui, id, &it.s, true) {
                out = Out::Set(t);
            }
        }
        4 | 21 => {
            let options: Vec<&str> = it.hs.split(',').map(|o| o.trim()).filter(|o| !o.is_empty()).collect();
            match it.h {
                2 if !options.is_empty() => {
                    let shown = if it.s.is_empty() { "<empty>".to_string() } else { it.s.clone() };
                    let resp = super::list_edit::field_menu(ui, &shown, |ui| {
                        for o in &options {
                            let value = o.split_once(':').map_or(*o, |(name, _)| name);
                            if crate::theme::kit::selectable_label(ui, it.s == value, value).clicked() {
                                out = Out::Set(value.to_string());
                                ui.close();
                            }
                        }
                    });
                    theme::named(resp, &label);
                }
                3 if !options.is_empty() => {
                    theme::row(ui, |ui| {
                        let w = (ui.available_width() - 30.0).max(40.0);
                        ui.allocate_ui(vec2(w, theme::ROW_H), |ui| {
                            if let Some(t) = text_field(ui, id, &it.s, false) {
                                out = Out::Set(t);
                            }
                        });
                        crate::theme::kit::menu_button(ui, "▾", |ui| {
                            for o in &options {
                                if crate::theme::kit::selectable_label(ui, it.s == *o, *o).clicked() {
                                    out = Out::Set(o.to_string());
                                    ui.close();
                                }
                            }
                        });
                    });
                }
                13 | 14 | 27 => {
                    let dirs = it.h == 14;
                    let patterns: Vec<String> = options
                        .iter()
                        .map(|o| o.trim_start_matches('*').trim_start_matches('.').to_ascii_lowercase())
                        .filter(|o| !o.is_empty())
                        .collect();
                    let shown = if it.s.is_empty() {
                        "<empty>".to_string()
                    } else {
                        it.s.rsplit('/').find(|x| !x.is_empty()).unwrap_or(&it.s).to_string()
                    };
                    let resp = super::list_edit::field_menu(ui, &shown, |ui| {
                        let find_id = id.with("find");
                        let mut find: String = ui.data(|d| d.get_temp(find_id)).unwrap_or_default();
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut find).hint_text("Filter").desired_width(f32::INFINITY));
                        ui.data_mut(|d| d.insert_temp(find_id, find.clone()));
                        let find = find.to_lowercase();
                        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                            for (p, _, is_dir) in pk.files {
                                if *is_dir != dirs {
                                    continue;
                                }
                                if !dirs && !patterns.is_empty() {
                                    let e = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                                    if !patterns.iter().any(|pat| *pat == e) {
                                        continue;
                                    }
                                }
                                let r = res_path(pk.proj, p);
                                if !find.is_empty() && !r.to_lowercase().contains(&find) {
                                    continue;
                                }
                                if crate::theme::kit::selectable_label(ui, it.s == r, &r).clicked() {
                                    out = Out::Set(r);
                                    ui.close();
                                }
                            }
                        });
                        ui.separator();
                        if let Some(t) = text_field(ui, id, &it.s, false) {
                            out = Out::Set(t);
                        }
                        if !it.s.is_empty() && crate::theme::btn(ui, "Clear").clicked() {
                            out = Out::Set(String::new());
                            ui.close();
                        }
                    });
                    theme::named(resp.on_hover_text(&it.s), &label);
                }
                20 | 36 => {
                    let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| it.s.clone());
                    if !ui.memory(|m| m.has_focus(id)) {
                        buf = it.s.clone();
                    }
                    let mut field =
                        crate::theme::kit::TextEdit::singleline(&mut buf).id(id).desired_width(f32::INFINITY).password(it.h == 36);
                    if it.h == 20 {
                        field = field.hint_text(it.hs.as_str());
                    }
                    let r = theme::named(ui.add(field), &label);
                    ui.data_mut(|d| d.insert_temp(id, buf.clone()));
                    if r.lost_focus() && buf != it.s {
                        out = Out::Set(buf);
                    }
                }
                _ => {
                    let ml = it.t == 4 && matches!(it.h, 18 | 19);
                    if let Some(t) = text_field(ui, id, &it.s, ml) {
                        out = Out::Set(t);
                    }
                }
            }
        }
        5 | 6 | 7 | 8 | 9 | 10 | 12 | 13 | 15 => {
            if let Some((name, mut v)) = vec_parts(&it.s) {
                let int: bool = name.ends_with('i');
                let (suffix, factor): (String, f32) = unit_of(&it.hs);
                for value in v.iter_mut() {
                    *value *= factor;
                }
                let linked: bool = (it.n == "scale"
                    && ui.data(|data| data.get_temp::<bool>(egui::Id::unique("scale_link"))).unwrap_or(false))
                    || (it.n == "zoom" && ui.data(|data| data.get_temp::<bool>(egui::Id::unique("zoom_link"))).unwrap_or(true));
                let mut edited: Option<(usize, f32)> = None;
                let allowed: f32 = ui.available_width().min(ui.max_rect().width());
                theme::row(ui, |ui| {
                    let count: f32 = v.len() as f32;
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.spacing_mut().button_padding.x = 3.0;
                    let room: f32 = allowed.min(ui.clip_rect().right() - ui.cursor().left()).max(0.0);
                    let cell: f32 = ((room - 2.0 - (count - 1.0) * 4.0) / count).clamp(30.0, 400.0);
                    for (k, x) in v.iter_mut().enumerate() {
                        let axis_color = [crate::theme::AXIS_X, crate::theme::AXIS_Y, crate::theme::AXIS_Z, theme::TEXT_MUTED][k.min(3)];
                        let before: f32 = *x;
                        let mut wide: f64 = *x as f64;
                        let letter = if matches!(it.t, 7 | 8) { ["x", "y", "w", "h"][k.min(3)] } else { ["x", "y", "z", "w"][k.min(3)] };
                        let step = if int {
                            1.0
                        } else if suffix == "°" {
                            0.5
                        } else {
                            0.0
                        };
                        let shown = theme::named(
                            spin(
                                ui,
                                id.with(("axis", k)),
                                &mut wide,
                                None,
                                step,
                                if int { 0 } else { 3 },
                                &suffix,
                                Some((letter, axis_color)),
                                cell,
                            ),
                            &format!("{label} {letter}"),
                        );
                        if shown.changed() {
                            *x = wide as f32;
                            edited = Some((k, before));
                        }
                        if suffix == "°" {
                            turn_line(ui, shown.rect, *x, axis_color);
                        }
                    }
                });
                if let Some((changed, before)) = edited {
                    if linked {
                        linked_values(&mut v, changed, before);
                    }
                    let parts: Vec<String> =
                        v.iter().map(|x| if int { format!("{}", x.round() as i64) } else { format!("{}", *x / factor) }).collect();
                    out = Out::Set(format!("{name}({})", parts.join(", ")));
                }
            } else if let Some(t) = text_field(ui, id, &it.s, false) {
                out = Out::Set(t);
            }
        }
        25 if it.h == 39 => {
            let text = it.hs.split(',').next().filter(|t| !t.is_empty()).unwrap_or(&label).to_string();
            if theme::named(ui.add_sized([ui.available_width(), theme::ROW_H - 4.0], crate::theme::kit::Button::new(text)), &label)
                .clicked()
            {
                out = Out::Tool;
            }
        }
        23 | 25 | 26 => {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(if it.s.is_empty() { "—" } else { it.s.as_str() })
                        .size(crate::theme::text::BODY)
                        .color(theme::TEXT_MUTED),
                )
                .truncate(),
            );
        }
        11 | 14 | 16 | 17 | 18 | 19 => {
            let rows: &[&[&str]] = match it.t {
                14 => &[&["x", "y", "z", "d"]],
                16 => &[&["x", "y", "z"], &["w", "h", "d"]],
                11 => &[&["xx", "xy"], &["yx", "yy"], &["ox", "oy"]],
                17 => &[&["xx", "xy", "xz"], &["yx", "yy", "yz"], &["zx", "zy", "zz"]],
                18 => &[&["xx", "xy", "xz"], &["yx", "yy", "yz"], &["zx", "zy", "zz"], &["ox", "oy", "oz"]],
                _ => &[&["xx", "xy", "xz", "xw"], &["yx", "yy", "yz", "yw"], &["zx", "zy", "zz", "zw"], &["wx", "wy", "wz", "ww"]],
            };
            let wanted: usize = rows.iter().map(|r| r.len()).sum();
            match vec_parts(&it.s) {
                Some((name, mut v)) if v.len() == wanted => {
                    let mut edited = false;
                    let allowed: f32 = ui.available_width().min(ui.max_rect().width());
                    ui.vertical(|ui| {
                        let mut k = 0;
                        for row in rows {
                            theme::row(ui, |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let count = row.len() as f32;
                                let room: f32 = allowed.min(ui.clip_rect().right() - ui.cursor().left()).max(0.0);
                                let cell: f32 = ((room - 2.0 - (count - 1.0) * 4.0) / count).clamp(30.0, 400.0);
                                for (c, letter) in row.iter().enumerate() {
                                    let colour =
                                        [crate::theme::AXIS_X, crate::theme::AXIS_Y, crate::theme::AXIS_Z, theme::TEXT_MUTED][c.min(3)];
                                    let mut wide = v[k] as f64;
                                    let r = theme::named(
                                        spin(ui, id.with(("cell", k)), &mut wide, None, 0.0, 3, "", Some((letter, colour)), cell),
                                        &format!("{label} {letter}"),
                                    );
                                    if r.changed() {
                                        v[k] = wide as f32;
                                        edited = true;
                                    }
                                    k += 1;
                                }
                            });
                        }
                    });
                    if edited {
                        let parts: Vec<String> = v.iter().map(|x| format!("{x}")).collect();
                        out = Out::Set(format!("{name}({})", parts.join(", ")));
                    }
                }
                _ => {
                    if let Some(t) = text_field(ui, id, &it.s, false) {
                        out = Out::Set(t);
                    }
                }
            }
        }
        20 => {
            if let Some((_, v)) = vec_parts(&it.s) {
                if v.len() >= 3 {
                    let mut c = [v[0], v[1], v[2], v.get(3).copied().unwrap_or(1.0)];
                    let w = ui.available_width().max(40.0);
                    let picked = ui.scope(|ui| {
                        ui.spacing_mut().interact_size = vec2(w, theme::ROW_H - 6.0);
                        if it.h == 21 {
                            let mut rgb = [c[0], c[1], c[2]];
                            let r = crate::theme::kit::color_edit_button_rgb(ui, &mut rgb);
                            c = [rgb[0], rgb[1], rgb[2], 1.0];
                            r
                        } else {
                            crate::theme::kit::color_edit_button_rgba_unmultiplied(ui, &mut c)
                        }
                    });
                    if picked.inner.changed() {
                        out = Out::Set(format!("Color({}, {}, {}, {})", c[0], c[1], c[2], c[3]));
                    }
                }
            } else if let Some(t) = text_field(ui, id, &it.s, false) {
                out = Out::Set(t);
            }
        }
        24 => {
            if it.h == 34 {
                match node_pick(ui, id, pk, &it.s, &label, false, &it.hs) {
                    Some(Some(t)) => out = Out::Set(t),
                    Some(None) => out = Out::Clear,
                    None => {}
                }
            } else if !it.res.is_empty() {
                let name = if it.s.starts_with("res://") && !it.s.contains("::") {
                    it.s.rsplit('/').next().unwrap_or(&it.s).to_string()
                } else {
                    it.res.clone()
                };
                let open = ui.data(|d| d.get_temp::<bool>(egui::Id::unique(("inline_open", &it.n)))).unwrap_or(false);
                if resource_field(ui, &name, &it.res, open)
                    .on_hover_text("Click to show its values here. ▾ on the right: new, load, edit or clear")
                    .clicked()
                {
                    out = Out::Toggle;
                }
            } else {
                let shown = if it.s.is_empty() { "<empty>".to_string() } else { it.s.rsplit('/').next().unwrap_or(&it.s).to_string() };
                let resp = super::list_edit::field_menu(ui, &shown, |ui| {
                    if it.h == 17 && !it.hs.is_empty() {
                        // The whole list: Godot 4.8 lists every class a resource property takes ("BoxMesh,...,Mesh").
                        let base = it.hs.clone();
                        match resclasses.get(&base) {
                            Some(l) => {
                                egui::ScrollArea::vertical().id_salt("new_res").max_height(220.0).show(ui, |ui| {
                                    for c in l {
                                        if crate::theme::btn_any(ui, format!("New {c}")).clicked() {
                                            out = Out::NewRes(c.clone());
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            None => {
                                *want_classes = Some(base.clone());
                                ui.label("Loading…");
                            }
                        }
                        ui.separator();
                    }
                    let exts = class_exts(&it.hs);
                    crate::theme::kit::menu_button(ui, "Load", |ui| {
                        egui::ScrollArea::vertical().max_height(300.0).min_scrolled_height(240.0).show(ui, |ui| {
                            for (p, _, d) in pk.files {
                                if *d {
                                    continue;
                                }
                                let e = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                                if !exts.is_empty() && !exts.contains(&e.as_str()) {
                                    continue;
                                }
                                let r = res_path(pk.proj, p);
                                if crate::theme::btn_any(ui, &r).clicked() {
                                    out = Out::Set(r);
                                    ui.close();
                                }
                            }
                        });
                    });
                    if let Some(t) = text_field(ui, id, &it.s, false) {
                        out = Out::Set(t);
                    }
                    if !it.s.is_empty() && crate::theme::btn(ui, "Clear").clicked() {
                        out = Out::Clear;
                        ui.close();
                    }
                });
                theme::named(resp, &label);
            }
        }
        _ => {
            if let Some(t) = text_field(ui, id, &it.s, false) {
                out = Out::Set(t);
            }
        }
    }
    out
}

impl Engine {
    pub(super) fn draw_left(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        self.dock_panel(ui, super::docking::Dock::Parts, acts);
    }

    pub(super) fn parts_body(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let this: &mut Engine = self;
        let h = ui.available_height();
        let add_parent: String = if this.sel.is_empty() { ".".into() } else { this.sel.clone() };
        let scene_dir: PathBuf = this.project().unwrap_or_default();
        let narrow: bool = ui.available_width() < 400.0;
        ui.horizontal(|ui| {
            if theme::primary_button(ui, "", "+ Node", "Add a node under the selected one  Ctrl+A").clicked() {
                acts.push(Act::Dlg(Dlg::AddNode { parent: add_parent.clone(), q: String::new(), name: String::new() }));
            }
            if theme::tinted_icon_button(ui, "linked", crate::theme::INFO, "Instantiate a scene as a child", "").clicked() {
                acts.push(Act::Ops(super::scene_ops::Cmd::Ask(super::scene_ops::Ask::Pick {
                    title: "Instantiate child scene".into(),
                    items: super::scene_ops::project_files(&scene_dir, &["tscn", "scn", "glb", "gltf"]),
                    q: String::new(),
                    kind: super::scene_ops::Pk::Instance(add_parent.clone()),
                })));
            }
            if theme::tinted_icon_button(ui, "create", crate::theme::GROUP_1, "Write a new script for the selected node", "").clicked() {
                acts.push(Act::NewScript(if this.sel.is_empty() || this.scene.is_none() {
                    None
                } else {
                    Some(this.selected_part_attach())
                }));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                crate::theme::kit::menu_button(ui, "⋯", |ui| {
                    theme::sub_menu(ui, "Add scene", "plus", |ui| {
                        crate::modules::forge::tabs::forge::library::new_scene_menu(ui, &scene_dir, acts)
                    })
                    .on_hover_text("Make a new scene  Ctrl+N");
                    if crate::theme::btn(ui, "Open every branch").clicked() {
                        if let Some(s) = &this.scene {
                            this.expanded.extend(tree_paths(&s.tree));
                        }
                        ui.close();
                    }
                    if crate::theme::btn(ui, "Close every branch").clicked() {
                        this.expanded.retain(|p| p == ".");
                        ui.close();
                    }
                })
                .response
                .on_hover_text("New scene, open or close every branch");
                if !narrow {
                    ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut this.xf.filter).hint_text("Find a node").desired_width(f32::INFINITY),
                    );
                }
            });
        });
        if narrow {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut this.xf.filter).hint_text("Find a node").desired_width(f32::INFINITY));
        }
        ui.add_space(2.0);
        egui::ScrollArea::vertical().id_salt("eng_tree").max_height(h).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            match &this.scene {
                Some(s) if !s.tree.is_null() => {
                    this.tree_row(ui, &s.tree, 0, 0, 1, acts);
                    let (rect, spot) = ui.allocate_exact_size(ui.available_size().max(vec2(40.0, 60.0)), egui::Sense::hover());
                    if spot.dnd_hover_payload::<String>().is_some_and(|p| p.starts_with("res://") || p.starts_with("part:")) {
                        ui.painter().rect_filled(rect, 4.0, theme::ACCENT_FILL.gamma_multiply(0.35));
                        ui.painter().text(
                            rect.center_top() + vec2(0.0, 18.0),
                            egui::Align2::CENTER_CENTER,
                            "Drop here to place it in the scene",
                            egui::FontId::proportional(crate::theme::text::BODY),
                            theme::TEXT,
                        );
                    }
                    if let Some(p) = spot.dnd_release_payload::<String>() {
                        drop_into_node(acts, ".", &p);
                    }
                }
                _ => {
                    crate::forge_ui::empty(ui, "nodes", "No scene open", "Open one from Files.");
                }
            }
        });
    }

    fn image_files(&self) -> Vec<String> {
        let proj = self.project().unwrap_or_default();
        self.files
            .iter()
            .filter(|(p, _, d)| {
                !*d && p
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.to_ascii_lowercase().as_str()))
            })
            .map(|(p, _, _)| res_path(&proj, p))
            .collect()
    }

    pub(super) fn img_combo(&mut self, ui: &mut egui::Ui, salt: &str) {
        let imgs = self.image_files();
        let cur = self.xf.pick_img.clone();
        crate::theme::kit::ComboBox::from_id_salt(salt)
            .selected_text(if cur.is_empty() { "choose a picture".to_string() } else { cur.clone() })
            .width(240.0)
            .show_ui(ui, |ui| {
                for i in imgs {
                    if crate::theme::kit::selectable_label(ui, cur == i, &i).clicked() {
                        self.xf.pick_img = i;
                    }
                }
            });
    }

    fn tiles_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if self.sel_class() != "TileMapLayer" {
            crate::forge_ui::empty(ui, "grid", "No tile map selected", "Select or add a Tiles node.");
            return;
        }
        let sel = self.sel.clone();
        let has = self.xf.tinfo["has_set"].as_bool().unwrap_or(false);
        if !has {
            crate::forge_ui::callout(
                ui,
                crate::forge_ui::Tone::Teal,
                "This layer has no tiles yet. Pick a sprite sheet and the size of one tile.",
            );
            theme::row(ui, |ui| {
                self.img_combo(ui, "tile_img");
                ui.add(crate::theme::kit::DragValue::new(&mut self.xf.tw.0).range(1..=512).prefix("w "));
                ui.add(crate::theme::kit::DragValue::new(&mut self.xf.tw.1).range(1..=512).prefix("h "));
                if theme::primary_button(ui, "", "Make tile set", "Cut the picture into tiles").clicked() && !self.xf.pick_img.is_empty() {
                    acts.push(Act::Call(
                        "tileset_make",
                        json!([sel.clone(), self.xf.pick_img.clone(), self.xf.tw.0, self.xf.tw.1]),
                        Rk::Mut,
                    ));
                }
            });
            return;
        }
        let tex_now: String = self.xf.tinfo["texture"].as_str().unwrap_or("").to_string();
        if self.xf.ttex.as_ref().map(|t| t.0.as_str()) != Some(tex_now.as_str()) && !tex_now.is_empty() {
            if let Some(proj) = self.project() {
                if let Ok(img) = crate::imgfmt::open(proj.join(tex_now.trim_start_matches("res://"))) {
                    let rgba = img.to_rgba8();
                    let t = crate::ui::texture::upload(
                        &ui.ctx(),
                        "tile_palette",
                        [rgba.width() as usize, rgba.height() as usize],
                        rgba.as_raw(),
                        egui::TextureOptions::NEAREST,
                    );
                    self.xf.ttex = Some((tex_now.clone(), t));
                }
            }
        }
        self.tile_extra_panel(ui, acts);
        if self.xf.x.tiles.tab == 1 {
            return;
        }
        crate::forge_ui::toggle(
            ui,
            &mut self.xf.x.autotile,
            "Autotile: the strip is 16 tiles, one per neighbour pattern",
            "Place a tile and it picks the right piece from the first row by looking at its neighbours",
        );
        let tex_path = self.xf.tinfo["texture"].as_str().unwrap_or("").to_string();
        let grid = (self.xf.tinfo["grid"][0].as_i64().unwrap_or(1).max(1), self.xf.tinfo["grid"][1].as_i64().unwrap_or(1).max(1));
        theme::row(ui, |ui| {
            crate::forge_ui::toggle(ui, &mut self.xf.paint, "Paint in the view", "Drag in the scene view to paint; hold Shift to erase");
            ui.label(
                egui::RichText::new(format!(
                    "tile {},{}   ·   {} painted cells",
                    self.xf.tsel.0,
                    self.xf.tsel.1,
                    self.xf.tinfo["cells"].as_i64().unwrap_or(0)
                ))
                .color(theme::TEXT_MUTED)
                .size(crate::theme::text::BODY),
            );
        });
        if self.xf.ttex.as_ref().map(|t| t.0.as_str()) != Some(tex_path.as_str()) && !tex_path.is_empty() {
            if let Some(proj) = self.project() {
                if let Ok(img) = crate::imgfmt::open(proj.join(tex_path.trim_start_matches("res://"))) {
                    let rgba = img.to_rgba8();
                    let t = crate::ui::texture::upload(
                        &ui.ctx(),
                        "tile_palette",
                        [rgba.width() as usize, rgba.height() as usize],
                        rgba.as_raw(),
                        egui::TextureOptions::NEAREST,
                    );
                    self.xf.ttex = Some((tex_path.clone(), t));
                }
            }
        }
        if let Some((_, t)) = &self.xf.ttex {
            let avail = vec2(ui.available_width().min(520.0), 170.0);
            let ts = t.size_vec2();
            let sc = (avail.x / ts.x).min(avail.y / ts.y).min(4.0);
            let size = ts * sc;
            let (rect, resp) = crate::theme::kit::hand_drawn(ui, size, egui::Sense::click(), "Tile picker");
            ui.painter().image(t.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), crate::theme::NO_TINT);
            let (cw, ch) = (size.x / grid.0 as f32, size.y / grid.1 as f32);
            for x in 0..=grid.0 {
                ui.painter().line_segment(
                    [pos2(rect.left() + x as f32 * cw, rect.top()), pos2(rect.left() + x as f32 * cw, rect.bottom())],
                    Stroke::new(0.5, crate::theme::a(crate::theme::TEXT, 50)),
                );
            }
            for y in 0..=grid.1 {
                ui.painter().line_segment(
                    [pos2(rect.left(), rect.top() + y as f32 * ch), pos2(rect.right(), rect.top() + y as f32 * ch)],
                    Stroke::new(0.5, crate::theme::a(crate::theme::TEXT, 50)),
                );
            }
            let sr =
                Rect::from_min_size(pos2(rect.left() + self.xf.tsel.0 as f32 * cw, rect.top() + self.xf.tsel.1 as f32 * ch), vec2(cw, ch));
            ui.painter().rect_stroke(sr, 0.0, Stroke::new(2.0, theme::ACCENT), egui::StrokeKind::Inside);
            if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
                self.xf.tsel =
                    ((((p.x - rect.left()) / cw) as i64).clamp(0, grid.0 - 1), (((p.y - rect.top()) / ch) as i64).clamp(0, grid.1 - 1));
                self.xf.paint = true;
            }
        }
    }

    fn audio_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let buses: Vec<Value> = self.xf.ainfo["buses"].as_array().cloned().unwrap_or_default();
        egui::ScrollArea::vertical().id_salt("eng_audio").max_height(180.0).show(ui, |ui| {
            for (i, b) in buses.iter().enumerate() {
                theme::row(ui, |ui| {
                    ui.add_sized(
                        [100.0, theme::ROW_H],
                        egui::Label::new(egui::RichText::new(b["n"].as_str().unwrap_or("")).strong().color(theme::ACCENT)),
                    );
                    let mut db = b["db"].as_f64().unwrap_or(0.0);
                    if ui.add(crate::theme::kit::Slider::new(&mut db, -60.0..=12.0).suffix(" dB").fixed_decimals(1)).changed() {
                        acts.push(Act::Call("bus_set", json!([i, "db", db]), Rk::Quiet));
                    }
                    let mut m = b["mute"].as_bool().unwrap_or(false);
                    if crate::forge_ui::toggle(ui, &mut m, "mute", "") {
                        acts.push(Act::Call("bus_set", json!([i, "mute", m]), Rk::Quiet));
                    }
                    let mut so = b["solo"].as_bool().unwrap_or(false);
                    if crate::forge_ui::toggle(ui, &mut so, "solo", "") {
                        acts.push(Act::Call("bus_set", json!([i, "solo", so]), Rk::Quiet));
                    }
                    if i > 0 {
                        let send = b["send"].as_str().unwrap_or("");
                        crate::theme::kit::menu_button(ui, format!("→ {send}"), |ui| {
                            for earlier in buses.iter().take(i) {
                                let name = earlier["n"].as_str().unwrap_or("");
                                if crate::theme::kit::selectable_label(ui, name == send, name).clicked() {
                                    acts.push(Act::Call("bus_set", json!([i, "send", name]), Rk::Quiet));
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text("Which bus this one feeds into");
                    }
                    for (k, f) in b["fx"].as_array().into_iter().flatten().enumerate() {
                        effect_button(ui, acts, i, k, f);
                    }
                    crate::theme::kit::menu_button(ui, "+ effect", |ui| {
                        for e in [
                            "Reverb",
                            "Delay",
                            "Chorus",
                            "Compressor",
                            "Limiter",
                            "Distortion",
                            "LowPassFilter",
                            "HighPassFilter",
                            "Amplify",
                            "PitchShift",
                        ] {
                            if crate::theme::btn_any(ui, e).clicked() {
                                acts.push(Act::Call("bus_set", json!([i, "fx_add", format!("AudioEffect{e}")]), Rk::Quiet));
                                ui.close();
                            }
                        }
                    });
                    if i > 0 && theme::sbtn(ui, "Delete").clicked() {
                        acts.push(Act::Call("bus_set", json!([i, "remove", 0]), Rk::Quiet));
                    }
                });
            }
        });
        theme::row(ui, |ui| {
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.xf.new_bus).hint_text("Music, Voice, Effects…").desired_width(160.0));
            if crate::theme::btn(ui, "Add bus").clicked() && !self.xf.new_bus.trim().is_empty() {
                acts.push(Act::Call("bus_add", json!([self.xf.new_bus.trim()]), Rk::Quiet));
                self.xf.new_bus.clear();
            }
            if theme::primary_button(ui, "", "Save layout", "Write default_bus_layout.tres and use it in the game").clicked() {
                acts.push(Act::Call("bus_save", Value::Null, Rk::Quiet));
            }
        });
    }

    fn tree_row(&self, ui: &mut egui::Ui, n: &Value, depth: usize, idx: usize, count: usize, acts: &mut Vec<Act>) {
        let path = n["p"].as_str().unwrap_or(".").to_string();
        let name = n["n"].as_str().unwrap_or("").to_string();
        let class = n["c"].as_str().unwrap_or("").to_string();
        if !self.xf.filter.is_empty() && !subtree_matches(n, &self.xf.filter.to_lowercase()) {
            return;
        }
        let kids: Vec<&Value> = n["k"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
        let filtering = !self.xf.filter.is_empty();
        let open = self.expanded.contains(&path) || filtering;
        let sel = self.sel == path || self.xf.multi.contains(&path);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), egui::Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, sel, format!("{name}, {}", super::kinds::label(&class))));
        if resp.drag_started() {
            let shown_path = if n["u"].as_bool() == Some(true) && path != "." { format!("%{name}") } else { path.clone() };
            resp.dnd_set_drag_payload(super::types::NodeDrop {
                path: shown_path,
                name: name.clone(),
                class: class.clone(),
                from: path.clone(),
            });
        }
        if !ui.is_rect_visible(rect) && !sel {
            if open {
                let c = kids.len();
                for (i, k) in kids.iter().enumerate() {
                    self.tree_row(ui, k, depth + 1, i, c, acts);
                }
            }
            return;
        }
        let pa = ui.painter();
        let drop_hover = resp.dnd_hover_payload::<String>().is_some()
            || resp.dnd_hover_payload::<super::types::NodeDrop>().is_some_and(|d| d.from != path);
        if sel || resp.hovered() || drop_hover {
            pa.rect_filled(
                rect,
                3.0,
                if drop_hover {
                    theme::ACCENT_FILL
                } else if sel {
                    theme::SELECTED
                } else {
                    theme::DOCK
                },
            );
        }
        if sel {
            pa.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, theme::ACCENT);
        }
        for level in 0..depth {
            pa.vline(rect.left() + 10.0 + level as f32 * 14.0, rect.y_range(), Stroke::new(1.0, theme::SEPARATOR));
        }
        let hidden_node: bool = n["v"].as_bool() == Some(false);
        let x = rect.left() + 4.0 + depth as f32 * 14.0;
        if !kids.is_empty() {
            let c = pos2(x + 6.0, rect.center().y);
            let points = if open {
                vec![c + vec2(-3.5, -2.0), c + vec2(3.5, -2.0), c + vec2(0.0, 2.8)]
            } else {
                vec![c + vec2(-2.0, -3.5), c + vec2(2.8, 0.0), c + vec2(-2.0, 3.5)]
            };
            pa.add(egui::Shape::convex_polygon(points, theme::TEXT_MUTED, Stroke::NONE));
        }
        super::kind_glyphs::paint(pa, pos2(x + 21.0, rect.center().y), super::kinds::glyph_of(&class), {
            let colour = super::kinds::family_color(super::kinds::family(&class));
            if hidden_node { colour.gamma_multiply(0.45) } else { colour }
        });
        if path == "." && self.scene.as_ref().is_some_and(|sc| self.xf.heat.hot.iter().any(|h| h.0 == sc.path.trim_start_matches("res://")))
        {
            pa.circle_filled(pos2(x + 28.0, rect.center().y - 7.0), 2.6, theme::ACCENT);
        }
        let mut right = rect.right() - 6.0;
        if let Some(v) = n["v"].as_bool().filter(|v| !*v || sel || ui.rect_contains_pointer(rect)) {
            let er = Rect::from_center_size(pos2(right - 6.0, rect.center().y), vec2(16.0, 16.0));
            let er_resp =
                crate::theme::kit::name(ui, ui.interact(er, ui.scope_id().with(("eye", &path)), egui::Sense::click()), "Show / hide");
            super::kind_glyphs::eye(ui.painter(), er.center(), v, if v { theme::TEXT_SECONDARY } else { theme::TEXT_MUTED });
            let eye_target = egui::Id::unique("eye_drag_target");
            let over_eye: bool = ui.input(|i| i.pointer.hover_pos()).is_some_and(|pt| er.contains(pt));
            let (eye_pressed, eye_down, eye_released) =
                ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.primary_released()));
            if eye_released {
                ui.data_mut(|d| d.remove::<bool>(eye_target));
            }
            if over_eye {
                if eye_pressed {
                    ui.data_mut(|d| d.insert_temp(eye_target, !v));
                    acts.push(Act::Call("set", json!([path.clone(), [], "visible", (!v).to_string()]), Rk::Mut));
                } else if eye_down {
                    if let Some(want) = ui.data(|d| d.get_temp::<bool>(eye_target)) {
                        if want != v {
                            acts.push(Act::Call("set", json!([path.clone(), [], "visible", want.to_string()]), Rk::Mut));
                        }
                    }
                }
            }
            let _ = er_resp;
            right -= 20.0;
        } else if n["v"].as_bool().is_some() {
            right -= 20.0;
        }
        let locked: bool = n["l"].as_bool() == Some(true);
        if (locked || resp.hovered()) && path != "." {
            let lr = Rect::from_center_size(pos2(right - 6.0, rect.center().y), vec2(16.0, 16.0));
            let lr_resp = crate::theme::kit::name(ui, ui.interact(lr, ui.scope_id().with(("lock", &path)), egui::Sense::click()), "Lock");
            super::kind_glyphs::lock(ui.painter(), lr.center(), locked, if locked { theme::ACCENT } else { theme::TEXT_MUTED });
            if lr_resp.on_hover_text(if locked { "Locked: click to unlock" } else { "Lock it so it cannot be picked" }).clicked() {
                acts.push(Act::Call("lock", json!([path.clone(), !locked]), Rk::Mut));
            }
            right -= 20.0;
        } else if path != "." {
            right -= 20.0;
        }
        if let Some(w) = n["w"].as_array().filter(|w| !w.is_empty()) {
            let wr = Rect::from_center_size(pos2(right - 6.0, rect.center().y), vec2(14.0, 16.0));
            ui.painter().text(
                wr.center(),
                egui::Align2::CENTER_CENTER,
                "▲",
                egui::FontId::proportional(crate::theme::text::SMALL),
                crate::theme::DECORATION,
            );
            ui.interact(wr, ui.scope_id().with(("warn", &path)), egui::Sense::hover())
                .on_hover_text(w.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("\n"));
            right -= 16.0;
        }
        if n["s"].as_bool() == Some(true) {
            let spot = Rect::from_center_size(pos2(right - 7.0, rect.center().y), vec2(16.0, 16.0));
            super::kind_glyphs::script_mark(ui.painter(), spot.center(), theme::DECORATION);
            let hit =
                crate::theme::kit::name(ui, ui.interact(spot, ui.scope_id().with(("script", &path)), egui::Sense::click()), "Open script")
                    .on_hover_text("Has a script. Click to open it");
            if hit.clicked() {
                acts.push(Act::Select(path.clone()));
                if let (Some(rp), Some(root)) = (n["sp"].as_str().filter(|r| r.starts_with("res://") && !r.contains("::")), self.project())
                {
                    acts.push(Act::OpenFile(super::scripts::source_for(&root.join(rp.trim_start_matches("res://")))));
                }
            }
            right -= 19.0;
        }
        if n["i"].as_bool() == Some(true) {
            let link: Rect = Rect::from_center_size(pos2(right - 5.0, rect.center().y), vec2(14.0, 16.0));
            let held: bool = n["ph"].as_bool() == Some(true);
            let hit = crate::theme::kit::name(
                ui,
                ui.interact(link, ui.scope_id().with(("link", &path)), egui::Sense::click()),
                "Open source scene",
            )
            .on_hover_text(if held {
                "Loaded as a placeholder. Click to open the scene it comes from."
            } else {
                "Click to open the scene it comes from"
            });
            ui.painter().text(
                pos2(right, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                if held { "◌" } else { "⧉" },
                egui::FontId::proportional(crate::theme::text::SMALL),
                if hit.hovered() { theme::ACCENT } else { theme::TEXT_MUTED },
            );
            if hit.clicked() {
                if let Some(from) = n["f"].as_str() {
                    acts.push(Act::OpenScene(from.to_string()));
                }
            }
            right -= 14.0;
        }
        for (key, lead) in [("sg", "Signals connected: "), ("gr", "In groups: ")] {
            if let Some(list) = n[key].as_str() {
                let spot: Rect = Rect::from_center_size(pos2(right - 7.0, rect.center().y), vec2(16.0, 16.0));
                let hit =
                    crate::theme::kit::name(ui, ui.interact(spot, ui.scope_id().with((key, &path)), egui::Sense::click()), "Node badge")
                        .on_hover_text(format!("{lead}{list}"));
                let colour = if hit.hovered() {
                    theme::ACCENT
                } else if key == "sg" {
                    theme::INFO
                } else {
                    theme::TEXT_SECONDARY
                };
                if key == "sg" {
                    super::kind_glyphs::signal_mark(ui.painter(), spot.center(), colour);
                } else {
                    super::kind_glyphs::group_mark(ui.painter(), spot.center(), colour);
                }
                if hit.clicked() {
                    acts.push(Act::Select(path.clone()));
                    acts.push(Act::ShowWiring);
                }
                right -= 19.0;
            }
        }
        if n["g"].as_bool() == Some(true) {
            ui.painter().text(
                pos2(right, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                "▣",
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::TEXT_SECONDARY,
            );
            right -= 14.0;
        }
        if self.rename.as_deref() == Some(path.as_str()) {
            let id = egui::Id::unique(("rename", &path));
            let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| name.clone());
            let er = Rect::from_min_max(pos2(x + 35.0, rect.top() + 1.0), pos2(rect.right() - 40.0, rect.bottom() - 1.0));
            let r = ui.put(er, crate::theme::kit::TextEdit::singleline(&mut buf).id(id));
            ui.data_mut(|d| d.insert_temp(id, buf.clone()));
            if !r.has_focus() && !r.lost_focus() {
                r.request_focus();
            }
            if r.lost_focus() {
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) && buf != name && !buf.trim().is_empty() {
                    acts.push(Act::Call("rename", json!([path.clone(), buf.trim()]), Rk::Mut));
                }
                ui.data_mut(|d| d.remove::<String>(id));
                acts.push(Act::EndRename);
            }
        } else if path == "." {
            let title: String = format!("{} ({})", if name.trim().is_empty() { "Scene" } else { name.as_str() }, scene_kind(&class));
            let font = egui::FontId::proportional(crate::theme::text::BODY);
            let shown = theme::elide(ui.painter(), &title, &font, (right - 8.0 - (x + 35.0)).max(30.0), false);
            ui.painter().text(pos2(x + 35.0, rect.center().y), egui::Align2::LEFT_CENTER, shown, font, theme::TEXT);
        } else {
            let shown: String = format!("{}{name}", if n["u"].as_bool() == Some(true) { "%" } else { "" });
            let label_x: f32 = x + 35.0;
            let limit: f32 = (right - 10.0 - label_x).max(30.0);
            let name_font = egui::FontId::proportional(crate::theme::text::BODY);
            let name_text: String = theme::elide(ui.painter(), &shown, &name_font, limit, false);
            let name_w: f32 = ui.painter().layout_no_wrap(name_text.clone(), name_font.clone(), theme::TEXT).size().x;
            ui.painter().text(
                pos2(label_x, rect.center().y),
                egui::Align2::LEFT_CENTER,
                name_text,
                name_font,
                if hidden_node { theme::TEXT_MUTED } else { theme::TEXT },
            );
            let room: f32 = limit - name_w - 10.0;
            if sel && room > 34.0 {
                let kind_font = egui::FontId::proportional(crate::theme::text::SMALL);
                let kind_text: String = theme::elide(ui.painter(), &super::kinds::label(&class), &kind_font, room, false);
                ui.painter().text(
                    pos2(label_x + name_w + 8.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    kind_text,
                    kind_font,
                    theme::TEXT_MUTED,
                );
            }
        }
        if resp.clicked() {
            if !kids.is_empty() && ui.input(|i| i.pointer.interact_pos().is_some_and(|p| p.x < x + 14.0)) {
                acts.push(Act::Toggle(path.clone()));
            }
            if ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                acts.push(Act::Multi(path.clone()));
            } else {
                acts.push(Act::Select(path.clone()));
            }
        }
        if resp.double_clicked() {
            acts.push(Act::StartRename(path.clone()));
        }
        if let Some(d) = resp.dnd_release_payload::<super::types::NodeDrop>() {
            if d.from != "." && d.from != path && !path.starts_with(&format!("{}/", d.from)) {
                acts.push(Act::Reparent(d.from.clone(), path.clone()));
            }
        }
        if let Some(p) = resp.dnd_release_payload::<String>() {
            if p.starts_with("res://") || p.starts_with("part:") {
                drop_into_node(acts, &path, &p);
            } else if *p != path {
                acts.push(Act::Reparent((*p).clone(), path.clone()));
            }
        }
        resp.context_menu(|ui| {
            if crate::theme::btn(ui, "Add a node inside…").clicked() {
                acts.push(Act::Dlg(Dlg::AddNode { parent: path.clone(), q: String::new(), name: String::new() }));
                ui.close();
            }
            if crate::theme::btn(ui, "Place a scene inside…").clicked() {
                let here: String = self.scene.as_ref().map(|s| s.path.clone()).unwrap_or_default();
                let list: Vec<String> =
                    self.project().map(|p| scenes_in(&p)).unwrap_or_default().into_iter().filter(|s| *s != here).collect();
                acts.push(Act::Dlg(Dlg::Instance { parent: path.clone(), q: String::new(), list }));
                ui.close();
            }
            if crate::theme::btn(ui, "Add a script…").clicked() {
                acts.push(Act::NewScript(Some((path.clone(), class.clone()))));
                ui.close();
            }
            if let Some(from) = n["f"].as_str().filter(|f| !f.is_empty()) {
                if crate::theme::btn(ui, "Open the scene this comes from").clicked() {
                    acts.push(Act::OpenScene(from.to_string()));
                    ui.close();
                }
            }
            ui.separator();
            if crate::theme::btn(ui, "Rename").clicked() {
                acts.push(Act::StartRename(path.clone()));
                ui.close();
            }
            if path != "." {
                if crate::theme::btn(ui, "Duplicate").clicked() {
                    acts.push(Act::Call("dup", json!([path.clone()]), Rk::Mut));
                    ui.close();
                }
                if idx > 0 && crate::theme::btn(ui, "Move up").clicked() {
                    acts.push(Act::Call("move", json!([path.clone(), idx - 1]), Rk::Mut));
                    ui.close();
                }
                if idx + 1 < count && crate::theme::btn(ui, "Move down").clicked() {
                    acts.push(Act::Call("move", json!([path.clone(), idx + 1]), Rk::Mut));
                    ui.close();
                }
                if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER)).clicked() {
                    acts.push(Act::Ops(super::scene_ops::Cmd::Delete(path.clone(), super::scene_ops::descendants(n))));
                    ui.close();
                }
            }
            if !kids.is_empty() && path != "." && crate::theme::btn(ui, "Ungroup (move children up)").clicked() {
                acts.push(Act::Call("ungroup", json!([path.clone()]), Rk::Mut));
                acts.push(Act::Select(".".into()));
                ui.close();
            }
            ui.separator();
            self.node_menu(ui, acts, &path, &class, Some(n), false);
            ui.separator();
            if crate::theme::btn(ui, "Focus in view").clicked() {
                acts.push(Act::Select(path.clone()));
                acts.push(Act::Call("focus", json!([path.clone()]), Rk::Focus));
                ui.close();
            }
            if crate::theme::btn(ui, "Copy this node's path").clicked() {
                ui.ctx().copy_text(path.clone());
                ui.close();
            }
        });
        if open {
            let c = kids.len();
            for (i, k) in kids.iter().enumerate() {
                self.tree_row(ui, k, depth + 1, i, c, acts);
            }
        }
    }

    pub(super) fn draw_right(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        self.dock_panel(ui, super::docking::Dock::Traits, acts);
    }

    pub(super) fn traits_body(&mut self, ui: &mut egui::Ui, inner_tabs: bool, acts: &mut Vec<Act>) {
        let this: &mut Engine = self;
        {
            let current: String = this.sel.clone();
            let x = &mut this.xf.x;
            if !current.is_empty() && x.sel_hist.get(x.sel_pos) != Some(&current) {
                if x.sel_nav {
                    x.sel_nav = false;
                } else {
                    if !x.sel_hist.is_empty() {
                        x.sel_hist.truncate(x.sel_pos + 1);
                    }
                    x.sel_hist.push(current);
                    if x.sel_hist.len() > 60 {
                        x.sel_hist.remove(0);
                    }
                    x.sel_pos = x.sel_hist.len() - 1;
                }
            }
            let (can_back, can_forward): (bool, bool) = (x.sel_pos > 0, x.sel_pos + 1 < x.sel_hist.len());
            let _ = (can_back, can_forward);
        }
        this.inspector_bar(ui, acts);
        if inner_tabs {
            let mut tab = this.insp_tab;
            theme::segmented(
                ui,
                &mut tab,
                &[(InspTab::Props, "Traits", "Traits of the selected part"), (InspTab::Node, "Links", "Groups and signals")],
            );
            this.insp_tab = tab;
        }
        ui.add_space(4.0);
        if this.sel.is_empty() || this.scene.is_none() {
            ui.scope(|ui| {
                crate::forge_ui::empty(ui, "select", "Nothing selected", "Click a part in the view or in the Parts list.");
            });
            return;
        }
        if this.insp_tab == InspTab::Node {
            ui.scope(|ui| {
                this.node_tab(ui, acts);
            });
            return;
        }
        ui.scope(|ui| {
            if !this.sub.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    if crate::theme::kit::link(ui, "‹ The node").clicked() {
                        acts.push(Act::PopSub(0));
                    }
                    for (i, s) in this.sub.iter().enumerate() {
                        ui.label("›");
                        if crate::theme::kit::link(ui, s).clicked() {
                            acts.push(Act::PopSub(i + 1));
                        }
                    }
                });
            }
            if this.xf.multi.len() > 1 {
                ui.label(
                    egui::RichText::new(format!("{} nodes selected: edits apply to all", this.xf.multi.len()))
                        .color(theme::ACCENT)
                        .size(crate::theme::text::BODY),
                );
            }
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut this.prop_filter).hint_text("Filter properties").desired_width(f32::INFINITY),
            );
        });
        let q = this.prop_filter.to_lowercase();
        let salt = format!("{}|{:?}", this.sel, this.sub);
        let mut want_classes: Option<String> = None;
        let proj_dir = this.project().unwrap_or_default();
        let sel_now = this.sel.clone();
        let pins = this.inspector_pins();
        ui.data_mut(|d| d.insert_temp(egui::Id::unique("insp_pins"), pins.clone()));
        let hold_id = egui::Id::unique("insp_held_rows");
        let key = (this.sel.clone(), this.sub.clone());
        let held: Option<Vec<PropItem>> = super::inspector_pages::editing(ui.ctx(), ui.clip_rect())
            .then(|| ui.data(|d| d.get_temp::<((String, Vec<String>), Vec<PropItem>)>(hold_id)))
            .flatten()
            .filter(|(k, _)| *k == key)
            .map(|(_, rows)| rows);
        let props = super::inspector_pages::hold_rows(&this.props, held.as_deref());
        ui.data_mut(|d| d.insert_temp(hold_id, (key, props.clone())));
        let go = {
            let sections = this.property_sections(&props, &q);
            let stops = super::inspector_pages::stops(&sections);
            let page = this.page_state(&stops);
            let pk = Pk { files: &this.files, proj: &proj_dir, tree: this.scene.as_ref().map(|s| &s.tree), sel: &sel_now };
            this.inspector_pages(ui, &sections, &stops, &page, &pins, !q.is_empty(), &salt, &mut want_classes, &pk, acts)
        };
        if let Some(page) = go {
            this.xf.x.insp.page = page;
            this.prop_filter.clear();
        }
        if let Some(name) = ui.data_mut(|d| d.remove_temp::<String>(egui::Id::unique("insp_pin_ask"))) {
            this.toggle_pin(&name);
        }
        if let Some(b) = want_classes {
            if !this.resclasses.contains_key(&b) {
                acts.push(Act::Call("resclasses", json!([b.clone()]), Rk::ResClasses(b)));
            }
        }
    }

    fn node_tab(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let sel = self.sel.clone();
        theme::section(ui, "Groups");
        let groups: Vec<String> =
            self.groups["groups"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        for g in &groups {
            theme::row(ui, |ui| {
                ui.label(g);
                if theme::sbtn(ui, "x").clicked() {
                    acts.push(Act::Call("group_set", json!([sel.clone(), g, false]), Rk::Quiet));
                }
            });
        }
        theme::row(ui, |ui| {
            let proj: PathBuf = self.project().unwrap_or_default();
            crate::theme::kit::menu_button(ui, "Pick ▾", |ui| {
                let known: Vec<String> = super::scene_ops::project_groups(&proj);
                if known.is_empty() {
                    ui.label("No groups in the project yet");
                }
                for name in known {
                    if !groups.contains(&name) && crate::theme::btn_any(ui, &name).clicked() {
                        acts.push(Act::Call("group_set", json!([sel.clone(), name, true]), Rk::Quiet));
                        ui.close();
                    }
                }
            });
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.anim_new).hint_text("Add to group").desired_width(130.0));
            if crate::theme::btn(ui, "Add").clicked() && !self.anim_new.trim().is_empty() {
                let g = std::mem::take(&mut self.anim_new);
                acts.push(Act::Call("group_set", json!([sel.clone(), g.trim(), true]), Rk::Quiet));
            }
        });
        ui.add_space(8.0);
        theme::section(ui, "Signals");
        let sigs: Vec<Value> = self.groups["signals"].as_array().cloned().unwrap_or_default();
        let node_paths: Vec<String> = self.scene.as_ref().map(|sc| tree_paths(&sc.tree).collect()).unwrap_or_default();
        let methods: Vec<String> =
            self.groups["methods"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let mut target_changed: bool = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Connect");
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.connect_form.0).hint_text("signal").desired_width(90.0));
            ui.label("to");
            crate::theme::kit::ComboBox::from_id_salt("conn_target")
                .width(110.0)
                .selected_text(if self.connect_form.1.is_empty() {
                    "node".to_string()
                } else {
                    {
                        let t: Vec<char> = self.connect_form.1.chars().collect();
                        if t.len() > 18 {
                            format!("…{}", t[t.len() - 17..].iter().collect::<String>())
                        } else {
                            self.connect_form.1.clone()
                        }
                    }
                })
                .show_ui(ui, |ui| {
                    for p in &node_paths {
                        if crate::theme::kit::selectable_label(ui, self.connect_form.1 == *p, p).clicked() {
                            self.connect_form.1 = p.clone();
                            target_changed = true;
                        }
                    }
                });
            ui.add(crate::theme::kit::TextEdit::singleline(&mut self.connect_form.2).hint_text("method").desired_width(90.0));
            if !methods.is_empty() {
                crate::theme::kit::ComboBox::from_id_salt("conn_method").width(24.0).selected_text("▾").show_ui(ui, |ui| {
                    for m in &methods {
                        if crate::theme::kit::selectable_label(ui, self.connect_form.2 == *m, m).clicked() {
                            self.connect_form.2 = m.clone();
                        }
                    }
                });
            }
            let options: egui::Id = egui::Id::unique("connect_options");
            let mut picked: (bool, bool, bool) = ui.data(|d| d.get_temp(options)).unwrap_or((false, false, true));
            crate::theme::kit::checkbox(ui, &mut picked.0, "Deferred").on_hover_text("Call the method at the end of the frame");
            crate::theme::kit::checkbox(ui, &mut picked.1, "One shot").on_hover_text("Disconnect after the first time");
            crate::theme::kit::checkbox(ui, &mut picked.2, "Add the method")
                .on_hover_text("Write an empty method into the script when it is missing");
            ui.data_mut(|d| d.insert_temp(options, picked));
            let binds_id: egui::Id = egui::Id::unique("connect_binds");
            let mut binds: String = ui.data(|d| d.get_temp(binds_id)).unwrap_or_default();
            ui.add(crate::theme::kit::TextEdit::singleline(&mut binds).hint_text("extra values: 1, \"fire\"").desired_width(150.0))
                .on_hover_text("Passed to the method after the signal's own values");
            ui.data_mut(|d| d.insert_temp(binds_id, binds.clone()));
            if crate::theme::btn(ui, "Connect").clicked() && !self.connect_form.0.is_empty() {
                let f = self.connect_form.clone();
                let extra: i32 = picked.0 as i32 + if picked.1 { 4 } else { 0 };
                let method: String = if f.2.trim().is_empty() { super::wiring::default_method(&f.1, &f.0) } else { f.2.trim().to_string() };
                let after: Rk = if picked.2 { Rk::Connected(method.clone()) } else { Rk::Quiet };
                acts.push(Act::Call("connect", json!([sel.clone(), f.0, f.1, method, true, extra, binds]), after));
            }
        });
        if target_changed {
            acts.push(Act::Call("node_methods", json!([self.connect_form.1.clone()]), Rk::Methods));
        }
        self.scene_group_manager(ui, acts);
        egui::ScrollArea::vertical().id_salt("eng_sigs").auto_shrink([false, false]).show(ui, |ui| {
            for s in &sigs {
                let name = s["n"].as_str().unwrap_or("");
                let conns = s["c"].as_array().cloned().unwrap_or_default();
                theme::row(ui, |ui| {
                    ui.label(egui::RichText::new(if conns.is_empty() { "○" } else { "●" }).color(if conns.is_empty() {
                        theme::TEXT_MUTED
                    } else {
                        theme::SUCCESS
                    }));
                    if crate::theme::kit::link(
                        ui,
                        egui::RichText::new(name).strong().color(if conns.is_empty() { theme::TEXT_SECONDARY } else { theme::ACCENT }),
                    )
                    .on_hover_text(if conns.is_empty() { "Not connected. Click to connect it" } else { "Connected. Click to add another" })
                    .clicked()
                    {
                        self.connect_form.0 = name.to_string();
                    }
                });
                for c in &conns {
                    theme::row(ui, |ui| {
                        ui.add_space(14.0);
                        let (to, m) = (c["to"].as_str().unwrap_or("?"), c["m"].as_str().unwrap_or(""));
                        let flags: i64 = c["f"].as_i64().unwrap_or(0);
                        let note: &str = match (flags & 1 != 0, flags & 4 != 0) {
                            (true, true) => "  (deferred, one shot)",
                            (true, false) => "  (deferred)",
                            (false, true) => "  (one shot)",
                            _ => "",
                        };
                        let bound: &str = c["b"].as_str().unwrap_or("");
                        let note = if bound.is_empty() { note.to_string() } else { format!("  ({bound}){note}") };
                        let script: &str = c["sc"].as_str().unwrap_or("");
                        if crate::theme::kit::link(
                            ui,
                            egui::RichText::new(format!("→ {to}.{m}{note}")).color(theme::DECORATION).size(crate::theme::text::BODY),
                        )
                        .on_hover_text("Open the script at this method")
                        .clicked()
                            && script.ends_with(".gd")
                        {
                            if let Some(project) = self.project() {
                                let file: PathBuf = project.join(script.trim_start_matches("res://"));
                                let line: u32 = super::wiring::method_line(&file, m).unwrap_or(0);
                                let source: PathBuf = super::scripts::source_for(&file);
                                let at: u32 = if source == file { line } else { 0 };
                                acts.push(Act::OpenAt(source, at, 0));
                            }
                        }
                        if theme::sbtn(ui, "x").clicked() {
                            acts.push(Act::Call("connect", json!([sel.clone(), name, to, m, false]), Rk::Quiet));
                        }
                    });
                }
            }
        });
    }

    fn scene_group_manager(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let open = egui::CollapsingHeader::new("All groups in this scene").id_salt("scene_groups").show(ui, |ui| {
            let groups = self.groups["scene_groups"].as_object().cloned().unwrap_or_default();
            if groups.is_empty() {
                ui.label(
                    egui::RichText::new("No node of this scene is in a group").size(crate::theme::text::BODY).color(theme::TEXT_MUTED),
                );
            }
            for (name, members) in &groups {
                let paths: Vec<String> = members.as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)).collect();
                egui::CollapsingHeader::new(format!("{name} ({})", paths.len())).id_salt(("scene_group", name)).show(ui, |ui| {
                    for path in &paths {
                        let shown = if path == "." { "the scene root" } else { path.as_str() };
                        if crate::theme::kit::link(ui, egui::RichText::new(shown).size(crate::theme::text::BODY))
                            .on_hover_text("Select this node")
                            .clicked()
                        {
                            acts.push(Act::Select(path.clone()));
                        }
                    }
                    let id = egui::Id::unique(("scene_group_name", name));
                    let mut typed: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| name.clone());
                    ui.horizontal(|ui| {
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut typed).desired_width(110.0));
                        if theme::sbtn(ui, "Rename").clicked() && typed.trim() != name.as_str() && !typed.trim().is_empty() {
                            acts.push(Act::Call("scene_group_change", json!([name, typed.trim()]), Rk::SceneGroups));
                        }
                        if theme::sbtn(ui, "Dissolve").on_hover_text("Take every node out of this group").clicked() {
                            acts.push(Act::Call("scene_group_change", json!([name, ""]), Rk::SceneGroups));
                        }
                    });
                    ui.data_mut(|d| d.insert_temp(id, typed));
                });
            }
        });
        if open.header_response.clicked() {
            acts.push(Act::Call("scene_groups", json!([]), Rk::SceneGroups));
        }
    }

    pub(super) fn draw_bottom(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if ui.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("open_states"))).is_some() {
            self.bottom = Bottom::States;
            self.show_bottom = true;
        }
        if self.bottom == Bottom::Anim {
            self.anim_sync(acts);
        }
        self.dock_panel(ui, super::docking::Dock::Shelf, acts);
    }

    pub(super) fn shelf_body(&mut self, ui: &mut egui::Ui, inner_tabs: bool, acts: &mut Vec<Act>) {
        let this: &mut Engine = self;
        if inner_tabs {
            this.dock_tabs(ui);
        } else {
            this.remember_family();
            if super::dock_tabs::family_of(this.bottom) == super::dock_tabs::Family::Animate {
                ui.horizontal(|ui| {
                    if ui.available_width() > 372.0 {
                        this.anim_modes(ui);
                    } else {
                        this.anim_modes_short(ui);
                    }
                });
                ui.add_space(crate::theme::size::GAP_S);
            }
        }
        match this.bottom {
            Bottom::Debug | Bottom::Profiler => {
                this.sub_tabs(ui);
                ui.add_space(4.0);
            }
            _ => {}
        }
        match this.bottom {
            Bottom::Library => this.library_tab(ui, acts),
            Bottom::States => this.states_panel(ui, acts),
            Bottom::Profiler => {
                this.profiler_panel(ui);
                ui.separator();
                this.watches_panel(ui, acts);
            }
            Bottom::Output => this.output_view(ui, acts, true),
            Bottom::Tiles => this.tiles_panel(ui, acts),
            Bottom::Frames => this.frames_panel(ui, acts),
            Bottom::Audio => this.audio_panel(ui, acts),
            Bottom::Anim => this.anim_panel(ui, acts),
            Bottom::Problems => this.problems_view(ui, acts),
            Bottom::Git => this.git_panel(ui, acts),
            Bottom::Debug if this.paused.is_some() => {
                let p = this.paused.clone().unwrap_or_default();
                let mut sel_frame: Option<usize> = None;
                let mut look_inside: Option<u64> = None;
                let mut edit_text: Option<(String, String)> = None;
                let mut var_edit: Option<(String, String)> = None;
                theme::row(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Paused{}{}",
                            if p.thread > 1 { format!(" in thread {}", p.thread) } else { String::new() },
                            if p.error.is_empty() { String::new() } else { format!(": {}", p.error) }
                        ))
                        .color(theme::ACCENT),
                    );
                    for (glyph, label, keys, what) in super::menubar::DEBUG_STEPS {
                        if super::menubar::transport_button(ui, glyph, label, &format!("{label} ({keys})"), what == "continue").clicked() {
                            acts.push(Act::Debug(what));
                        }
                    }
                });
                theme::row(ui, |ui| {
                    let edit = ui.add(
                        crate::theme::kit::TextEdit::singleline(&mut this.xf.x.eval_q)
                            .hint_text("Evaluate an expression here, like health * 2")
                            .desired_width(ui.available_width() - 150.0)
                            .font(egui::TextStyle::Monospace),
                    );
                    let go: bool =
                        crate::theme::btn(ui, "Evaluate").clicked() || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                    if go && !this.xf.x.eval_q.trim().is_empty() {
                        if let Some(d) = &this.dbg {
                            d.send(
                                "evaluate",
                                vec![super::dbg::Var::Str(this.xf.x.eval_q.trim().to_string()), super::dbg::Var::Int(p.frame_sel as i64)],
                            );
                        }
                    }
                    ui.label(egui::RichText::new(this.xf.x.eval_out.clone()).monospace().color(theme::ACCENT));
                });
                ui.columns(2, |cols| {
                    cols[0].label(egui::RichText::new("Call stack").color(theme::TEXT_SECONDARY));
                    egui::ScrollArea::vertical().id_salt("eng_stack").auto_shrink([false, false]).show(&mut cols[0], |ui| {
                        for (i, (file, line, func)) in p.frames.iter().enumerate() {
                            if crate::theme::kit::selectable_label(
                                ui,
                                i == p.frame_sel,
                                egui::RichText::new(format!("{func}   {}:{line}", file.trim_start_matches("res://")))
                                    .monospace()
                                    .size(crate::theme::text::BODY),
                            )
                            .clicked()
                            {
                                sel_frame = Some(i);
                            }
                        }
                    });
                    cols[1].label(egui::RichText::new("Variables").color(theme::TEXT_SECONDARY));
                    egui::ScrollArea::vertical().id_salt("eng_vars").auto_shrink([false, false]).show(&mut cols[1], |ui| {
                        for (title, kind) in [("Locals", 0), ("Members", 1), ("Globals", 2)] {
                            let items: Vec<usize> = (0..p.vars.len()).filter(|i| p.vars[*i].1 == kind).collect();
                            if items.is_empty() {
                                continue;
                            }
                            ui.label(egui::RichText::new(title).color(theme::ACCENT).size(crate::theme::text::BODY));
                            for i in items {
                                let (n, _, v) = &p.vars[i];
                                let raw = p.raw.get(i).cloned().unwrap_or(super::dbg::Var::Nil);
                                let editing = p.editing.as_ref().filter(|e| e.0 == *n).map(|e| e.1.clone());
                                theme::row(ui, |ui| {
                                    ui.add_sized(
                                        [120.0, 16.0],
                                        egui::Label::new(
                                            egui::RichText::new(n).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY),
                                        )
                                        .truncate(),
                                    );
                                    if let Some(mut typed) = editing {
                                        let field = ui.add(
                                            crate::theme::kit::TextEdit::singleline(&mut typed)
                                                .desired_width(140.0)
                                                .font(egui::TextStyle::Monospace),
                                        );
                                        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                            var_edit = Some((n.clone(), typed.clone()));
                                        } else if field.lost_focus() {
                                            var_edit = Some((String::new(), String::new()));
                                        } else {
                                            field.request_focus();
                                            edit_text = Some((n.clone(), typed));
                                        }
                                    } else {
                                        let shown = ui.label(egui::RichText::new(v).monospace().size(crate::theme::text::SMALL));
                                        if kind == 1 && shown.on_hover_text("Double-click to change it").double_clicked() {
                                            edit_text = Some((n.clone(), v.clone()));
                                        }
                                    }
                                    if let super::dbg::Var::Obj(id) = raw {
                                        if id != 0 && theme::sbtn(ui, "look inside").clicked() {
                                            look_inside = Some(id);
                                        }
                                    }
                                });
                                value_children(ui, &raw, &p.inside, n, 0, &mut look_inside);
                            }
                        }
                    });
                });
                if let Some(id) = look_inside {
                    if let Some(d) = &this.dbg {
                        d.send(
                            "scene:inspect_objects",
                            vec![super::dbg::Var::Arr(vec![super::dbg::Var::Int(id as i64)]), super::dbg::Var::Bool(false)],
                        );
                    }
                }
                if let (Some(edit), Some(pp)) = (edit_text, &mut this.paused) {
                    pp.editing = Some(edit);
                }
                if let Some((name, value)) = var_edit {
                    if let Some(pp) = &mut this.paused {
                        pp.editing = None;
                    }
                    if !name.is_empty() {
                        if let Some(d) = &this.dbg {
                            let frame = this.paused.as_ref().map_or(0, |pp| pp.frame_sel as i64);
                            d.send(
                                "evaluate",
                                vec![super::dbg::Var::Str(super::debug_more::member_setter(&name, &value)), super::dbg::Var::Int(frame)],
                            );
                            d.send("get_stack_frame_vars", vec![super::dbg::Var::Int(frame)]);
                        }
                    }
                }
                if let Some(i) = sel_frame {
                    acts.push(Act::Call("noop", Value::Null, Rk::Quiet));
                    if let Some(pp) = &mut this.paused {
                        pp.frame_sel = i;
                    }
                    if let Some(f) = p.frames.get(i) {
                        let (file, line) = (f.0.clone(), f.1);
                        this.pending_locate = Some((file, line));
                    }
                    if let Some(d) = &this.dbg {
                        d.send("get_stack_frame_vars", vec![super::dbg::Var::Int(i as i64)]);
                    }
                }
            }
            Bottom::Debug => {
                let errs: Vec<String> =
                    this.visible_log().into_iter().filter(|x| x.contains("ERROR") || x.contains("WARNING")).rev().take(80).collect();
                ui.columns(2, |cols| {
                    if this.playing {
                        cols[0].label(egui::RichText::new("Running game").color(theme::TEXT_MUTED));
                    } else {
                        crate::forge_ui::empty(&mut cols[0], "play", "The game is not running", "Press Play to inspect it.");
                    }
                    egui::ScrollArea::vertical().id_salt("eng_rtree").auto_shrink([false, false]).show(&mut cols[0], |ui| {
                        if !this.remote.is_null() {
                            let rt = this.remote.clone();
                            this.remote_row(ui, &rt, 0);
                        } else {
                            for e in &errs {
                                ui.label(egui::RichText::new(e).monospace().size(crate::theme::text::SMALL).color(crate::theme::DANGER));
                            }
                        }
                    });
                    egui::ScrollArea::vertical().id_salt("eng_rprops").auto_shrink([false, false]).show(&mut cols[1], |ui| {
                        let rprops = this.remote_props.clone();
                        let rsel = this.remote_sel.clone();
                        for (n, v) in &rprops {
                            theme::row(ui, |ui| {
                                ui.add_sized(
                                    [110.0, 16.0],
                                    egui::Label::new(egui::RichText::new(n).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY))
                                        .truncate(),
                                );
                                let eid = egui::Id::unique(("rprop", &rsel, n));
                                let mut buf: String = ui.data(|d| d.get_temp::<String>(eid)).unwrap_or_else(|| v.clone());
                                let r = ui.add(
                                    crate::theme::kit::TextEdit::singleline(&mut buf)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_width(f32::INFINITY),
                                );
                                if r.has_focus() {
                                    ui.data_mut(|d| d.insert_temp(eid, buf.clone()));
                                } else {
                                    ui.data_mut(|d| d.remove::<String>(eid));
                                }
                                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && buf != *v {
                                    acts.push(Act::Call("play_set", json!([rsel.clone(), n.clone(), buf.clone()]), Rk::Quiet));
                                    this.remote_at = Instant::now() - Duration::from_secs(5);
                                }
                            });
                        }
                    });
                });
            }
        }
    }

    fn remote_row(&mut self, ui: &mut egui::Ui, n: &Value, depth: usize) {
        let p = n["p"].as_str().unwrap_or(".").to_string();
        let on = self.remote_sel == p;
        theme::row(ui, |ui| {
            ui.add_space(depth as f32 * 12.0);
            let class = n["c"].as_str().unwrap_or("Node").to_string();
            let (spot, _) = ui.allocate_exact_size(egui::vec2(16.0, theme::ROW_H), egui::Sense::hover());
            super::kind_glyphs::paint(
                ui.painter(),
                spot.center(),
                super::kinds::glyph_of(&class),
                super::kinds::family_color(super::kinds::family(&class)),
            );
            if crate::theme::kit::selectable_label(ui, on, format!("{} ({})", n["n"].as_str().unwrap_or(""), super::kinds::pretty(&class)))
                .clicked()
            {
                self.remote_sel = p.clone();
                self.remote_at = Instant::now() - Duration::from_secs(5);
            }
        });
        if let Some(a) = n["k"].as_array() {
            for c in a {
                self.remote_row(ui, c, depth + 1);
            }
        }
    }

    pub(super) fn dialogs(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        self.ops_frame(ctx, acts);
        self.parts_windows(ctx);
        let Some(proj) = self.project() else { return };
        let mut close = false;
        let node_tree: Vec<(String, String, bool)> = self.xf.x.class_tree.clone();
        let custom_types: Vec<super::addons::CustomType> = if matches!(self.dlg, Some(Dlg::AddNode { .. })) {
            self.project().map(|p| super::addons::enabled_types(&p)).unwrap_or_default()
        } else {
            vec![]
        };
        let node_recent: Vec<String> = self.xf.x.recent_nodes.clone();
        let mut new_recent: Option<String> = None;
        let _classes = self.classes.clone();
        let sel_class =
            self.scene.as_ref().and_then(|s| find(&s.tree, &self.sel)).and_then(|n| n["c"].as_str()).unwrap_or("Node").to_string();
        let mut unsaved: Option<(String, u8)> = None;
        let mut rename_req: Option<(PathBuf, String, String, bool, Option<u32>)> = None;
        let mut goto_req: Option<u32> = None;
        let mut search_req: Option<String> = None;
        let anchor = egui::Align2::CENTER_CENTER;
        let enter: bool = theme::enter_ctx(ctx);
        let esc: bool = theme::esc_pressed(ctx) && self.dlg.is_some();
        match &mut self.dlg {
            None => {}
            Some(Dlg::AddNode { parent, q, name }) => {
                let (done, made) = super::add_part::window(ctx, parent, q, name, &node_tree, &node_recent, &custom_types, acts);
                if done {
                    close = true;
                }
                if let Some(class) = made {
                    new_recent = Some(class);
                }
            }
            Some(Dlg::FixErrors { count, first }) => {
                egui::Window::new("Fix errors first").collapsible(false).resizable(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    ui.set_width(380.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "The game cannot run until the errors in your scripts are fixed.{}",
                            if *count > 0 { "" } else { "" }
                        ))
                        .size(crate::theme::text::BODY)
                        .color(theme::TEXT),
                    );
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(first.clone()).monospace().size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
                    ui.add_space(8.0);
                    theme::row(ui, |ui| {
                        if theme::primary_button(ui, "", "Show problems", "Open the Problems panel").clicked() || enter {
                            acts.push(Act::ShowProblems);
                            close = true;
                        }
                        if crate::theme::btn(ui, "Close").clicked() || esc {
                            close = true;
                        }
                    });
                });
            }
            Some(Dlg::ClearCache) => {
                egui::Window::new("Clear the project cache").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| { theme::dialog_look(ui); ui.label("Removes the imported copies of pictures, sounds and models and the script cache. They are rebuilt the next time the engine starts, which can take a while on a large project. Project files are not touched."); theme::row(ui, |ui| { if theme::primary_button(ui, "", "Clear it", "").clicked() || enter { acts.push(Act::ClearCache); close = true; } if crate::theme::btn(ui, "Cancel").clicked() { close = true; } }); });
            }
            Some(Dlg::Instance { parent, q, list }) => {
                egui::Window::new("Place a scene").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    let qr = ui.add(crate::theme::kit::TextEdit::singleline(q).hint_text("Search scenes").desired_width(320.0));
                    theme::autofocus(&qr);
                    let ql = q.to_lowercase();
                    egui::ScrollArea::vertical().max_height(280.0).min_scrolled_height(240.0).show(ui, |ui| {
                        for s in list.iter() {
                            if !ql.is_empty() && !s.to_lowercase().contains(&ql) {
                                continue;
                            }
                            if crate::theme::kit::selectable_label(ui, false, s).clicked() {
                                acts.push(Act::Call("instance", json!([parent.clone(), s]), Rk::Mut));
                                close = true;
                            }
                        }
                        if list.is_empty() {
                            ui.label("No other scenes in this project yet.");
                        }
                    });
                    if crate::theme::btn(ui, "Cancel").clicked() {
                        close = true;
                    }
                });
            }
            Some(Dlg::NewScene { dir, name, root }) => {
                egui::Window::new("New scene").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    let nr = ui.add(crate::theme::kit::TextEdit::singleline(name).hint_text("scene name").desired_width(260.0));
                    theme::autofocus(&nr);
                    let roots = ["Node2D", "Node3D", "Control", "Node"];
                    crate::theme::kit::ComboBox::from_id_salt("newscene_root")
                        .selected_text(format!("Starts as: {}", super::kinds::label(roots[*root])))
                        .show_ui(ui, |ui| {
                            for (i, r) in roots.iter().enumerate() {
                                crate::theme::kit::selectable_value(ui, root, i, *r);
                            }
                        });
                    let file = format!("{}.tscn", name.trim().trim_end_matches(".tscn"));
                    let ok = !name.trim().is_empty() && !dir.join(&file).exists();
                    ui.label(
                        egui::RichText::new(res_path(&proj, &dir.join(&file))).color(theme::TEXT_MUTED).size(crate::theme::text::BODY),
                    );
                    theme::row(ui, |ui| {
                        crate::theme::enabled_group(ui, ok, "Type a name that is free and allowed", |ui| {
                            if theme::primary_button(ui, "", "Create", "Enter").clicked() || (enter && ok) {
                                let res = res_path(&proj, &dir.join(&file));
                                let rn: String = name
                                    .trim()
                                    .trim_end_matches(".tscn")
                                    .split('_')
                                    .map(|w| {
                                        let mut c = w.chars();
                                        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                                    })
                                    .collect();
                                unsaved =
                                    Some((format!("{res}|{}|{}", roots[*root], if rn.is_empty() { "Root".to_string() } else { rn }), 9));
                                close = true;
                            }
                        });
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Some(Dlg::NewScript { dir, name, attach, kind, template }) => {
                if super::scripts::new_script_window(ctx, dir, name, attach, kind, template, &proj, acts) {
                    close = true;
                }
            }
            Some(Dlg::NewFolder { dir, name }) => {
                egui::Window::new("New folder").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    let nr = ui.add(crate::theme::kit::TextEdit::singleline(name).desired_width(240.0));
                    theme::autofocus(&nr);
                    theme::row(ui, |ui| {
                        if (theme::primary_button(ui, "", "Create", "Enter").clicked() || enter) && !name.trim().is_empty() {
                            let made = dir.join(name.trim());
                            let fresh = !made.exists();
                            let _ = std::fs::create_dir_all(&made);
                            if fresh {
                                acts.push(Act::Created(vec![made]));
                            }
                            acts.push(Act::RefreshFiles);
                            close = true;
                        }
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Some(Dlg::RenameFile { path, name }) => {
                egui::Window::new("Rename").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    let nr = ui.add(crate::theme::kit::TextEdit::singleline(name).desired_width(260.0));
                    theme::autofocus(&nr);
                    crate::forge_ui::callout(
                        ui,
                        crate::forge_ui::Tone::Teal,
                        "Scenes, scripts and settings that point at this file are updated too.",
                    );
                    theme::row(ui, |ui| {
                        if (theme::primary_button(ui, "", "Rename", "Enter").clicked() || enter) && !name.trim().is_empty() {
                            let mut typed: String = name.trim().to_string();
                            if let Some(ext) = path.extension().filter(|_| path.is_file()) {
                                if !typed.contains('.') {
                                    typed = format!("{typed}.{}", ext.to_string_lossy());
                                }
                            }
                            let to = path.with_file_name(typed);
                            if !to.exists() || super::history::same_file_other_case(path, &to) {
                                acts.push(Act::RenameFile(path.clone(), to));
                            } else {
                                notify(Level::Error, "A file with that name already exists");
                            }
                            close = true;
                        }
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Some(Dlg::DeleteFile(path)) => {
                egui::Window::new("Delete").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    ui.label(format!("Delete {}?", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                    let users_id = egui::Id::unique(("delete_users", path.clone()));
                    let users: Vec<PathBuf> = match ui.data(|d| d.get_temp::<Vec<PathBuf>>(users_id)) {
                        Some(found) => found,
                        None => {
                            let found = super::refs::users_of(&proj, path);
                            ui.data_mut(|d| d.insert_temp(users_id, found.clone()));
                            found
                        }
                    };
                    if !users.is_empty() {
                        let names: Vec<String> =
                            users.iter().take(6).map(|u| u.strip_prefix(&proj).unwrap_or(u).to_string_lossy().into_owned()).collect();
                        let more = if users.len() > 6 { format!(" and {} more", users.len() - 6) } else { String::new() };
                        crate::forge_ui::callout(
                            ui,
                            crate::forge_ui::Tone::Gold,
                            &format!("Still used by {}{more}. They will show it as missing.", names.join(", ")),
                        );
                    }
                    crate::forge_ui::callout(
                        ui,
                        crate::forge_ui::Tone::Teal,
                        "It goes to the project's trash and Edit > Undo brings it back.",
                    );
                    theme::row(ui, |ui| {
                        if crate::theme::btn_any(ui, eframe::egui::RichText::new("Delete").color(crate::theme::DANGER)).clicked() || enter {
                            acts.push(Act::DeleteFile(path.clone()));
                            close = true;
                        }
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Some(Dlg::Unsaved(target)) => {
                egui::Window::new("Unsaved changes").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    ui.label("The open scene has changes.");
                    theme::row(ui, |ui| {
                        if theme::primary_button(ui, "", "Save and open", "Enter").clicked() || enter {
                            unsaved = Some((target.clone(), 1));
                            close = true;
                        }
                        if crate::theme::btn_any(ui, eframe::egui::RichText::new("Discard").color(crate::theme::DANGER)).clicked() {
                            unsaved = Some((target.clone(), 2));
                            close = true;
                        }
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Some(Dlg::Refs(title, rows)) => {
                egui::Window::new(title.clone()).collapsible(false).anchor(anchor, [0.0, 0.0]).default_width(520.0).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    egui::ScrollArea::vertical().max_height(320.0).min_scrolled_height(240.0).show(ui, |ui| {
                        if rows.is_empty() {
                            ui.label("Nothing found.");
                        }
                        for (p, l, c, t) in rows.iter() {
                            theme::row(ui, |ui| {
                                if crate::theme::kit::link(
                                    ui,
                                    format!("{}:{}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), l + 1),
                                )
                                .clicked()
                                {
                                    acts.push(Act::OpenAt(p.clone(), *l, *c));
                                    close = true;
                                }
                                ui.label(egui::RichText::new(t).monospace().size(crate::theme::text::BODY));
                            });
                        }
                    });
                    if crate::theme::btn(ui, "Close").clicked() {
                        close = true;
                    }
                });
            }
            Some(Dlg::Rename { path, old, new, project, local_line }) => {
                egui::Window::new(format!("Rename {old}")).collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    let r = ui.add(crate::theme::kit::TextEdit::singleline(new).desired_width(260.0));
                    if !r.has_focus() && !r.lost_focus() {
                        r.request_focus();
                    }
                    if super::csharp_ui::is_cs_path(path) {
                        ui.label(
                            egui::RichText::new("Every use in your C# code is renamed.")
                                .color(theme::TEXT_MUTED)
                                .size(crate::theme::text::BODY),
                        );
                    } else if local_line.is_none() {
                        crate::theme::kit::checkbox(ui, project, "Also in the other scripts of the project (text match)");
                    } else {
                        ui.label(
                            egui::RichText::new("A local name: only this function changes.")
                                .color(theme::TEXT_MUTED)
                                .size(crate::theme::text::BODY),
                        );
                    }
                    let ok = !new.trim().is_empty() && *new != *old && new.chars().all(|c| c.is_alphanumeric() || c == '_');
                    theme::row(ui, |ui| {
                        crate::theme::enabled_group(ui, ok, "Type a new name that is free and allowed", |ui| {
                            if theme::primary_button(ui, "", "Rename", "Enter").clicked()
                                || (ok && r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                            {
                                rename_req = Some((path.clone(), old.clone(), new.trim().to_string(), *project, *local_line));
                                close = true;
                            }
                        });
                        if crate::theme::btn(ui, "Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            }
            Some(Dlg::GotoLine(t)) => {
                egui::Window::new("Go to line").collapsible(false).anchor(anchor, [0.0, 0.0]).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    let r = ui.add(crate::theme::kit::TextEdit::singleline(t).desired_width(120.0));
                    if !r.has_focus() && !r.lost_focus() {
                        r.request_focus();
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if let Ok(n) = t.trim().parse::<u32>() {
                            goto_req = Some(n.saturating_sub(1));
                        }
                        close = true;
                    }
                    if crate::theme::btn(ui, "Cancel").clicked() {
                        close = true;
                    }
                });
            }
            Some(Dlg::FindFiles { q, results }) => {
                egui::Window::new("Find in files").collapsible(false).anchor(anchor, [0.0, 0.0]).default_width(560.0).show(ctx, |ui| {
                    theme::dialog_look(ui);
                    let r = ui.add(
                        crate::theme::kit::TextEdit::singleline(q)
                            .hint_text("Text to find in the project's scripts and scenes")
                            .desired_width(f32::INFINITY),
                    );
                    if !r.has_focus() && results.is_empty() && q.is_empty() {
                        r.request_focus();
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !q.is_empty() {
                        search_req = Some(q.clone());
                    }
                    {
                        let rid = egui::Id::unique("find_replace");
                        let pid = egui::Id::unique("find_pick");
                        let mut repl: String = ui.data(|d| d.get_temp::<String>(rid)).unwrap_or_default();
                        let mut picked: Vec<bool> = ui.data(|d| d.get_temp::<Vec<bool>>(pid)).unwrap_or_default();
                        if picked.len() != results.len() {
                            picked = vec![true; results.len()];
                        }
                        theme::row(ui, |ui| {
                            ui.label("Replace with");
                            ui.add(
                                crate::theme::kit::TextEdit::singleline(&mut repl)
                                    .hint_text("leave empty to only search")
                                    .desired_width(260.0),
                            );
                        });
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            for (i, (p, l, t)) in results.iter().enumerate() {
                                theme::row(ui, |ui| {
                                    if !repl.is_empty() {
                                        crate::forge_ui::toggle(ui, &mut picked[i], "", "");
                                    }
                                    if crate::theme::kit::link(
                                        ui,
                                        format!("{}:{}", p.strip_prefix(&proj).unwrap_or(p).to_string_lossy(), l + 1),
                                    )
                                    .clicked()
                                    {
                                        acts.push(Act::OpenAt(p.clone(), *l, 0));
                                        close = true;
                                    }
                                    ui.label(egui::RichText::new(t).monospace().size(crate::theme::text::BODY));
                                });
                                if !repl.is_empty() && picked[i] {
                                    ui.label(
                                        egui::RichText::new(format!("      becomes: {}", super::refs::replace_all_ci(t, q, &repl)))
                                            .monospace()
                                            .size(crate::theme::text::SMALL)
                                            .color(theme::ACCENT),
                                    );
                                }
                            }
                        });
                        theme::row(ui, |ui| {
                            let count = picked.iter().filter(|x| **x).count();
                            if !repl.is_empty() && crate::theme::btn_any(ui, format!("Replace in {count} place(s)")).clicked() {
                                acts.push(Act::ReplaceInFiles {
                                    picks: results
                                        .iter()
                                        .zip(picked.iter())
                                        .filter(|(_, on)| **on)
                                        .map(|((p, l, _), _)| (p.clone(), *l))
                                        .collect(),
                                    q: q.clone(),
                                    repl: repl.clone(),
                                });
                                close = true;
                            }
                            if crate::theme::btn(ui, "Close").clicked() {
                                close = true;
                            }
                        });
                        ui.data_mut(|d| {
                            d.insert_temp(rid, repl);
                            d.insert_temp(pid, picked);
                        });
                    }
                });
            }
        }
        if esc {
            close = true;
        }
        if let Some((t, mode)) = unsaved {
            match mode {
                1 => {
                    acts.push(Act::Call("save", json!([]), Rk::Saved(false)));
                    acts.push(Act::Call("open", json!([t.clone()]), Rk::Open(t)));
                }
                2 => {
                    self.forget_recovery();
                    acts.push(Act::Call("open", json!([t.clone()]), Rk::Open(t)));
                }
                _ => {
                    let mut p = t.split('|');
                    if let (Some(res), Some(cls), Some(nm)) = (p.next(), p.next(), p.next()) {
                        if self.scene.as_ref().is_some_and(|s| s.dirty) {
                            acts.push(Act::Call("save", json!([]), Rk::Saved(false)));
                        }
                        acts.push(Act::Call("new", json!([res, cls, nm]), Rk::Open(res.to_string())));
                        acts.push(Act::RefreshFiles);
                    }
                }
            }
        }
        if let Some((p, old, new, project, local)) = rename_req {
            self.apply_rename(&p, &old, &new, project, local);
        }
        if let Some(l) = goto_req {
            if self.center > 0 {
                if let Some(f) = self.open_files.get_mut(self.center - 1) {
                    f.goto = Some((l as usize, 0));
                }
            }
        }
        if let Some(q) = search_req {
            let res = self.search_project(&q);
            if let Some(Dlg::FindFiles { results, .. }) = &mut self.dlg {
                *results = res;
            }
        }
        if let Some(class) = new_recent {
            self.xf.x.recent_nodes.retain(|c| *c != class);
            self.xf.x.recent_nodes.insert(0, class);
            self.xf.x.recent_nodes.truncate(8);
        }
        if self.dlg.as_ref().is_some_and(|d| !matches!(d, Dlg::Unsaved(_))) && theme::pressed_outside_windows(ctx) {
            close = true;
        }
        if close {
            self.dlg = None;
        }
        let _ = sel_class;
    }
}

impl Engine {
    fn apply_rename(&mut self, path: &Path, old: &str, new: &str, project: bool, local: Option<u32>) {
        if super::csharp_ui::is_cs_path(path) {
            self.cs_rename(path, old, new);
            return;
        }
        let apply = |text: &str, style: crate::ember::Style, range: Option<(u32, u32)>| -> String {
            let mut refs = eide::references(text, style, old, range);
            refs.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
            let mut lines: Vec<Vec<char>> = text.split('\n').map(|l| l.chars().collect()).collect();
            for (l, c, n) in refs {
                if let Some(line) = lines.get_mut(l as usize) {
                    let (c, n) = (c as usize, n as usize);
                    if c + n <= line.len() {
                        line.splice(c..c + n, new.chars());
                    }
                }
            }
            lines.into_iter().map(|l| l.into_iter().collect::<String>()).collect::<Vec<_>>().join("\n")
        };
        if local.is_none()
            && let Some(f) = self.open_files.iter().find(|f| f.path == path)
            && super::refs::exports_var(&f.text, old)
        {
            let runtime = if path.extension().is_some_and(|e| e == "kn") { path.with_extension("gd") } else { path.to_path_buf() };
            let res = self.res_of(&runtime);
            self.call("rename_export", json!([old, new, res]), Rk::Quiet);
        }
        if let Some(f) = self.open_files.iter_mut().find(|f| f.path == path) {
            let st = Self::style_of(f);
            let range = local.and_then(|l| eide::function_range(&f.text, st, l));
            f.text = apply(&f.text, st, range);
        }
        if project && local.is_none() {
            let rows = self.project_refs(old, path, crate::ember::Style::Gd);
            let mut files: Vec<PathBuf> = rows.into_iter().map(|r| r.0).collect();
            files.sort();
            files.dedup();
            if let Some(root) = self.project() {
                let defining: Vec<String> = files
                    .iter()
                    .filter(|p| std::fs::read_to_string(p).is_ok_and(|t| super::refs::exports_var(&t, old)))
                    .map(|p| format!("res://{}", p.strip_prefix(&root).unwrap_or(p).to_string_lossy().replace('\\', "/")))
                    .collect();
                if !defining.is_empty() {
                    let n = super::refs::rename_property_in_scenes(&root, &defining, old, new);
                    if n > 0 {
                        notify(Level::Info, format!("Renamed the saved {old} values in {n} scene(s)"));
                    }
                }
            }
            for p in files {
                if let Ok(t) = std::fs::read_to_string(&p) {
                    let st = if p.extension().is_some_and(|x| x == "kn") { crate::ember::detect(&t) } else { crate::ember::Style::Gd };
                    let nt = apply(&t, st, None);
                    if nt != t {
                        if let Some(f) = self.open_files.iter_mut().find(|f| f.path == p) {
                            f.text = nt.clone();
                            f.saved = nt.clone();
                        }
                        let _ = crate::util::files::save_file(&p, nt);
                    }
                }
            }
        }
        if !project
            && local.is_none()
            && let Some(root) = self.project()
        {
            let runtime = if path.extension().is_some_and(|e| e == "kn") { path.with_extension("gd") } else { path.to_path_buf() };
            let res = format!("res://{}", runtime.strip_prefix(&root).unwrap_or(&runtime).to_string_lossy().replace('\\', "/"));
            let scenes = super::refs::rename_method_for_script(&root, &res, old, new);
            self.call("rename_connections", json!([old, new, res]), Rk::Quiet);
            if scenes > 0 {
                notify(Level::Info, format!("Updated signal connections in {scenes} scene(s)"));
            }
        }
        if project && local.is_none() {
            if let Some(root) = self.project() {
                let scenes = super::refs::rename_method_in_scenes(&root, old, new);
                self.call("rename_connections", json!([old, new, ""]), Rk::Quiet);
                if scenes > 0 {
                    notify(Level::Info, format!("Updated signal connections in {scenes} scene(s)"));
                }
            }
        }
        notify(Level::Success, format!("Renamed {old} to {new}"));
    }
    pub(super) fn search_project(&self, q: &str) -> Vec<(PathBuf, u32, String)> {
        let Some(root) = self.project() else { return vec![] };
        let ql = q.to_lowercase();
        let files =
            crate::util::files::source_files(&root, &["gd", "kn", "cs", "tscn", "tres", "gdshader", "cfg", "kgame", "json", "md", "txt"]);
        let mut out = vec![];
        for p in files {
            let Ok(t) = std::fs::read_to_string(&p) else { continue };
            for (i, l) in t.lines().enumerate() {
                if l.to_lowercase().contains(&ql) {
                    out.push((p.clone(), i as u32, l.trim().chars().take(140).collect()));
                    if out.len() >= 400 {
                        return out;
                    }
                }
            }
        }
        out
    }
}

pub(super) fn subtree_matches(n: &Value, q: &str) -> bool {
    n["n"].as_str().is_some_and(|x| x.to_lowercase().contains(q))
        || n["c"].as_str().is_some_and(|x| x.to_lowercase().contains(q))
        || n["k"].as_array().is_some_and(|a| a.iter().any(|k| subtree_matches(k, q)))
}

pub(super) fn scene_kind(class: &str) -> String {
    match class {
        "Node2D" => "2D scene".into(),
        "Node3D" => "3D scene".into(),
        "Control" => "screen".into(),
        "Node" | "" => "scene".into(),
        other => format!("{} scene", super::kinds::label(other).to_lowercase()),
    }
}

pub(super) fn drop_into_node(acts: &mut Vec<Act>, path: &str, p: &str) {
    if let Some(id) = p.strip_prefix("part:") {
        acts.push(Act::Part(super::parts_ui::PartCmd::Add(id.to_string(), Some(path.to_string()))));
    } else if p.ends_with(".tscn") || p.ends_with(".scn") || [".glb", ".gltf", ".fbx"].iter().any(|e| p.ends_with(e)) {
        acts.push(Act::Call("instance", json!([path, p]), Rk::Mut));
    } else if [".png", ".jpg", ".jpeg", ".webp", ".svg"].iter().any(|e| p.ends_with(e)) {
        acts.push(Act::Call("add_image", json!([path, p]), Rk::Mut));
    }
}

pub(super) fn scenes_in(root: &Path) -> Vec<String> {
    super::scene_ops::project_files(root, &["tscn"])
}

fn effect_button(ui: &mut egui::Ui, acts: &mut Vec<Act>, bus: usize, slot: usize, effect: &Value) {
    let name = effect["c"].as_str().unwrap_or("").trim_start_matches("AudioEffect").to_string();
    let enabled = effect["on"].as_bool().unwrap_or(true);
    let title = if enabled { format!("{name} ▾") } else { format!("{name} (off) ▾") };
    let button = crate::theme::kit::MenuButton::new(title).config(crate::theme::kit::settings_menu_config());
    button.ui(ui, |ui| {
        ui.set_min_width(300.0);
        let mut on = enabled;
        if crate::theme::kit::checkbox(ui, &mut on, "On").changed() {
            acts.push(Act::Call("bus_set", json!([bus, "fx_on", slot, on]), Rk::Quiet));
        }
        for setting in effect["p"].as_array().into_iter().flatten() {
            let key = setting["n"].as_str().unwrap_or("");
            let label = key.replace(['_', '/'], " ");
            let send = |value: Value| Act::Call("bus_set", json!([bus, "fx_set", slot, key, value]), Rk::Quiet);
            ui.horizontal(|ui| {
                ui.add_sized([120.0, 18.0], egui::Label::new(egui::RichText::new(&label).size(crate::theme::text::BODY)).truncate());
                if setting["t"].as_i64() == Some(1) {
                    let mut flag = setting["v"].as_bool().unwrap_or(false);
                    if crate::theme::kit::checkbox(ui, &mut flag, "").changed() {
                        acts.push(send(json!(flag)));
                    }
                } else if let Some(names) = setting["names"].as_array() {
                    let at = setting["v"].as_f64().unwrap_or(0.0) as usize;
                    let text = |i: usize| names.get(i).and_then(|n| n.as_str()).map_or("?", |n| n.split(':').next().unwrap_or(n));
                    crate::theme::kit::ComboBox::from_id_salt(("fx_enum", bus, slot, key)).selected_text(text(at)).show_ui(ui, |ui| {
                        for i in 0..names.len() {
                            if crate::theme::kit::selectable_label(ui, i == at, text(i)).clicked() {
                                acts.push(send(json!(i)));
                            }
                        }
                    });
                } else {
                    let mut number = setting["v"].as_f64().unwrap_or(0.0);
                    let changed = match (setting["min"].as_f64(), setting["max"].as_f64()) {
                        (Some(low), Some(high)) => ui.add(crate::theme::kit::Slider::new(&mut number, low..=high)).changed(),
                        _ => ui.add(crate::theme::kit::DragValue::new(&mut number).speed(0.01)).changed(),
                    };
                    if changed {
                        acts.push(send(json!(number)));
                    }
                }
            });
        }
        if crate::theme::btn_any(ui, eframe::egui::RichText::new("Remove effect").color(crate::theme::DANGER)).clicked() {
            acts.push(Act::Call("bus_set", json!([bus, "fx_remove", slot]), Rk::Quiet));
            ui.close();
        }
    });
}

fn value_children(
    ui: &mut egui::Ui,
    value: &super::dbg::Var,
    inside: &std::collections::HashMap<u64, Vec<(String, super::dbg::Var)>>,
    salt: &str,
    depth: usize,
    look: &mut Option<u64>,
) {
    use super::dbg::Var;
    if depth > 6 {
        return;
    }
    let rows: Vec<(String, Var)> = match value {
        Var::Arr(items) if !items.is_empty() => items.iter().take(200).enumerate().map(|(i, v)| (format!("[{i}]"), v.clone())).collect(),
        Var::Dict(pairs) if !pairs.is_empty() => pairs.iter().take(200).map(|(k, v)| (k.show(), v.clone())).collect(),
        Var::Obj(id) => match inside.get(id) {
            Some(fields) => fields.clone(),
            None => return,
        },
        _ => return,
    };
    egui::CollapsingHeader::new(
        egui::RichText::new(format!("{} inside", rows.len())).size(crate::theme::text::SMALL).color(theme::TEXT_MUTED),
    )
    .id_salt(("var_inside", salt, depth))
    .show(ui, |ui| {
        for (name, child) in rows {
            theme::row(ui, |ui| {
                ui.add_sized(
                    [110.0, 16.0],
                    egui::Label::new(egui::RichText::new(&name).size(crate::theme::text::SMALL).color(theme::TEXT_SECONDARY)).truncate(),
                );
                ui.label(egui::RichText::new(child.show()).monospace().size(crate::theme::text::SMALL));
                if let Var::Obj(id) = child {
                    if id != 0 && !inside.contains_key(&id) && theme::sbtn(ui, "look inside").clicked() {
                        *look = Some(id);
                    }
                }
            });
            value_children(ui, &child, inside, &format!("{salt}/{name}"), depth + 1, look);
        }
    });
}
