use super::anim_ed::{TRACK_KINDS, snapped};
use super::dope_sheet::{EASES, ease_curve, nice_step};
use super::*;
use crate::ui::window;
use eframe::egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};

const LOOPS: [&str; 3] = ["Once", "Loop", "Ping-pong"];
const PARTS: [Color32; 4] = [crate::theme::AXIS_X, crate::theme::AXIS_Y, crate::theme::AXIS_Z, crate::theme::TEXT_SECONDARY];
const ROW: f32 = 25.0;
const PAD: f32 = 14.0;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    Keys,
    Curves,
    States,
    Frames,
}

#[derive(Clone, Copy, PartialEq)]
enum Icon {
    Previous,
    Play,
    Pause,
    Stop,
    Next,
    Loop,
}

pub(super) fn parts_of(text: &str) -> Option<(String, Vec<f32>)> {
    let text = text.trim();
    if let Ok(number) = text.parse::<f32>() {
        return Some((String::new(), vec![number]));
    }
    let (head, rest) = text.split_once('(')?;
    if !matches!(head, "Vector2" | "Vector3" | "Vector4" | "Vector2i" | "Vector3i" | "Color") {
        return None;
    }
    let numbers: Option<Vec<f32>> = rest.strip_suffix(')')?.split(',').map(|part| part.trim().parse::<f32>().ok()).collect();
    let numbers = numbers?;
    if numbers.is_empty() || numbers.len() > 4 {
        return None;
    }
    Some((head.to_string(), numbers))
}

pub(super) fn text_of(head: &str, numbers: &[f32]) -> String {
    let show = |v: &f32| -> String {
        let text = format!("{v:.4}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        if text.is_empty() || text == "-" || text == "-0" { "0".into() } else { text.to_string() }
    };
    if head.is_empty() {
        return numbers.first().map(show).unwrap_or_default();
    }
    let whole = head.ends_with('i');
    format!(
        "{head}({})",
        numbers.iter().map(|v| if whole { format!("{}", v.round() as i64) } else { show(v) }).collect::<Vec<_>>().join(", ")
    )
}

fn part_name(head: &str, index: usize) -> &'static str {
    if head.is_empty() {
        return "Value";
    }
    if head == "Color" {
        return ["R", "G", "B", "A"][index.min(3)];
    }
    ["X", "Y", "Z", "W"][index.min(3)]
}

pub(super) fn track_target(path: &str, kind: i64) -> (String, String) {
    let (node, property) = match path.split_once(':') {
        Some((node, property)) => (node.to_string(), property.to_string()),
        None => (path.to_string(), String::new()),
    };
    let text = match kind {
        5 => "call a method".to_string(),
        7 => "play sound".to_string(),
        8 => "play animation".to_string(),
        1 => {
            if property.is_empty() {
                "position (3D)".to_string()
            } else {
                format!("{property} position")
            }
        }
        2 => {
            if property.is_empty() {
                "rotation (3D)".to_string()
            } else {
                format!("{property} rotation")
            }
        }
        3 => {
            if property.is_empty() {
                "size (3D)".to_string()
            } else {
                format!("{property} size")
            }
        }
        6 => format!("{property} (bezier)"),
        _ => property,
    };
    (node, text)
}

pub(super) fn from_root(player: &str, relative: &str) -> String {
    let mut parts: Vec<&str> = player.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    parts.pop();
    for piece in relative.split('/') {
        match piece {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() { ".".into() } else { parts.join("/") }
}

fn icon_button(ui: &mut egui::Ui, icon: Icon, lit: bool, name: &str, tip: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(28.0, 26.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, name));
    let primary = matches!(icon, Icon::Play | Icon::Pause);
    let painter = ui.painter();
    let fill = if primary {
        theme::ACCENT
    } else if lit {
        theme::SELECTED
    } else if response.hovered() {
        theme::CONTROL
    } else {
        theme::DOCK
    };
    painter.rect_filled(rect, 5.0, fill);
    if lit && !primary {
        painter.rect_stroke(rect, 5.0, Stroke::new(1.0, theme::ACCENT_FILL), StrokeKind::Inside);
    }
    let colour = if primary {
        theme::BACKGROUND
    } else if lit {
        theme::ACCENT
    } else {
        theme::TEXT_SECONDARY
    };
    let stroke = Stroke::new(1.5, colour);
    let c = rect.center();
    let triangle = |at: f32, way: f32| {
        egui::Shape::convex_polygon(
            vec![c + vec2(at - 3.5 * way, -5.0), c + vec2(at + 4.0 * way, 0.0), c + vec2(at - 3.5 * way, 5.0)],
            colour,
            Stroke::NONE,
        )
    };
    match icon {
        Icon::Play => {
            painter.add(triangle(0.5, 1.0));
        }
        Icon::Pause => {
            for x in [-2.8, 2.8] {
                painter.rect_filled(Rect::from_center_size(c + vec2(x, 0.0), vec2(3.0, 10.0)), 1.0, colour);
            }
        }
        Icon::Stop => {
            painter.rect_filled(Rect::from_center_size(c, vec2(9.0, 9.0)), 1.5, colour);
        }
        Icon::Previous => {
            painter.add(triangle(1.0, -1.0));
            painter.line_segment([c + vec2(-5.0, -5.0), c + vec2(-5.0, 5.0)], stroke);
        }
        Icon::Next => {
            painter.add(triangle(-1.0, 1.0));
            painter.line_segment([c + vec2(5.0, -5.0), c + vec2(5.0, 5.0)], stroke);
        }
        Icon::Loop => {
            painter.add(egui::Shape::line(vec![c + vec2(-5.5, 1.0), c + vec2(-5.5, -3.5), c + vec2(4.5, -3.5)], stroke));
            painter.add(egui::Shape::line(vec![c + vec2(5.5, -1.0), c + vec2(5.5, 3.5), c + vec2(-4.5, 3.5)], stroke));
            painter.add(egui::Shape::line(vec![c + vec2(2.0, -6.0), c + vec2(4.8, -3.5), c + vec2(2.0, -1.0)], stroke));
            painter.add(egui::Shape::line(vec![c + vec2(-2.0, 1.0), c + vec2(-4.8, 3.5), c + vec2(-2.0, 6.0)], stroke));
        }
    }
    response.on_hover_text(tip).clicked()
}

fn toggle_button(ui: &mut egui::Ui, on: &mut bool, text: &str, dot: Option<Color32>, tip: &str) {
    let font = FontId::new(crate::theme::text::BODY, theme::semibold());
    let lead = if dot.is_some() { 16.0 } else { 0.0 };
    let width = ui.painter().layout_no_wrap(text.to_string(), font.clone(), theme::TEXT).size().x + 20.0 + lead;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 26.0), Sense::click());
    let lit = *on;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, text));
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        5.0,
        if lit {
            theme::SELECTED
        } else if response.hovered() {
            theme::CONTROL
        } else {
            theme::DOCK
        },
    );
    if lit {
        painter.rect_stroke(rect, 5.0, Stroke::new(1.0, theme::ACCENT_FILL), StrokeKind::Inside);
    }
    if let Some(colour) = dot {
        painter.circle_filled(pos2(rect.left() + 15.0, rect.center().y), if lit { 5.0 } else { 4.0 }, colour);
    }
    painter.text(
        pos2(rect.left() + 10.0 + lead, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        if lit { theme::TEXT } else { theme::TEXT_SECONDARY },
    );
    if response.on_hover_text(tip).clicked() {
        *on = !lit;
    }
}

fn diamond(painter: &egui::Painter, at: Pos2, colour: Color32, picked: bool) {
    let size = if picked { 7.0 } else { 5.5 };
    painter.add(egui::Shape::convex_polygon(
        vec![at + vec2(0.0, -size), at + vec2(size, 0.0), at + vec2(0.0, size), at + vec2(-size, 0.0)],
        if picked { theme::TEXT } else { colour },
        Stroke::new(if picked { 1.8 } else { 1.0 }, if picked { theme::ACCENT } else { theme::BACKGROUND }),
    ));
}

struct Key {
    time: f32,
    text: String,
    ease: f32,
}

