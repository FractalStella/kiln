//! The Animation tab: which animation shows, its bar, and what is around the timeline. The keys are in `anim_keys.rs`,
//! the curves in `anim_curves.rs`, the fields of a key in `anim_fields.rs`.
use super::anim_ed::TRACK_KINDS;
use super::dope_sheet::{Clip, Draft, ending, from_root, kind};
use super::*;
use crate::theme::size;
use crate::ui::{dialog, menu};
use eframe::egui::{Rect, RichText, pos2, vec2};

/// The width from which the fields of a key have a place of their own beside the timeline.
const FIELDS_FROM: f32 = 820.0;
const FIELDS_W: f32 = size::DOCK_NARROW.default;
/// The width of the fields in the menus that add an animation or a track.
const MENU_W: f32 = 240.0;
/// The length of a new animation, in seconds.
const NEW_LENGTH: f32 = 1.0;

/// How a first animation is started.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Start {
    Empty,
    /// With Auto-key on, to pose nodes at once.
    Record,
    /// An animated sprite, whose frames are cut from a sheet.
    Sprite,
}

impl Engine {
    /// The name and class of the node at a scene path.
    pub(super) fn node_info(&self, path: &str) -> Option<(String, String)> {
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
            self.anim_for = player;
            self.anims = Value::Null;
            self.anim_restart();
            self.xf.x.anim_stale = true;
        }
        if std::mem::take(&mut self.xf.x.anim_stale) {
            self.anim_reload(acts);
        }
        let names: Vec<&str> = self.anims.as_array().into_iter().flatten().filter_map(|x| x["n"].as_str()).collect();
        if !self.xf.x.dope.awaited
            && !names.contains(&self.anim_cur.as_str())
            && let Some(first) = names.iter().find(|n| **n != "RESET").or(names.first()).map(|n| n.to_string())
        {
            self.anim_pick(&first);
        }
    }

    /// Back to the start, with nothing selected.
    fn anim_restart(&mut self) {
        self.anim_time = 0.0;
        self.anim_play = false;
        self.xf.x.dope.let_go();
    }

    pub(super) fn anim_pick(&mut self, name: &str) {
        self.anim_cur = name.to_string();
        self.anim_restart();
    }

    fn easy_start(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        let target = if self.sel.is_empty() { ".".to_string() } else { self.sel.clone() };
        let Some((name, class)) = self.node_info(&target) else {
            let (what, next) = if self.opening_scene() {
                ("Opening the scene", "")
            } else {
                ("No scene open", "Open a scene, then pick the node you want to animate.")
            };
            theme::empty_note(ui, "dope", what, next);
            return;
        };
        let player = if self.anim_for.is_empty() { None } else { self.animator_in_view() };
        let title = if player.is_some() { "No animations here yet".to_string() } else { format!("{name} has no animations yet") };
        let ways = [("From a sprite sheet", Start::Sprite), ("Record movement", Start::Record), ("Empty animation", Start::Empty)];
        let rect = ui.available_rect_before_wrap();
        let Some((_, start)) = theme::empty_part(ui, rect, &title, "", &ways.map(|way| way.0)).map(|picked| ways[picked]) else {
            return;
        };
        match (start, player) {
            (Start::Sprite, _) if class == "AnimatedSprite2D" => self.open_tool(Bottom::Frames),
            (Start::Sprite, _) => acts.push(Act::Call("add", json!([target, "AnimatedSprite2D", "Frames"]), Rk::AnimStart(start))),
            (_, Some(player)) => self.anim_begin(acts, &player, start),
            (_, None) => acts.push(Act::Call("add", json!([target, "AnimationPlayer", "Moves"]), Rk::AnimStart(start))),
        }
    }

    fn anim_begin(&mut self, acts: &mut Vec<Act>, player: &str, start: Start) {
        self.anim_for = player.to_string();
        self.xf.x.dope.record = start == Start::Record;
        self.xf.x.dope.curves = false;
        self.open_tool(Bottom::Anim);
        self.anim_new(acts, if start == Start::Record { "move" } else { "new_animation" });
    }

    fn anim_new(&mut self, acts: &mut Vec<Act>, name: &str) {
        self.anim_pick(name);
        self.xf.x.dope.awaited = true;
        acts.push(Act::Call("anim_new", json!([self.anim_for, name, NEW_LENGTH]), Rk::Toast));
        self.anim_reload(acts);
    }

    /// The node a first animation needs was made, at `created`.
    pub(super) fn anim_started(&mut self, start: Start, created: String) {
        self.need_refresh = true;
        if start == Start::Sprite {
            self.select(created);
            self.open_tool(Bottom::Frames);
            return;
        }
        self.xf.x.anim_wait = Some((created, start));
    }

    pub(super) fn anim_panel(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        if let Some((player, _)) = &self.xf.x.anim_wait
            && self.node_info(player).is_some()
            && let Some((player, start)) = self.xf.x.anim_wait.take()
        {
            self.anim_begin(acts, &player, start);
        }
        let shown = self.animator_in_view().is_some_and(|player| player == self.anim_for);
        if shown && (self.anims.is_null() || self.xf.x.dope.awaited) {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(RichText::new("Reading animations…").color(theme::TEXT_SECONDARY));
            });
            return;
        }
        let Some(clip) = self.anim_clip().filter(|_| shown) else {
            self.easy_start(ui, acts);
            return;
        };
        let beside = ui.available_width() >= FIELDS_FROM;
        self.anim_bar(ui, &clip, !beside, acts);
        let area = ui.available_rect_before_wrap();
        let keys = area.with_max_x(area.right() - if beside { FIELDS_W + size::SPLIT } else { 0.0 });
        ui.scope_builder(egui::UiBuilder::new().max_rect(keys).id_salt("anim_keys"), |ui| self.anim_keys(ui, &clip, acts));
        if beside {
            let fields = Rect::from_min_max(pos2(keys.right() + size::SPLIT, area.top()), area.max).shrink2(vec2(size::INSET, 0.0));
            let mut side = ui.new_child(egui::UiBuilder::new().max_rect(fields).id_salt("anim_fields"));
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut side, |ui| self.key_fields(ui, &clip, acts));
        }
        let over = ui.rect_contains_pointer(area) && !self.xf.x.dope.picked.is_empty();
        // Shortcuts run before panels are drawn, so the panel claims Delete here and the keymap honours it on the next frame.
        self.xf.x.dope.owns_delete = over;
        if over && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Delete)) {
            self.delete_keys(&clip, acts);
        }
        self.ask_key_value(ui.ctx(), &clip, acts);
        self.ask_anim_name(ui.ctx(), acts);
        self.anim_extras(ui.ctx(), acts, &clip);
    }

    /// The clip's length, speed and end, with what is being changed.
    pub(super) fn anim_draft(&self, clip: &Clip) -> Draft {
        self.xf.x.dope.draft.unwrap_or(Draft { length: clip.length, fps: clip.fps, ending: clip.ending, sent: false })
    }

    /// Sends a finished change of the length, the speed or the end.
    pub(super) fn send_draft(&mut self, clip: &Clip, acts: &mut Vec<Act>) {
        let draft = self.anim_draft(clip);
        let mut sent = false;
        if (draft.length - clip.length).abs() > 1e-4 {
            acts.push(Act::Call("anim_len", json!([self.anim_for, clip.name, draft.length]), Rk::Quiet));
            sent = true;
        }
        if (draft.fps - clip.fps).abs() > 1e-2 {
            self.anim_setting(clip, "step", json!(1.0 / draft.fps), acts);
            sent = true;
        }
        if draft.ending != clip.ending {
            self.anim_setting(clip, "loop", json!(draft.ending), acts);
            sent = true;
        }
        self.xf.x.dope.draft = sent.then_some(Draft { sent, ..draft });
        if sent {
            self.anim_reload(acts);
        }
    }

    fn anim_setting(&self, clip: &Clip, setting: &str, value: Value, acts: &mut Vec<Act>) {
        acts.push(Act::Call("anim_settings", json!([self.anim_for, clip.name, setting, value]), Rk::Quiet));
    }

    /// The menu of the + beside the animations.
    pub(super) fn anim_create(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>) {
        ui.set_min_width(MENU_W);
        let field = ui.add(theme::kit::TextEdit::singleline(&mut self.xf.x.dope.new_name).hint_text("Name, like walk"));
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (theme::btn(ui, "Create animation").clicked() || entered) && !self.xf.x.dope.new_name.trim().is_empty() {
            let name = std::mem::take(&mut self.xf.x.dope.new_name);
            self.anim_new(acts, name.trim());
            ui.close();
        }
    }

    /// What can be done to the animation shown. `roomy`: onion skin and snapping are in the bar, not here.
    pub(super) fn anim_menu(&mut self, ui: &mut egui::Ui, clip: &Clip, roomy: bool, acts: &mut Vec<Act>) {
        let (library, short) = clip.name.split_once('/').unwrap_or(("", &clip.name));
        if menu::item(ui, "rename", "Rename…").clicked() {
            self.xf.x.dope.renaming = Some((clip.name.clone(), short.to_string()));
            ui.close();
        }
        for (label, action) in [("Make a copy", "duplicate"), ("Delete", "delete")] {
            if menu::item(ui, action, label).clicked() {
                acts.push(Act::Call("anim_library", json!([self.anim_for, action, library, short, ""]), Rk::Toast));
                self.xf.x.dope.let_go();
                self.anim_reload(acts);
                ui.close();
            }
        }
        ui.separator();
        let mut starts = self.xf.x.anim.autoplay == clip.name;
        if menu::check(ui, &mut starts, "Plays on start").changed() {
            self.anim_setting(clip, "autoplay", json!(if starts { clip.name.as_str() } else { "" }), acts);
            self.anim_reload(acts);
        }
        let mut both_ways = clip.ending == ending::PING_PONG;
        if menu::check(ui, &mut both_ways, "Loops there and back").on_hover_text("Plays backwards after the end, then again").changed() {
            self.anim_setting(clip, "loop", json!(if both_ways { ending::PING_PONG } else { ending::LOOP }), acts);
            self.anim_reload(acts);
        }
        menu::sub(ui, "move", "Root motion", |ui| {
            let root = self.xf.x.anim.root_motion.clone();
            let tracks = clip.tracks.iter().filter(|track| !track.asks()).map(|track| (track.path.as_str(), track.path.as_str()));
            for (value, label) in std::iter::once(("", "Off")).chain(tracks) {
                if menu::choice(ui, root == value, label).clicked() {
                    self.anim_setting(clip, "root_motion", json!(value), acts);
                    self.anim_reload(acts);
                    ui.close();
                }
            }
        });
        if menu::item(ui, "library", "Libraries…").clicked() {
            self.xf.x.anim.libraries_open = true;
            ui.close();
        }
        ui.separator();
        if !roomy {
            let mut snap = !self.xf.x.dope.timeline.free;
            if menu::check(ui, &mut snap, "Stop on whole frames").changed() {
                self.xf.x.dope.timeline.free = !snap;
            }
            menu::check(ui, &mut self.xf.x.anim.onion, "Onion skin");
        }
        theme::kit::prop_row(ui, "Onion frames", "How many frames before and after the onion skin shows", |ui| {
            let mut frames = self.onion_frames();
            if ui.add(theme::kit::DragValue::new(&mut frames).range(1..=4)).changed() {
                self.xf.x.anim.onion_count = frames;
            }
        });
    }

    /// Asks for the new name of an animation.
    fn ask_anim_name(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some((full, mut text)) = self.xf.x.dope.renaming.take() else { return };
        let answer = dialog::ask_text(ctx, "Rename animation", &mut text, "Name, like walk", "Rename");
        if answer.waiting() {
            self.xf.x.dope.renaming = Some((full, text));
        } else if answer == dialog::Answer::Main {
            let (library, short) = full.split_once('/').unwrap_or(("", &full));
            let next = text.trim();
            if next == short {
                return;
            }
            self.xf.x.dope.awaited = true;
            self.anim_cur = if library.is_empty() { next.to_string() } else { format!("{library}/{next}") };
            acts.push(Act::Call("anim_library", json!([self.anim_for, "rename", library, short, next]), Rk::Toast));
            self.anim_reload(acts);
        }
    }

    /// The menu of the + over the names of the tracks. The new track is chosen, so Set key keys it.
    pub(super) fn add_track(&mut self, ui: &mut egui::Ui, acts: &mut Vec<Act>, clip: &Clip) {
        ui.set_min_width(MENU_W);
        let now = TRACK_KINDS.iter().find(|entry| entry.0 == self.xf.x.anim.kind).copied().unwrap_or(TRACK_KINDS[0]);
        theme::kit::prop_row(ui, "Track", "", |ui| {
            let list = theme::kit::ComboBox::from_id_salt("anim_track_kind").width(ui.available_width()).truncate();
            list.selected_text(now.1).show_ui(ui, |ui| {
                for (value, label, _) in TRACK_KINDS {
                    theme::kit::selectable_value(ui, &mut self.xf.x.anim.kind, value, label);
                }
            });
        });
        let nodes: Vec<String> = self.scene.as_ref().map(|scene| tree_paths(&scene.tree).collect()).unwrap_or_default();
        if !nodes.contains(&self.xf.x.anim.node) {
            self.xf.x.anim.node = if self.sel.is_empty() { ".".into() } else { self.sel.clone() };
        }
        let named = |path: &str| if path == "." { "scene root".to_string() } else { path.to_string() };
        theme::kit::prop_row(ui, "Node", "", |ui| {
            let list = theme::kit::ComboBox::from_id_salt("anim_track_node").width(ui.available_width()).truncate();
            list.selected_text(named(&self.xf.x.anim.node)).show_ui(ui, |ui| {
                for path in &nodes {
                    theme::kit::selectable_value(ui, &mut self.xf.x.anim.node, path.clone(), named(path));
                }
            });
        });
        if !now.2.is_empty() {
            let field = theme::kit::TextEdit::singleline(&mut self.xf.x.anim.extra).hint_text(now.2).desired_width(f32::INFINITY);
            ui.add(field);
        }
        let needs_name = matches!(now.0, kind::VALUE | kind::BEZIER | kind::BLEND_SHAPE) && self.xf.x.anim.extra.trim().is_empty();
        let add = |ui: &mut egui::Ui| theme::btn(ui, "Add track").clicked();
        if theme::enabled_group(ui, !needs_name, "Type what the track changes first", add).inner {
            let anim = &self.xf.x.anim;
            let args = json!([self.anim_for, clip.name, anim.kind, anim.node, if now.2.is_empty() { "" } else { anim.extra.trim() }]);
            acts.push(Act::Call("anim_add_track", args, Rk::Toast));
            self.xf.x.dope.track = Some((clip.tracks.len(), self.sel.clone()));
            self.anim_reload(acts);
            ui.close();
        }
    }
}