fn keys_of(track: &Value) -> Vec<Key> {
    track["k"]
        .as_array()
        .map(|list| {
            list.iter()
                .enumerate()
                .map(|(i, t)| Key {
                    time: t.as_f64().unwrap_or(0.0) as f32,
                    text: track["s"][i]
                        .as_str()
                        .map(String::from)
                        .or_else(|| track["kv"][i].as_f64().map(|v| v.to_string()))
                        .unwrap_or_default(),
                    ease: track["kt"][i].as_f64().unwrap_or(1.0) as f32,
                })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Default)]
struct Edits {
    moved: Option<(usize, usize, f32)>,
    deleted: Option<(usize, usize)>,
    eased: Option<(usize, usize, f32)>,
    valued: Option<(usize, usize, String)>,
    duplicated: Option<(usize, f32, String)>,
    seek: Option<f32>,
}

impl Engine {
    fn node_info(&self, path: &str) -> Option<(String, String)> {
        let scene = self.scene.as_ref()?;
        let node = find(&scene.tree, path)?;
        Some((node["n"].as_str().unwrap_or(path).to_string(), node["c"].as_str().unwrap_or("").to_string()))
    }

    pub(super) fn animator_in_view(&self) -> Option<String> {
        let scene = self.scene.as_ref()?;
        let selected = find(&scene.tree, &self.sel);
        if let Some(node) = selected {
            if node["c"].as_str() == Some("AnimationPlayer") {
                return Some(self.sel.clone());
            }
            if let Some(child) = node["k"].as_array().into_iter().flatten().find(|child| child["c"].as_str() == Some("AnimationPlayer")) {
                return child["p"].as_str().map(String::from);
            }
        }
        if self.anim_for.is_empty() || find(&scene.tree, &self.anim_for).is_none_or(|node| node["c"].as_str() != Some("AnimationPlayer")) {
            return None;
        }
        let base = from_root(&self.anim_for, "");
        let inside = self.sel.is_empty() || base == "." || self.sel == base || self.sel.starts_with(&format!("{base}/"));
        if inside || self.xf.x.dope.record { Some(self.anim_for.clone()) } else { None }
    }

    pub(super) fn anim_sync(&mut self, acts: &mut Vec<Act>) {
        let Some(player) = self.animator_in_view() else { return };
        if self.anim_for != player {
            self.anim_for = player.clone();
            self.anim_time = 0.0;
            self.anim_play = false;
            self.xf.x.anim_stale = false;
            self.anims = Value::Null;
            self.xf.x.dope.sel = None;
            self.xf.x.dope.track = 0;
            acts.push(Act::Call("anims", json!([player]), Rk::Anims));
        } else if self.xf.x.anim_stale {
            self.xf.x.anim_stale = false;
            acts.push(Act::Call("anims", json!([player]), Rk::Anims));
        }
        let names: Vec<String> =
            self.anims.as_array().map(|a| a.iter().filter_map(|x| x["n"].as_str().map(String::from)).collect()).unwrap_or_default();
        if !names.contains(&self.anim_cur) {
            if let Some(first) = names.iter().find(|n| *n != "RESET").or(names.first()) {
                self.anim_cur = first.clone();
                self.anim_time = 0.0;
            }
        }
    }

    fn anim_mode(&self) -> Mode {
        match self.bottom {
            Bottom::States => Mode::States,
            Bottom::Frames => Mode::Frames,
            _ => {
                if self.xf.x.dope.curves {
                    Mode::Curves
                } else {
                    Mode::Keys
                }
            }
        }
    }

    pub(super) fn anim_modes(&mut self, ui: &mut egui::Ui) {
        let mut mode = self.anim_mode();
        if theme::segmented(
            ui,
            &mut mode,
            &[
                (Mode::Keys, "Keys", "Keys on a timeline"),
                (Mode::Curves, "Curves", "The picked track as a curve you can drag"),
                (Mode::States, "States", "The states of an AnimationTree"),
                (Mode::Frames, "Sprite frames", "Frame animations from a sprite sheet"),
            ],
        ) {
            match mode {
                Mode::Keys => {
                    self.bottom = Bottom::Anim;
                    self.xf.x.dope.curves = false;
                }
                Mode::Curves => {
                    self.bottom = Bottom::Anim;
                    self.xf.x.dope.curves = true;
                }
                Mode::States => self.bottom = Bottom::States,
                Mode::Frames => self.bottom = Bottom::Frames,
            }
        }
    }

    pub(super) fn anim_modes_short(&mut self, ui: &mut egui::Ui) {
        let current = match self.anim_mode() {
            Mode::Keys => "Keys",
            Mode::Curves => "Curves",
            Mode::States => "States",
            Mode::Frames => "Frames",
        };
        crate::theme::kit::menu_button(ui, format!("{current}  ▾"), |ui| {
            for (label, bottom, curves) in [
                ("Keys", Bottom::Anim, false),
                ("Curves", Bottom::Anim, true),
                ("States", Bottom::States, false),
                ("Sprite frames", Bottom::Frames, false),
            ] {
                if crate::theme::kit::selectable_label(
                    ui,
                    self.bottom == bottom && (bottom != Bottom::Anim || self.xf.x.dope.curves == curves),
                    label,
                )
                .clicked()
                {
                    self.bottom = bottom;
                    if bottom == Bottom::Anim {
                        self.xf.x.dope.curves = curves;
                    }
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Keys, curves, states or sprite frames");
    }

    fn easy_start(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let Some((name, class)) = self.node_info(if self.sel.is_empty() { "." } else { &self.sel }) else {
            crate::forge_ui::empty(ui, "dope", "No scene open", "Open a scene, then pick the node you want to animate.");
            return;
        };
        let target: String = if self.sel.is_empty() { ".".into() } else { self.sel.clone() };
        let player = if self.anim_for.is_empty() { None } else { self.animator_in_view() };
        let mut pick: Option<u8> = None;
        egui::ScrollArea::vertical().id_salt("anim_start").auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(14.0);
            ui.vertical_centered(|ui| {
                let heading = if player.is_some() { "No animations here yet".to_string() } else { format!("{name} has no animations yet") };
                ui.add(
                    egui::Label::new(
                        RichText::new(heading).font(FontId::new(crate::theme::text::HEADING, theme::semibold())).color(theme::TEXT),
                    )
                    .wrap(),
                );
            });
            ui.add_space(12.0);
            let cards: [(u8, &str, &str, Color32); 3] = [
                (2, "pixels", "From a sprite sheet", theme::INFO),
                (1, "move", "Record movement", theme::ACCENT),
                (0, "dope", "Empty animation", theme::DECORATION),
            ];
            let columns = if ui.available_width() >= 540.0 { 3.0 } else { 1.0 };
            let width = if columns > 1.0 { 190.0 } else { ui.available_width().min(260.0) };
            let total = width * columns + 10.0 * (columns - 1.0);
            let left = ((ui.available_width() - total) * 0.5).max(0.0);
            let height = if columns > 1.0 { 82.0 } else { 44.0 };
            let rows = (3.0 / columns) as usize;
            let (area, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * height + (rows as f32 - 1.0) * 8.0), Sense::hover());
            for (index, (kind, icon, title, colour)) in cards.iter().enumerate() {
                let column = index % columns as usize;
                let row = index / columns as usize;
                let rect = Rect::from_min_size(
                    area.min + vec2(left + column as f32 * (width + 10.0), row as f32 * (height + 8.0)),
                    vec2(width, height),
                );
                let response = ui.interact(rect, ui.scope_id().with(("anim_card", index)), Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, *title));
                let painter = ui.painter();
                painter.rect(
                    rect,
                    8.0,
                    if response.hovered() { theme::CONTROL } else { theme::DOCK },
                    Stroke::new(1.0, if response.hovered() { theme::ACCENT_FILL } else { theme::SEPARATOR }),
                    StrokeKind::Inside,
                );
                let top = if columns > 1.0 {
                    crate::forge_ui::icon(painter, icon, pos2(rect.center().x, rect.top() + 24.0), *colour);
                    rect.top() + 56.0
                } else {
                    rect.center().y
                };
                theme::text_fit(
                    painter,
                    pos2(rect.center().x, top),
                    Align2::CENTER_CENTER,
                    title,
                    FontId::new(crate::theme::text::BODY, theme::semibold()),
                    theme::TEXT,
                    rect.width() - 16.0,
                    false,
                );
                if response.clicked() {
                    pick = Some(*kind);
                }
            }
        });
        let Some(kind) = pick else { return };
        if kind == 2 {
            if class == "AnimatedSprite2D" {
                self.bottom = Bottom::Frames;
            } else {
                acts.push(Act::Call("add", json!([target, "AnimatedSprite2D", "Frames"]), Rk::AnimStart(2)));
            }
            return;
        }
        match player {
            Some(player) => self.anim_begin(acts, &player, kind),
            None => acts.push(Act::Call("add", json!([target, "AnimationPlayer", "Moves"]), Rk::AnimStart(kind))),
        }
    }

    fn anim_begin(&mut self, acts: &mut Vec<Act>, player: &str, kind: u8) {
        let name = if kind == 1 { "move" } else { "new_animation" };
        self.anim_for = player.to_string();
        self.anim_cur = name.to_string();
        self.anim_time = 0.0;
        self.xf.x.dope.record = kind == 1;
        self.xf.x.dope.curves = false;
        self.bottom = Bottom::Anim;
        acts.push(Act::Call("anim_new", json!([player, name, 1.0]), Rk::Quiet));
        acts.push(Act::Call("anims", json!([player]), Rk::Anims));
    }

    pub(super) fn anim_started(&mut self, kind: u8, created: String) {
        self.need_refresh = true;
        if kind == 2 {
            self.select(created);
            self.bottom = Bottom::Frames;
            return;
        }
        self.xf.x.anim_wait = Some((created, kind));
    }

    pub(super) fn anim_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if let Some((player, kind)) = self.xf.x.anim_wait.clone() {
            if self.node_info(&player).is_some() {
                self.xf.x.anim_wait = None;
                self.anim_begin(acts, &player, kind);
            }
        }
        let player = self.animator_in_view();
        let list: Vec<Value> =
            if player.as_deref() == Some(self.anim_for.as_str()) { self.anims.as_array().cloned().unwrap_or_default() } else { vec![] };
        if player.as_deref() == Some(self.anim_for.as_str()) && self.anims.is_null() {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(RichText::new("Reading animations…").color(theme::TEXT_SECONDARY));
            });
            return;
        }
        let Some(player) = player.filter(|_| !list.is_empty()) else {
            self.easy_start(ui, acts);
            return;
        };
        let name = self.anim_cur.clone();
        let animation: Option<Value> = list.iter().find(|a| a["n"].as_str() == Some(&name)).cloned();
        let length = animation.as_ref().and_then(|a| a["len"].as_f64()).unwrap_or(1.0) as f32;
        let tracks: Vec<Value> = animation.as_ref().and_then(|a| a["tracks"].as_array().cloned()).unwrap_or_default();
        self.anim_toolbar(ui, acts, &player, &list, animation.as_ref(), &tracks, length);
        ui.add_space(4.0);
        let area = ui.available_rect_before_wrap();
        ui.allocate_rect(area, Sense::hover());
        let picked = self.xf.x.dope.sel.is_some();
        let key_width = if picked && area.width() >= 880.0 {
            224.0
        } else if picked && area.width() >= 520.0 {
            190.0
        } else {
            0.0
        };
        let list_width = if area.width() >= 640.0 && !(picked && area.width() < 880.0) { 164.0 } else { 0.0 };
        let mut edits = Edits::default();
        if list_width > 0.0 {
            let rect = Rect::from_min_size(area.min, vec2(list_width, area.height()));
            ui.painter().rect_filled(rect, 5.0, theme::BACKGROUND);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt("anim_list"));
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            self.anim_list(&mut child, acts, &player, &list);
        }
        let centre = Rect::from_min_max(
            pos2(area.left() + list_width + if list_width > 0.0 { 6.0 } else { 0.0 }, area.top()),
            pos2(area.right() - key_width - if key_width > 0.0 { 6.0 } else { 0.0 }, area.bottom()),
        );
        let mut middle = ui.new_child(egui::UiBuilder::new().max_rect(centre).id_salt("anim_tracks"));
        middle.set_clip_rect(centre.intersect(ui.clip_rect()));
        self.anim_tracks(&mut middle, acts, &player, &name, &tracks, length, &mut edits);
        if key_width > 0.0 {
            let rect = Rect::from_min_max(pos2(area.right() - key_width, area.top()), area.max);
            ui.painter().rect_filled(rect, 5.0, theme::BACKGROUND);
            let inner = rect.shrink2(vec2(10.0, 6.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).id_salt("anim_key_side"));
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            self.picked_key(&mut child, &name, &tracks, length, &mut edits);
        } else if picked && area.width() < 520.0 {
            let mut open = true;
            window::Window::new("Picked key")
                .id(egui::Id::unique("anim_key_float"))
                .open(&mut open)
                .default_width(230.0)
                .default_pos(pos2(area.right() - 250.0, area.top() - 80.0))
                .show(ui.ctx(), |ui| self.picked_key(ui, &name, &tracks, length, &mut edits));
            if !open {
                self.xf.x.dope.sel = None;
            }
        }
        let typing = ui.ctx().egui_wants_keyboard_input();
        let over = ui.rect_contains_pointer(area);
        // Shortcuts run before panels are drawn, so the panel claims Delete here and the keymap honours it on the next frame.
        self.xf.x.dope.owns_delete = over && picked;
        if !typing && over && ui.input(|i| i.key_pressed(egui::Key::Delete)) {
            if let Some(picked) = self.xf.x.dope.sel {
                edits.deleted = Some(picked);
            }
        }
        self.apply_edits(acts, &player, &name, animation.as_ref(), edits);
        let step = animation.as_ref().and_then(|a| a["step"].as_f64()).unwrap_or(0.1);
        self.anim_extras(ui.ctx(), acts, &player, &name, step);
    }

    fn apply_edits(&mut self, acts: &mut Vec<Act>, player: &str, name: &str, animation: Option<&Value>, edits: Edits) {
        let grid = animation.and_then(|a| a["step"].as_f64()).unwrap_or(0.1) as f32;
        let snapping = self.xf.x.anim.snap;
        let refresh = edits.moved.is_some()
            || edits.deleted.is_some()
            || edits.eased.is_some()
            || edits.valued.is_some()
            || edits.duplicated.is_some();
        if let Some((track, key, time)) = edits.moved {
            acts.push(Act::Call("anim_key_move", json!([player, name, track, key, snapped(time, grid, snapping)]), Rk::Quiet));
            self.xf.x.dope.sel = None;
        }
        if let Some((track, key, value)) = edits.eased {
            acts.push(Act::Call("anim_key_ease", json!([player, name, track, key, value]), Rk::Quiet));
        }
        if let Some((track, key, text)) = edits.valued {
            acts.push(Act::Call("anim_key_value", json!([player, name, track, key, text]), Rk::Toast));
        }
        if let Some((track, time, text)) = edits.duplicated {
            acts.push(Act::Call("anim_insert", json!([player, name, track, time, text]), Rk::Toast));
        }
        if let Some((track, key)) = edits.deleted {
            acts.push(Act::Call("anim_key_del", json!([player, name, track, key]), Rk::Quiet));
            self.xf.x.dope.sel = None;
        }
        if refresh {
            self.xf.x.dope.edit = None;
            acts.push(Act::Call("anims", json!([player]), Rk::Anims));
        }
        if let Some(time) = edits.seek {
            let time = snapped(time, grid, snapping);
            self.anim_time = time;
            self.anim_play = false;
            acts.push(Act::Call("anim_seek", json!([player, name, time]), Rk::Quiet));
        }
    }

    fn anim_create(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, player: &str) {
        ui.set_min_width(200.0);
        let field = ui.add(crate::theme::kit::TextEdit::singleline(&mut self.xf.x.dope.new_name).hint_text("name, like walk"));
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (crate::theme::btn(ui, "Create animation").clicked() || entered) && !self.xf.x.dope.new_name.trim().is_empty() {
            let name = std::mem::take(&mut self.xf.x.dope.new_name).trim().to_string();
            self.anim_cur = name.clone();
            self.anim_time = 0.0;
            self.xf.x.dope.sel = None;
            acts.push(Act::Call("anim_new", json!([player, name, 1.0]), Rk::Quiet));
            acts.push(Act::Call("anims", json!([player]), Rk::Anims));
            ui.close();
        }
    }

    fn anim_pick(&mut self, name: &str) {
        self.anim_cur = name.to_string();
        self.anim_time = 0.0;
        self.anim_play = false;
        self.xf.x.dope.sel = None;
        self.xf.x.dope.track = 0;
    }

    fn anim_toolbar(
        &mut self,
        ui: &mut egui::Ui,
        acts: &mut Vec<Act>,
        player: &str,
        list: &[Value],
        animation: Option<&Value>,
        tracks: &[Value],
        length: f32,
    ) {
        let name = self.anim_cur.clone();
        let loop_mode = animation.and_then(|a| a["loop_mode"].as_u64()).unwrap_or(0) as usize;
        let step = animation.and_then(|a| a["step"].as_f64()).unwrap_or(0.1);
        let mut times: Vec<f32> = tracks.iter().flat_map(|t| keys_of(t).into_iter().map(|k| k.time)).collect();
        times.sort_by(f32::total_cmp);
        let mut seek: Option<f32> = None;
        let tight = ui.available_width() < 880.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(if tight { 3.0 } else { 5.0 }, 5.0);
            crate::theme::kit::ComboBox::from_id_salt("eng_anim")
                .width(if tight { 74.0 } else { 120.0 })
                .truncate()
                .selected_text(name.as_str())
                .show_ui(ui, |ui| {
                    for item in list.iter().filter_map(|a| a["n"].as_str()) {
                        if crate::theme::kit::selectable_label(ui, item == name, item).clicked() {
                            self.anim_pick(item);
                        }
                    }
                });
            crate::theme::kit::menu_button(ui, "+ New", |ui| self.anim_create(ui, acts, player)).response.on_hover_text("A new animation");
            crate::theme::kit::menu_button(ui, "⋯", |ui| {
                ui.label(RichText::new("When it ends").size(crate::theme::text::SMALL).color(theme::TEXT_MUTED));
                for (index, label) in LOOPS.iter().enumerate() {
                    if crate::theme::kit::radio(ui, loop_mode == index, *label).clicked() {
                        acts.push(Act::Call("anim_settings", json!([player, name, "loop", index]), Rk::Quiet));
                        acts.push(Act::Call("anims", json!([player]), Rk::Anims));
                        ui.close();
                    }
                }
                ui.separator();
                let mut starts = self.xf.x.anim.autoplay == name;
                if crate::theme::kit::checkbox(ui, &mut starts, "Plays on start").changed() {
                    acts.push(Act::Call(
                        "anim_settings",
                        json!([player, name, "autoplay", if starts { name.as_str() } else { "" }]),
                        Rk::Quiet,
                    ));
                    acts.push(Act::Call("anims", json!([player]), Rk::Anims));
                }
                ui.horizontal(|ui| {
                    ui.label("Snap step");
                    let mut wanted = step;
                    let drag = ui.add(crate::theme::kit::DragValue::new(&mut wanted).range(0.001..=10.0).speed(0.005).suffix(" s"));
                    if (drag.drag_stopped() || drag.lost_focus()) && (wanted - step).abs() > 1e-6 {
                        acts.push(Act::Call("anim_settings", json!([player, name, "step", wanted]), Rk::Quiet));
                        acts.push(Act::Call("anims", json!([player]), Rk::Anims));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Onion frames");
                    if self.xf.x.anim.onion_count < 1 {
                        self.xf.x.anim.onion_count = 2;
                    }
                    ui.add(crate::theme::kit::DragValue::new(&mut self.xf.x.anim.onion_count).range(1..=4));
                });
                crate::theme::kit::menu_button(ui, "Root motion", |ui| {
                    let root = self.xf.x.anim.root_motion.clone();
                    for (value, label) in std::iter::once((String::new(), "Off".to_string()))
                        .chain(tracks.iter().filter_map(|t| t["p"].as_str().map(|p| (p.to_string(), p.to_string()))))
                    {
                        if crate::theme::kit::radio(ui, root == value, label).clicked() {
                            acts.push(Act::Call("anim_settings", json!([player, name, "root_motion", value]), Rk::Quiet));
                            acts.push(Act::Call("anims", json!([player]), Rk::Anims));
                            ui.close();
                        }
                    }
                });
                if crate::theme::btn(ui, "Libraries…").clicked() {
                    self.xf.x.anim.libraries_open = true;
                    ui.close();
                }
                ui.separator();
            })
            .response
            .on_hover_text("Looping, plays on start, snapping, libraries");
            ui.add_space(4.0);
            if icon_button(ui, Icon::Previous, false, "Previous key", "Jump to the key before") {
                seek = Some(times.iter().rev().find(|t| **t < self.anim_time - 0.001).copied().unwrap_or(0.0));
            }
            if icon_button(
                ui,
                if self.anim_play { Icon::Pause } else { Icon::Play },
                false,
                if self.anim_play { "Pause" } else { "Play" },
                "Play or pause here in the editor",
            ) {
                self.anim_play = !self.anim_play;
            }
            if icon_button(ui, Icon::Stop, false, "Stop", "Stop and go to the start") {
                seek = Some(0.0);
            }
            if icon_button(ui, Icon::Next, false, "Next key", "Jump to the next key") {
                seek = Some(times.iter().find(|t| **t > self.anim_time + 0.001).copied().unwrap_or(length));
            }
            if icon_button(ui, Icon::Loop, loop_mode > 0, "Loop", &format!("When it ends: {}. Click to change", LOOPS[loop_mode.min(2)])) {
                acts.push(Act::Call("anim_settings", json!([player, name, "loop", (loop_mode + 1) % 3]), Rk::Quiet));
                acts.push(Act::Call("anims", json!([player]), Rk::Anims));
            }
            ui.add_space(4.0);
            ui.label(RichText::new(format!("{:.2} /", self.anim_time)).monospace().size(crate::theme::text::BODY).color(theme::TEXT));
            let mut wanted = length;
            let drag = ui
                .add(crate::theme::kit::DragValue::new(&mut wanted).speed(0.05).range(0.05..=600.0).max_decimals(2).suffix(" s"))
                .on_hover_text("How long the animation is");
            if (drag.drag_stopped() || drag.lost_focus()) && (wanted - length).abs() > 1e-4 {
                acts.push(Act::Call("anim_len", json!([player, name, wanted]), Rk::Quiet));
                acts.push(Act::Call("anims", json!([player]), Rk::Anims));
            }
            ui.add_space(8.0);
            toggle_button(
                ui,
                &mut self.xf.x.dope.record,
                if tight { "Rec" } else { "Record keys" },
                Some(theme::DANGER),
                "While on, moving, turning or scaling a node in the view keys it at the playhead",
            );
            toggle_button(
                ui,
                &mut self.xf.x.anim.onion,
                if tight { "Onion" } else { "Onion skin" },
                None,
                "Faint pictures of the frames before (red) and after (blue)",
            );
            toggle_button(
                ui,
                &mut self.xf.x.anim.snap,
                &if tight { "Snap".to_string() } else { format!("Snap {}", text_of("", &[(step as f32 * 1000.0).round() / 1000.0])) },
                None,
                "Keys and the playhead stick to this step",
            );
        });
        if let Some(time) = seek {
            self.anim_time = time;
            self.anim_play = false;
            acts.push(Act::Call("anim_seek", json!([player, name, time]), Rk::Quiet));
        }
    }

    fn anim_list(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, player: &str, list: &[Value]) {
        egui::ScrollArea::vertical().id_salt("anim_list_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Animations").font(FontId::new(crate::theme::text::SMALL, theme::semibold())).color(theme::TEXT_MUTED),
                );
            });
            for item in list {
                let full = item["n"].as_str().unwrap_or("").to_string();
                let length = item["len"].as_f64().unwrap_or(0.0);
                let on = full == self.anim_cur;
                let auto = self.xf.x.anim.autoplay == full;
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Animation {full}")));
                let painter = ui.painter();
                if on {
                    painter.rect_filled(rect, 0.0, theme::SELECTED);
                    painter.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, theme::ACCENT);
                } else if response.hovered() {
                    painter.rect_filled(rect, 0.0, theme::DOCK);
                }
                let used = painter.text(
                    pos2(rect.right() - 8.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{} s", text_of("", &[length as f32])),
                    FontId::proportional(crate::theme::text::SMALL),
                    theme::TEXT_MUTED,
                );
                let mut right = used.left() - 6.0;
                if auto {
                    let tag = Rect::from_min_max(pos2(right - 34.0, rect.center().y - 7.5), pos2(right, rect.center().y + 7.5));
                    painter.rect_stroke(tag, 7.5, Stroke::new(1.0, theme::ACCENT_FILL), StrokeKind::Inside);
                    painter.text(
                        tag.center(),
                        Align2::CENTER_CENTER,
                        "auto",
                        FontId::proportional(crate::theme::text::SMALL),
                        theme::ACCENT,
                    );
                    right = tag.left() - 6.0;
                }
                theme::text_fit(
                    painter,
                    pos2(rect.left() + 12.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &full,
                    FontId::proportional(crate::theme::text::BODY),
                    if on { theme::TEXT } else { theme::TEXT_SECONDARY },
                    (right - rect.left() - 12.0).max(16.0),
                    true,
                );
                let response = response.on_hover_text(format!("{full}\nRight-click to rename, copy or delete"));
                if response.clicked() {
                    self.anim_pick(&full);
                }
                response.context_menu(|ui| {
                    let (library, short) =
                        full.split_once('/').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((String::new(), full.clone()));
                    if crate::theme::btn_any(ui, if auto { "Stop playing on start" } else { "Play on start" }).clicked() {
                        acts.push(Act::Call(
                            "anim_settings",
                            json!([player, full, "autoplay", if auto { "" } else { full.as_str() }]),
                            Rk::Quiet,
                        ));
                        acts.push(Act::Call("anims", json!([player]), Rk::Anims));
                        ui.close();
                    }
                    crate::theme::kit::menu_button(ui, "Rename", |ui| {
                        let id = egui::Id::unique(("anim_rename", &full));
                        let mut text: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| short.clone());
                        crate::theme::kit::text_edit_singleline(ui, &mut text);
                        ui.data_mut(|d| d.insert_temp(id, text.clone()));
                        if crate::theme::btn(ui, "Rename it").clicked() && !text.trim().is_empty() && text.trim() != short {
                            let next = text.trim().to_string();
                            self.anim_cur = if library.is_empty() { next.clone() } else { format!("{library}/{next}") };
                            acts.push(Act::Call("anim_library", json!([player, "rename", library, short, next]), Rk::Toast));
                            acts.push(Act::Call("anims", json!([player]), Rk::Anims));
                            ui.data_mut(|d| d.remove::<String>(id));
                            ui.close();
                        }
                    });
                    for (label, action) in [("Make a copy", "duplicate"), ("Delete", "delete")] {
                        if crate::theme::btn_any(ui, label).clicked() {
                            acts.push(Act::Call("anim_library", json!([player, action, library, short, ""]), Rk::Toast));
                            acts.push(Act::Call("anims", json!([player]), Rk::Anims));
                            self.xf.x.dope.sel = None;
                            ui.close();
                        }
                    }
                });
            }
        });
    }

    fn anim_tracks(
        &mut self,
        ui: &mut egui::Ui,
        acts: &mut Vec<Act>,
        player: &str,
        name: &str,
        tracks: &[Value],
        length: f32,
        edits: &mut Edits,
    ) {
        let full = ui.max_rect();
        let label_width = (full.width() * 0.3).clamp(130.0, 230.0);
        let time_width = (full.width() - label_width - 2.0 * PAD - 10.0).max(80.0);
        let zoom = self.xf.x.dope.zoom.clamp(1.0, 24.0);
        let span = (length / zoom).max(0.05);
        let per_second = time_width / span;
        let start = self.xf.x.dope.scroll.clamp(0.0, (length - span).max(0.0));
        if ui.rect_contains_pointer(full) {
            let (down, across, command) = ui.input(|i| (i.smooth_scroll_delta.y, i.smooth_scroll_delta.x, i.modifiers.command));
            if command && down != 0.0 {
                self.xf.x.dope.zoom = (zoom * (1.0 + down * 0.004)).clamp(1.0, 24.0);
            } else if across != 0.0 {
                self.xf.x.dope.scroll = (start - across / per_second).clamp(0.0, (length - span).max(0.0));
            }
        }
        let origin = full.left() + label_width + PAD;
        let x_of = |time: f32| origin + (time - start) * per_second;
        let time_at = |x: f32| (start + (x - origin) / per_second).clamp(0.0, length);
        let (head, _) = ui.allocate_exact_size(vec2(full.width(), 30.0), Sense::hover());
        let find_rect = Rect::from_min_size(head.min + vec2(0.0, 3.0), vec2(label_width - 8.0, 24.0));
        ui.put(find_rect, crate::theme::kit::TextEdit::singleline(&mut self.xf.x.dope.find).hint_text("Find a track"));
        let ruler = Rect::from_min_max(pos2(full.left() + label_width, head.top()), head.max);
        let scrub = ui.interact(ruler, ui.scope_id().with("anim_ruler"), Sense::click_and_drag());
        scrub.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Animation time"));
        if scrub.dragged() || scrub.clicked() {
            if let Some(point) = scrub.interact_pointer_pos() {
                edits.seek = Some(time_at(point.x));
            }
        }
        let clip = ui.painter().with_clip_rect(ruler.intersect(ui.clip_rect()));
        clip.rect_filled(ruler, 3.0, theme::BACKGROUND);
        let step = nice_step(per_second);
        let mut index = (start / step).floor() as i64;
        while index as f32 * step <= start + span + step * 0.5 {
            let tick = index as f32 * step;
            let x = x_of(tick);
            clip.vline(x, ruler.bottom() - 9.0..=ruler.bottom(), Stroke::new(1.0, theme::TEXT_MUTED));
            clip.text(
                pos2(x, ruler.top() + 8.0),
                Align2::CENTER_CENTER,
                format!("{}s", text_of("", &[tick])),
                FontId::monospace(crate::theme::text::SMALL),
                theme::TEXT_MUTED,
            );
            for minor in 1..5 {
                clip.vline(
                    x + step * per_second * minor as f32 / 5.0,
                    ruler.bottom() - 4.0..=ruler.bottom(),
                    Stroke::new(1.0, theme::SEPARATOR),
                );
            }
            index += 1;
        }
        let head_x = x_of(self.anim_time);
        clip.add(egui::Shape::convex_polygon(
            vec![
                pos2(head_x - 6.0, ruler.bottom() - 12.0),
                pos2(head_x + 6.0, ruler.bottom() - 12.0),
                pos2(head_x + 6.0, ruler.bottom() - 6.0),
                pos2(head_x, ruler.bottom()),
                pos2(head_x - 6.0, ruler.bottom() - 6.0),
            ],
            theme::ACCENT,
            Stroke::NONE,
        ));
        let needle = self.xf.x.dope.find.trim().to_lowercase();
        let mut order: Vec<(String, Vec<usize>)> = vec![];
        for (at, track) in tracks.iter().enumerate() {
            let path = track["p"].as_str().unwrap_or("");
            if !needle.is_empty() && !path.to_lowercase().contains(&needle) {
                continue;
            }
            let node = path.split(':').next().unwrap_or("").to_string();
            match order.iter_mut().find(|entry| entry.0 == node) {
                Some(entry) => entry.1.push(at),
                None => order.push((node, vec![at])),
            }
        }
        if self.xf.x.dope.track >= tracks.len() {
            self.xf.x.dope.track = 0;
        }
        let body_top = ui.cursor().top();
        egui::ScrollArea::vertical().id_salt("eng_tracks").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (node, members) in &order {
                let resolved = from_root(player, node);
                let (shown, class) = self.node_info(&resolved).unwrap_or_else(|| (node.clone(), String::new()));
                let colour = super::kinds::family_color(super::kinds::family(&class));
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Tracks of {shown}")));
                ui.painter().rect_filled(rect, 0.0, theme::DOCK);
                super::kind_glyphs::paint(ui.painter(), pos2(rect.left() + 13.0, rect.center().y), super::kinds::glyph_of(&class), colour);
                theme::text_fit(
                    ui.painter(),
                    pos2(rect.left() + 28.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    &shown,
                    FontId::new(crate::theme::text::BODY, theme::semibold()),
                    theme::TEXT,
                    label_width - 36.0,
                    true,
                );
                if response.on_hover_text("Click to select this node").clicked() && !class.is_empty() {
                    acts.push(Act::Select(resolved.clone()));
                }
                for &at in members {
                    self.track_row(ui, acts, player, name, &tracks[at], at, colour, label_width, &x_of, &time_at, edits);
                    if self.xf.x.dope.curves && self.xf.x.dope.track == at {
                        self.curve_area(
                            ui,
                            acts,
                            player,
                            name,
                            &tracks[at],
                            at,
                            label_width,
                            per_second,
                            start,
                            length,
                            &x_of,
                            &time_at,
                            edits,
                        );
                    }
                }
            }
            if tracks.is_empty() {
                ui.add_space(8.0);
                ui.add(
                    egui::Label::new(
                        RichText::new("No tracks yet. Add one below, or turn on Record keys and move something in the scene.")
                            .size(crate::theme::text::BODY)
                            .color(theme::TEXT_SECONDARY),
                    )
                    .wrap(),
                );
            }
            ui.add_space(6.0);
            self.add_track_row(ui, acts, player, name, tracks);
            let bottom = ui.min_rect().bottom();
            let x = x_of(self.anim_time);
            if x >= full.left() + label_width && x <= full.right() {
                ui.painter().vline(x, body_top..=bottom - 30.0, Stroke::new(1.4, theme::ACCENT));
            }
        });
    }

    fn add_track_row(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, player: &str, name: &str, tracks: &[Value]) {
        if theme::quiet_button(ui, if self.xf.x.dope.adding { "Close" } else { "+ Add track" }, "Animate another property, sound or method")
            .clicked()
        {
            self.xf.x.dope.adding = !self.xf.x.dope.adding;
        }
        if self.xf.x.dope.adding {
            ui.horizontal_wrapped(|ui| {
                let current = self.xf.x.anim.kind;
                let kind = TRACK_KINDS.iter().find(|entry| entry.0 == current).copied().unwrap_or(TRACK_KINDS[0]);
                crate::theme::kit::ComboBox::from_id_salt("anim_track_kind").selected_text(kind.1).width(130.0).show_ui(ui, |ui| {
                    for (value, label, _) in TRACK_KINDS {
                        crate::theme::kit::selectable_value(ui, &mut self.xf.x.anim.kind, value, label);
                    }
                });
                let nodes: Vec<String> = self.scene.as_ref().map(|scene| tree_paths(&scene.tree).collect()).unwrap_or_default();
                if self.xf.x.anim.node.is_empty() {
                    self.xf.x.anim.node = if self.sel.is_empty() { ".".into() } else { self.sel.clone() };
                }
                crate::theme::kit::ComboBox::from_id_salt("anim_track_node")
                    .selected_text(if self.xf.x.anim.node == "." { "scene root".to_string() } else { self.xf.x.anim.node.clone() })
                    .width(130.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for path in &nodes {
                            crate::theme::kit::selectable_value(
                                ui,
                                &mut self.xf.x.anim.node,
                                path.clone(),
                                if path == "." { "scene root" } else { path.as_str() },
                            );
                        }
                    });
                if !kind.2.is_empty() {
                    ui.add(crate::theme::kit::TextEdit::singleline(&mut self.xf.x.anim.extra).hint_text(kind.2).desired_width(170.0));
                }
                if theme::primary_button(ui, "", "Add track", "Add it to this animation").clicked() {
                    acts.push(Act::Call(
                        "anim_add_track",
                        json!([player, name, self.xf.x.anim.kind, self.xf.x.anim.node, self.xf.x.anim.extra]),
                        Rk::Toast,
                    ));
                    acts.push(Act::Call("anims", json!([player]), Rk::Anims));
                }
                if kind.0 == 0
                    && theme::quiet_button(
                        ui,
                        "Key it now",
                        "Put a key with the node's current value at the playhead, making the track if needed",
                    )
                    .clicked()
                    && !self.xf.x.anim.extra.trim().is_empty()
                {
                    acts.push(Act::Call(
                        "anim_key",
                        json!([player, name, self.xf.x.anim.node, self.xf.x.anim.extra.trim(), self.anim_time]),
                        Rk::Toast,
                    ));
                    acts.push(Act::Call("anims", json!([player]), Rk::Anims));
                }
            });
        }
        if self.xf.x.dope.adding || tracks.iter().any(|t| matches!(t["t"].as_i64(), Some(5 | 7 | 8))) {
            ui.add(
                crate::theme::kit::TextEdit::singleline(&mut self.xf.x.anim.insert_text)
                    .hint_text("Value for ◆ keys. Method: name [args]. Sound: res://file. Animation: its name")
                    .desired_width((ui.available_width() - 8.0).max(120.0)),
            );
        }
    }

    fn track_row(
        &mut self,
        ui: &mut egui::Ui,
        acts: &mut Vec<Act>,
        player: &str,
        name: &str,
        track: &Value,
        at: usize,
        colour: Color32,
        label_width: f32,
        x_of: &dyn Fn(f32) -> f32,
        time_at: &dyn Fn(f32) -> f32,
        edits: &mut Edits,
    ) {
        let kind = track["t"].as_i64().unwrap_or(0);
        let on = track["on"].as_bool() != Some(false);
        let (_, shown) = track_target(track["p"].as_str().unwrap_or(""), kind);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        let picked = self.xf.x.dope.track == at;
        let lane = Rect::from_min_max(pos2(rect.left() + label_width, rect.top()), rect.max);
        let label = Rect::from_min_max(rect.min, pos2(lane.left() - 52.0, rect.bottom()));
        let key_spot = Rect::from_center_size(pos2(lane.left() - 38.0, rect.center().y), vec2(20.0, 20.0));
        let eye_spot = Rect::from_center_size(pos2(lane.left() - 15.0, rect.center().y), vec2(20.0, 20.0));
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, if picked { theme::a(theme::ACCENT, 24) } else { theme::FIELD });
        painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, theme::a(theme::SEPARATOR, 130)));
        painter.rect_filled(
            Rect::from_center_size(pos2(rect.left() + 28.0, rect.center().y), vec2(8.0, 8.0)),
            2.0,
            if on { colour } else { theme::TEXT_MUTED },
        );
        theme::text_fit(
            &painter,
            pos2(rect.left() + 38.0, rect.center().y),
            Align2::LEFT_CENTER,
            &shown,
            FontId::proportional(crate::theme::text::BODY),
            if on { theme::TEXT_SECONDARY } else { theme::TEXT_MUTED },
            (label.right() - rect.left() - 40.0).max(16.0),
            true,
        );
        let type_name = TRACK_KINDS.iter().find(|entry| entry.0 == kind).map(|entry| entry.1).unwrap_or("Track");
        let title = ui
            .interact(label, ui.scope_id().with(("anim_label", at)), Sense::click())
            .on_hover_text(format!("{}\n{type_name}. Right-click for options.", track["p"].as_str().unwrap_or("")));
        title.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, format!("Track {shown}")));
        if title.clicked() {
            self.xf.x.dope.track = at;
        }
        title.context_menu(|ui| self.track_menu(ui, acts, track, at, player, name));
        let insert =
            ui.interact(key_spot, ui.scope_id().with(("anim_insert", at)), Sense::click()).on_hover_text("Add a key at the playhead");
        insert.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Add a key to {shown}")));
        diamond(&painter, key_spot.center(), if insert.hovered() { theme::ACCENT } else { theme::TEXT_MUTED }, false);
        painter
            .line_segment([key_spot.center() + vec2(-2.5, 0.0), key_spot.center() + vec2(2.5, 0.0)], Stroke::new(1.2, theme::BACKGROUND));
        painter
            .line_segment([key_spot.center() + vec2(0.0, -2.5), key_spot.center() + vec2(0.0, 2.5)], Stroke::new(1.2, theme::BACKGROUND));
        if insert.clicked() {
            let value = self.xf.x.anim.insert_text.clone();
            acts.push(Act::Call("anim_insert", json!([player, name, at, self.anim_time, value]), Rk::Toast));
            acts.push(Act::Call("anims", json!([player]), Rk::Anims));
        }
        let eye = ui.interact(eye_spot, ui.scope_id().with(("anim_eye", at)), Sense::click()).on_hover_text(if on {
            "Switch this track off"
        } else {
            "Switch this track on"
        });
        eye.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("Track {shown} on")));
        super::kind_glyphs::eye(&painter, eye_spot.center(), on, if eye.hovered() { theme::ACCENT } else { theme::TEXT_MUTED });
        if eye.clicked() {
            acts.push(Act::Call("anim_track", json!([player, name, at, "enabled", !on]), Rk::Quiet));
            acts.push(Act::Call("anims", json!([player]), Rk::Anims));
        }
        let response = ui.interact(lane, ui.scope_id().with(("anim_lane", at)), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("Keys of {shown}")));
        let clip = painter.with_clip_rect(lane.intersect(ui.clip_rect()));
        let keys = keys_of(track);
        if keys.len() > 1 && !matches!(kind, 5 | 7 | 8) {
            clip.line_segment(
                [pos2(x_of(keys[0].time), rect.center().y), pos2(x_of(keys[keys.len() - 1].time), rect.center().y)],
                Stroke::new(5.0, theme::a(colour, 85)),
            );
        }
        for (index, key) in keys.iter().enumerate() {
            let time = match self.xf.x.dope.drag {
                Some((t, k, live)) if t == at && k == index => live,
                _ => key.time,
            };
            diamond(
                &clip,
                pos2(x_of(time), rect.center().y),
                if on { colour } else { theme::TEXT_MUTED },
                self.xf.x.dope.sel == Some((at, index)),
            );
        }
        let near = |point: Pos2| -> Option<usize> { keys.iter().position(|key| (x_of(key.time) - point.x).abs() < 7.0) };
        let point = response.interact_pointer_pos();
        if response.drag_started() || response.secondary_clicked() {
            if let Some(point) = ui.input(|i| i.pointer.press_origin()).or(point) {
                if let Some(found) = near(point) {
                    self.xf.x.dope.sel = Some((at, found));
                    self.xf.x.dope.track = at;
                    if response.drag_started() {
                        self.xf.x.dope.drag = Some((at, found, keys[found].time));
                    }
                }
            }
        }
        if response.dragged() {
            if let Some(point) = point {
                match self.xf.x.dope.drag {
                    Some((t, k, _)) if t == at => self.xf.x.dope.drag = Some((t, k, time_at(point.x))),
                    _ => edits.seek = Some(time_at(point.x)),
                }
            }
        }
        if response.drag_stopped() {
            if let Some((t, k, live)) = self.xf.x.dope.drag.take() {
                if t == at && (live - keys.get(k).map(|key| key.time).unwrap_or(live)).abs() > 1e-4 {
                    edits.moved = Some((t, k, live));
                }
            }
        }
        if response.clicked() {
            if let Some(point) = point {
                self.xf.x.dope.track = at;
                match near(point) {
                    Some(found) => self.xf.x.dope.sel = Some((at, found)),
                    None => {
                        self.xf.x.dope.sel = None;
                        edits.seek = Some(time_at(point.x));
                    }
                }
            }
        }
        response.context_menu(|ui| {
            if let Some((t, k)) = self.xf.x.dope.sel {
                if t == at {
                    ui.label(RichText::new("Easing of this key").color(theme::TEXT_MUTED).size(crate::theme::text::SMALL));
                    for (label, value) in EASES {
                        if crate::theme::btn_any(ui, label).clicked() {
                            edits.eased = Some((t, k, value));
                            ui.close();
                        }
                    }
                    if crate::theme::btn_any(ui, eframe::egui::RichText::new("Remove this key").color(crate::theme::DANGER)).clicked() {
                        edits.deleted = Some((t, k));
                        ui.close();
                    }
                }
            }
        });
    }

    fn curve_area(
        &mut self,
        ui: &mut egui::Ui,
        acts: &mut Vec<Act>,
        player: &str,
        name: &str,
        track: &Value,
        at: usize,
        label_width: f32,
        per_second: f32,
        start: f32,
        length: f32,
        x_of: &dyn Fn(f32) -> f32,
        time_at: &dyn Fn(f32) -> f32,
        edits: &mut Edits,
    ) {
        let keys = keys_of(track);
        let parsed: Option<Vec<(String, Vec<f32>)>> = keys.iter().map(|key| parts_of(&key.text)).collect();
        let tall = (ui.clip_rect().height() - 3.0 * ROW).clamp(92.0, 170.0);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), tall), Sense::click_and_drag());
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 0.0, theme::BACKGROUND);
        let lane = Rect::from_min_max(pos2(rect.left() + label_width, rect.top()), rect.max);
        let Some(parsed) = parsed.filter(|p| !p.is_empty() && p.iter().all(|entry| entry.1.len() == p[0].1.len() && entry.0 == p[0].0))
        else {
            let text =
                if keys.is_empty() { "No keys on this track yet." } else { "These values are not numbers, so there is no curve to draw." };
            theme::text_fit(
                &painter,
                lane.center(),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional(crate::theme::text::BODY),
                theme::TEXT_MUTED,
                lane.width() - 16.0,
                false,
            );
            return;
        };
        let head = parsed[0].0.clone();
        let count = parsed[0].1.len();
        let all: Vec<f32> = parsed.iter().flat_map(|entry| entry.1.iter().copied()).collect();
        let (mut low, mut high) = all.iter().fold((f32::MAX, f32::MIN), |acc, v| (acc.0.min(*v), acc.1.max(*v)));
        if high - low < 1e-4 {
            low -= 1.0;
            high += 1.0;
        }
        let pad = (high - low) * 0.12;
        let (low, high) = (low - pad, high + pad);
        let per_value = (lane.height() - 16.0) / (high - low);
        let bottom = lane.bottom() - 8.0;
        let y_of = |value: f32| bottom - (value - low) * per_value;
        let clip = painter.with_clip_rect(lane.intersect(ui.clip_rect()));
        for line in 0..3 {
            let value = low + (high - low) * (0.15 + 0.35 * line as f32);
            clip.hline(lane.x_range(), y_of(value), Stroke::new(1.0, theme::a(theme::SEPARATOR, 150)));
            painter.text(
                pos2(lane.left() - 6.0, y_of(value)),
                Align2::RIGHT_CENTER,
                format!("{value:.0}"),
                FontId::monospace(crate::theme::text::SMALL),
                theme::TEXT_MUTED,
            );
        }
        for part in 0..count {
            let y = rect.top() + 18.0 + part as f32 * 18.0;
            painter.rect_filled(Rect::from_center_size(pos2(rect.left() + 42.0, y), vec2(8.0, 8.0)), 2.0, PARTS[part]);
            painter.text(
                pos2(rect.left() + 52.0, y),
                Align2::LEFT_CENTER,
                part_name(&head, part),
                FontId::proportional(crate::theme::text::BODY),
                theme::TEXT_SECONDARY,
            );
        }
        theme::text_fit(
            &painter,
            pos2(rect.left() + 38.0, rect.top() + 24.0 + count as f32 * 18.0),
            Align2::LEFT_CENTER,
            "Drag a dot",
            FontId::proportional(crate::theme::text::SMALL),
            theme::TEXT_MUTED,
            label_width - 44.0,
            false,
        );
        let value_of = |key: usize, part: usize| match self.xf.x.dope.value_drag {
            Some((t, k, p, live)) if t == at && k == key && p == part => live,
            _ => parsed[key].1[part],
        };
        for part in 0..count {
            for pair in 0..keys.len().saturating_sub(1) {
                let points: Vec<Pos2> = (0..=20)
                    .map(|step| {
                        let t = step as f32 / 20.0;
                        let time = keys[pair].time + (keys[pair + 1].time - keys[pair].time) * t;
                        let value =
                            value_of(pair, part) + (value_of(pair + 1, part) - value_of(pair, part)) * ease_curve(t, keys[pair].ease);
                        pos2(x_of(time), y_of(value))
                    })
                    .collect();
                clip.add(egui::Shape::line(points, Stroke::new(1.8, PARTS[part])));
            }
        }
        let dots: Vec<(usize, usize, Pos2)> = (0..keys.len())
            .flat_map(|key| (0..count).map(move |part| (key, part)))
            .map(|(key, part)| (key, part, pos2(x_of(keys[key].time), y_of(value_of(key, part)))))
            .collect();
        for (key, part, point) in &dots {
            clip.circle(
                *point,
                if self.xf.x.dope.sel == Some((at, *key)) { 5.5 } else { 4.2 },
                theme::BACKGROUND,
                Stroke::new(1.8, PARTS[*part]),
            );
        }
        let near = |point: Pos2| {
            dots.iter()
                .filter(|dot| dot.2.distance(point) < 9.0)
                .min_by(|a, b| a.2.distance(point).total_cmp(&b.2.distance(point)))
                .map(|dot| (dot.0, dot.1))
        };
        if response.drag_started() {
            if let Some((key, part)) = ui.input(|i| i.pointer.press_origin()).and_then(near) {
                self.xf.x.dope.sel = Some((at, key));
                self.xf.x.dope.value_drag = Some((at, key, part, parsed[key].1[part]));
            }
        }
        if response.dragged() {
            if let Some(point) = response.interact_pointer_pos() {
                match self.xf.x.dope.value_drag {
                    Some((t, k, p, _)) if t == at => self.xf.x.dope.value_drag = Some((t, k, p, low + (bottom - point.y) / per_value)),
                    _ => edits.seek = Some(time_at(point.x)),
                }
            }
        }
        if response.drag_stopped() {
            if let Some((t, k, p, live)) = self.xf.x.dope.value_drag.take() {
                if t == at && k < parsed.len() && p < count {
                    let mut next = parsed[k].1.clone();
                    next[p] = live;
                    edits.valued = Some((t, k, text_of(&head, &next)));
                }
            }
        }
        if response.clicked() {
            if let Some(point) = response.interact_pointer_pos() {
                match near(point) {
                    Some((key, _)) => self.xf.x.dope.sel = Some((at, key)),
                    None => edits.seek = Some(time_at(point.x)),
                }
            }
        }
        if track["t"].as_i64() == Some(6) {
            let left = x_of(start);
            self.bezier_handles(
                ui,
                acts,
                track,
                at,
                &|time: f32, value: f32| pos2(left + (time - start) * per_second, bottom - (value - low) * per_value),
                (per_second, per_value),
                player,
                name,
            );
        }
        let _ = length;
    }

    fn picked_key(&mut self, ui: &mut egui::Ui, name: &str, tracks: &[Value], length: f32, edits: &mut Edits) {
        let Some((track_at, key_at)) = self.xf.x.dope.sel else { return };
        let Some(track) = tracks.get(track_at) else { return };
        let keys = keys_of(track);
        let Some(key) = keys.get(key_at) else { return };
        let identity = format!("{name}|{track_at}|{key_at}|{}|{}", key.time, key.text);
        let parsed = parts_of(&key.text);
        if self.xf.x.dope.edit.as_ref().is_none_or(|edit| edit.0 != identity) {
            self.xf.x.dope.edit = Some((identity.clone(), key.time, parsed.as_ref().map(|p| p.1.clone()).unwrap_or_default()));
            self.xf.x.anim.key_text = key.text.clone();
        }
        let Some((_, mut time, mut numbers)) = self.xf.x.dope.edit.clone() else { return };
        egui::ScrollArea::vertical().id_salt("anim_key_scroll").auto_shrink([false, true]).show(ui, |ui| {
            ui.label(RichText::new("Picked key").font(FontId::new(crate::theme::text::SMALL, theme::semibold())).color(theme::TEXT_MUTED));
            let row = |ui: &mut egui::Ui, label: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [46.0, 22.0],
                        egui::Label::new(RichText::new(label).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)),
                    );
                    add(ui);
                });
            };
            row(ui, "Time", &mut |ui| {
                let drag = ui.add_sized(
                    [ui.available_width(), 22.0],
                    crate::theme::kit::DragValue::new(&mut time).range(0.0..=length as f64).speed(0.01).max_decimals(3).suffix(" s"),
                );
                if (drag.drag_stopped() || drag.lost_focus()) && (time - key.time).abs() > 1e-4 {
                    edits.moved = Some((track_at, key_at, time));
                }
            });
            match &parsed {
                Some((head, original)) => {
                    for part in 0..original.len().min(numbers.len()) {
                        let mut commit = false;
                        row(ui, part_name(head, part), &mut |ui| {
                            let drag = ui.add_sized(
                                [ui.available_width(), 22.0],
                                crate::theme::kit::DragValue::new(&mut numbers[part]).speed(0.1).max_decimals(4),
                            );
                            commit = drag.drag_stopped() || drag.lost_focus();
                        });
                        if commit && (numbers[part] - original[part]).abs() > 1e-5 {
                            edits.valued = Some((track_at, key_at, text_of(head, &numbers)));
                        }
                    }
                }
                None => row(ui, "Value", &mut |ui| {
                    let field =
                        ui.add(crate::theme::kit::TextEdit::singleline(&mut self.xf.x.anim.key_text).desired_width(ui.available_width()));
                    if field.lost_focus() && self.xf.x.anim.key_text != key.text {
                        edits.valued = Some((track_at, key_at, self.xf.x.anim.key_text.clone()));
                    }
                }),
            }
            row(ui, "Ease", &mut |ui| {
                let current = EASES.iter().find(|e| (e.1 - key.ease).abs() < 0.01).map(|e| e.0).unwrap_or("Custom");
                crate::theme::kit::ComboBox::from_id_salt("anim_key_ease")
                    .width(ui.available_width() - 8.0)
                    .truncate()
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (label, value) in EASES {
                            if crate::theme::kit::selectable_label(ui, current == label, label).clicked() {
                                edits.eased = Some((track_at, key_at, value));
                            }
                        }
                    });
            });
            let (preview, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
            ui.painter().rect_filled(preview, 6.0, theme::DOCK);
            let inner = preview.shrink(7.0);
            let points: Vec<Pos2> = (0..=30)
                .map(|step| {
                    let t = step as f32 / 30.0;
                    pos2(inner.left() + t * inner.width(), inner.bottom() - ease_curve(t, key.ease) * inner.height())
                })
                .collect();
            ui.painter().add(egui::Shape::line(points, Stroke::new(1.8, theme::ACCENT)));
            for dot in [inner.left_bottom(), if key.ease == 0.0 { inner.right_bottom() } else { inner.right_top() }] {
                ui.painter().circle_filled(dot, 3.0, theme::TEXT);
            }
            ui.horizontal(|ui| {
                if theme::quiet_button(ui, "Duplicate", "A copy of this key one step later").clicked() {
                    let next = if key.time + 0.1 <= length { key.time + 0.1 } else { (key.time - 0.1).max(0.0) };
                    edits.duplicated = Some((track_at, next, key.text.clone()));
                }
                if crate::theme::btn_any(ui, RichText::new("Delete").color(theme::DANGER)).on_hover_text("Remove this key  Del").clicked() {
                    edits.deleted = Some((track_at, key_at));
                }
            });
        });
        if let Some(edit) = self.xf.x.dope.edit.as_mut() {
            edit.1 = time;
            edit.2 = numbers;
        }
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/anim/anim_panel/tests.rs"]
mod tests;
