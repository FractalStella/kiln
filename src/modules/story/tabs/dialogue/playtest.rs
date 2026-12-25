//! The play test: the conversation as a scene, with the answers beside it and the variables and the log folded away.
use super::*;
use crate::theme::{self, kit, size, text};
use crate::ui::usage;

/// From here the scene, the answers and the details stand beside each other and the buttons have their names.
const WIDE: f32 = 640.0;
/// What the scene and the answers get of a wide panel; the details get the rest.
const SCENE_SHARE: f32 = 0.42;
const ANSWERS_SHARE: f32 = 0.3;
/// The scene's height where it stands over the answers.
const SCENE_H: f32 = 190.0;
/// The portrait of who speaks.
const FACE: f32 = 88.0;
const ROUND: f32 = 4.0;
/// How long the arrow that waits for the player stays lit and dark.
const BLINK: std::time::Duration = std::time::Duration::from_millis(500);
const NUMBERS: [egui::Key; 9] = [
    egui::Key::Num1,
    egui::Key::Num2,
    egui::Key::Num3,
    egui::Key::Num4,
    egui::Key::Num5,
    egui::Key::Num6,
    egui::Key::Num7,
    egui::Key::Num8,
    egui::Key::Num9,
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    GoOn,
    Start,
    StartFromSelected,
    Back,
    Choose(usize),
}

/// The scene, the answers and the details of a panel `room` wide.
fn columns(room: f32) -> [f32; 3] {
    let free = (room - 2.0 * size::GAP_L).max(0.0);
    let (scene, answers) = ((free * SCENE_SHARE).floor(), (free * ANSWERS_SHARE).floor());
    [scene, answers, free - scene - answers]
}

impl DialogueTab {
    pub(super) fn playtest(&mut self, ui: &mut egui::Ui) {
        let wide = ui.available_width() >= WIDE;
        let mut act = self.transport(ui, wide);
        ui.add_space(size::GAP_S);
        if wide {
            let room = ui.available_size();
            let [scene, answers, details] = columns(room.x);
            let scroll = |id: &str| egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = size::GAP_L;
                column(ui, vec2(scene, room.y), |ui| act = act.or(self.scene(ui, vec2(scene, room.y))));
                column(ui, vec2(answers, room.y), |ui| {
                    scroll("story_play_answers").show(ui, |ui| act = act.or(self.answers(ui)));
                });
                column(ui, vec2(details, room.y), |ui| {
                    scroll("story_play_details").show(ui, |ui| self.details(ui));
                });
            });
        } else {
            egui::ScrollArea::vertical().id_salt("story_play").auto_shrink([false, false]).show(ui, |ui| {
                act = act.or(self.scene(ui, vec2(ui.available_width(), SCENE_H)));
                ui.add_space(size::GAP_M);
                act = act.or(self.answers(ui));
                self.details(ui);
            });
        }
        match act.or(self.play_keys(ui.ctx())) {
            Some(Act::GoOn) => self.advance(),
            Some(Act::Start) => {
                // Follow may show another conversation by now than the one that was started.
                if self.stage.active && self.d.graphs.iter().any(|g| g.id == self.played) {
                    self.show_graph(self.played.clone());
                }
                self.start_test(false);
            }
            Some(Act::StartFromSelected) => self.start_test(true),
            Some(Act::Back) => self.step_back(),
            Some(Act::Choose(i)) => self.choose(i),
            None => {}
        }
    }

    fn can_go_on(&self) -> bool {
        self.runner.as_ref().is_some_and(|r| matches!(r.state, State::Line | State::Wait))
    }

    /// The one row of buttons. In a narrow panel they are icons.
    fn transport(&mut self, ui: &mut egui::Ui, names: bool) -> Option<Act> {
        let name = |n: &'static str| if names { n } else { "" };
        let mut act = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = size::GAP_S;
            let (icon, label, tip) = if self.stage.active {
                ("refresh", "Restart", "Restart: play again from the start of the conversation")
            } else {
                ("play", "Start", "Play from the start of the conversation")
            };
            if theme::icon_text_button(ui, icon, name(label), false, tip).clicked() {
                act = Some(Act::Start);
            }
            let button = |ui: &mut egui::Ui, on: bool, why: &str, icon: &str, label: &'static str, tip: &str| {
                theme::enabled_group(ui, on, why, |ui| theme::icon_text_button(ui, icon, name(label), false, tip)).inner.clicked()
            };
            let back = "Undo the last step, variables included";
            if button(ui, !self.past.is_empty(), "Nothing to go back to", "left", "Back", back) {
                act = Some(Act::Back);
            }
            let why = "Nothing to continue here: pick an answer or start again";
            if button(ui, self.can_go_on(), why, "right", "Continue", "Continue (Space, Enter or a click on the scene)") {
                act = Some(Act::GoOn);
            }
            let node = self.gi().and_then(|gi| self.d.graphs[gi].node(&self.sel)).is_some_and(|n| n.ty != Ty::Comment);
            let why = "Select a node on the canvas first";
            if button(ui, node, why, "step_into", "From the selected node", "Play from the node selected on the canvas") {
                act = Some(Act::StartFromSelected);
            }
            let tip = "Follow along on the canvas: the node being played stays in the middle, even in other conversations";
            theme::icon_toggle(ui, &mut self.follow, "camview", tip);
            if self.stage.active && self.runner.as_ref().is_none_or(|r| r.state == State::Idle) {
                ui.label(RichText::new("The end").color(DIM));
            }
        });
        act
    }

    /// Who speaks and what they say, as a player would see it. A click goes on.
    fn scene(&mut self, ui: &mut egui::Ui, size: egui::Vec2) -> Option<Act> {
        let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.rect_filled(r, ROUND, theme::BAR);
        if !self.stage.active {
            let font = egui::FontId::proportional(text::BODY);
            p.text(r.center(), egui::Align2::CENTER_CENTER, "Press Start to play", font, DIM);
            return None;
        }
        let pad = size::GAP_M;
        let face = self.stage.face.and_then(|t| self.images.tex(ui.ctx(), t));
        let stage = &self.stage;
        let words = (r.width() - 4.0 * pad).max(size::ICON_BUTTON);
        // Measured whole, so the box stands still while the words come in.
        let line = p.layout_job(canvas::line_job(&stage.full, words)).size().y;
        let who = if stage.who.is_empty() { 0.0 } else { text::BODY + size::GAP_M };
        let tags = if stage.tags.is_empty() { 0.0 } else { kit::chip_size(&p, "tag").y + size::GAP_S };
        let high = (who + line + tags + 2.0 * pad).min(r.height() - 2.0 * pad).max(0.0);
        let end = r.right_bottom() - egui::Vec2::splat(pad);
        let card = egui::Rect::from_min_max(pos2(r.left() + pad, end.y - high), end);
        if let Some(face) = face {
            // They stand on the box; one with many words covers them from below.
            let side = FACE.min(r.height() - 2.0 * pad).max(0.0);
            let foot = card.top().max(r.top() + pad + side);
            let left = if stage.right { card.right() - side } else { card.left() };
            let at = egui::Rect::from_min_size(pos2(left, foot - side), egui::Vec2::splat(side));
            egui::Image::new((face, at.size())).corner_radius(ROUND).paint_at(ui, at);
        }
        p.rect_filled(card, ROUND, theme::CONTROL);
        let done = stage.shown >= runner::visible_len(&stage.full) as f32;
        // A child, not a scope: a scope would move what comes next up to the box.
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink(pad)));
        egui::ScrollArea::vertical().id_salt("story_scene_words").auto_shrink([false, false]).show(&mut inner, |ui| {
            ui.spacing_mut().item_spacing.y = size::GAP_S;
            if !stage.who.is_empty() {
                ui.label(RichText::new(&stage.who).strong().color(stage.color.unwrap_or(TEXT)));
            }
            let said = if done { stage.full.clone() } else { runner::type_prefix(&stage.full, stage.shown as usize + 1) };
            ui.label(canvas::line_job(&said, words));
            if !stage.tags.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for tag in &stage.tags {
                        kit::chip(ui, tag, theme::TEXT_MUTED).on_hover_text("A tag of this line, for your game");
                    }
                });
            }
        });
        if done && stage.choices.is_empty() && self.can_go_on() {
            if (ui.input(|i| i.time) / BLINK.as_secs_f64()) as i64 % 2 == 0 {
                let at = card.right_bottom() - egui::Vec2::splat(size::BADGE);
                theme::glyph(ui.painter(), "down", at, theme::TEXT_MUTED);
            }
            ui.ctx().request_repaint_after(BLINK);
        }
        // Over the words: their scroll area would keep the click.
        let click = ui.interact(r, ui.scope_id().with("story_scene"), egui::Sense::click());
        let click = kit::name(ui, click, "Continue the scene");
        theme::focus_ring(ui, &click);
        click.clicked().then_some(Act::GoOn)
    }

    fn answers(&self, ui: &mut egui::Ui) -> Option<Act> {
        let mut act = None;
        for (i, answer) in self.stage.choices.iter().enumerate() {
            let button = kit::Button::new(format!("{}   {answer}", i + 1)).wide(ui.available_width());
            if usage::as_one("Answer", || ui.add(button)).clicked() {
                act = Some(Act::Choose(i));
            }
            ui.add_space(size::GAP_S);
        }
        act
    }

    fn details(&mut self, ui: &mut egui::Ui) {
        let help = "What each variable is now. Change one to try another way through";
        kit::Fold::new("Variables now").help(help).show(ui, |ui| self.play_variables(ui));
        kit::Fold::new("Log").help("What happened, the newest first").show(ui, |ui| {
            for line in self.rlog.iter().rev() {
                ui.add(egui::Label::new(RichText::new(line).monospace().size(text::SMALL).color(DIM)).wrap());
            }
        });
    }

    fn play_variables(&mut self, ui: &mut egui::Ui) {
        // While nothing plays, these are what the story would start with now.
        let stale = !self.stage.active && self.starts_seen != self.undo.changes();
        if stale || self.runner.is_none() {
            self.runner = Some(Runner::new(&self.d, self.seed >> 1));
            self.starts_seen = self.undo.changes();
        }
        let Some(runner) = &mut self.runner else { return };
        if runner.vars.0.is_empty() {
            ui.label(RichText::new("This story has no variables").color(DIM));
            return;
        }
        for (name, value) in runner.vars.0.iter_mut() {
            let field = kit::prop_row(ui, name, "", |ui| match &mut *value {
                expr::V::Bool(b) => kit::checkbox(ui, b, if *b { "true" } else { "false" }),
                expr::V::Int(n) => ui.add(kit::DragValue::new(n).speed(0.2)),
                expr::V::Float(n) => ui.add(kit::DragValue::new(n).speed(0.05)),
                expr::V::Str(words) => ui.add(kit::TextEdit::singleline(words)),
                expr::V::Null => ui.label("Null"),
            });
            let key = field.id.with("edited");
            if field.changed() {
                ui.data_mut(|d| d.insert_temp(key, true));
            }
            // One line for an edit, not one for each letter or each step of a drag.
            let resting = !field.dragged() && (matches!(value, expr::V::Bool(_)) || !field.has_focus());
            if resting && ui.data_mut(|d| d.remove_temp::<bool>(key)).is_some() {
                self.rlog.push(format!("{name} set to {} by hand", value.display()));
            }
        }
        if theme::quiet_button(ui, "Reset variables", "Back to what they start as. The play test stops").clicked() {
            self.stage = Stage::default();
            self.past.clear();
            self.runner = Some(Runner::new(&self.d, self.seed >> 1));
            self.pump();
        }
    }

    /// Space or Enter goes on, a number picks an answer. With Ctrl or Alt they are for something else
    /// (Ctrl+Enter adds a node).
    fn play_keys(&self, ctx: &egui::Context) -> Option<Act> {
        if !self.stage.active || ctx.egui_wants_keyboard_input() {
            return None;
        }
        // With Shift too: some keyboards need it for a number.
        let pressed = |key: egui::Key| {
            [egui::Modifiers::NONE, egui::Modifiers::SHIFT]
                .iter()
                .any(|with| crate::ui::key_list::was_pressed(ctx, &egui::KeyboardShortcut::new(*with, key)))
        };
        let go = pressed(egui::Key::Space) || pressed(egui::Key::Enter);
        let number = NUMBERS.iter().position(|k| pressed(*k));
        match number.filter(|n| *n < self.stage.choices.len()) {
            Some(n) => Some(Act::Choose(n)),
            None => (go && self.stage.choices.is_empty()).then_some(Act::GoOn),
        }
    }
}

impl DialogueTab {
    pub(super) fn start_test(&mut self, from_sel: bool) {
        let Some(gi) = self.gi() else {
            self.status = "Pick a conversation first".into();
            return;
        };
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.past.clear();
        self.followed.clear();
        self.stage = Stage::default();
        self.rlog.clear();
        let mut r = Runner::new(&self.d, self.seed >> 1);
        let g = &self.d.graphs[gi];
        let n = if from_sel { g.node(&self.sel).filter(|n| n.ty != Ty::Comment) } else { None };
        self.rlog.push(format!("> {}{}", g.name, n.map(|n| format!(" @ {}", n.ty.label())).unwrap_or_default()));
        r.start(&self.d, &self.gid.clone(), n.map(|n| n.id.as_str()).unwrap_or(""));
        self.runner = Some(r);
        self.played = self.gid.clone();
        self.pump();
    }
    fn pump(&mut self) {
        let Some(r) = &mut self.runner else { return };
        for l in r.log.drain(..) {
            self.rlog.push(l);
        }
        let events: Vec<Event> = r.events.drain(..).collect();
        for e in events {
            match e {
                Event::Started | Event::Vars => {}
                Event::Line { speaker, expression, text, tags } => {
                    self.stage.who = speaker.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| "(narrator)".into());
                    self.stage.color = speaker.as_ref().and_then(|c| canvas::hex_color(&c.color));
                    self.stage.face = portrait_tex(speaker.as_ref(), &expression);
                    self.stage.right = tags.iter().any(|(k, v)| k == "side" && *v == TagVal::Val("right".into()));
                    self.stage.full = text;
                    self.stage.shown = 0.0;
                    self.stage.choices.clear();
                    self.stage.wait = None;
                    self.stage.active = true;
                    let extra: Vec<String> = tags
                        .iter()
                        .filter(|(k, _)| k != "side")
                        .map(|(k, v)| match v {
                            TagVal::Flag => k.clone(),
                            TagVal::Val(s) => format!("{k}={s}"),
                        })
                        .collect();
                    self.stage.tags = extra;
                }
                Event::Choices(c) => {
                    self.stage.active = true;
                    self.stage.choices = c;
                    self.stage.wait = None;
                }
                Event::Call(f, _) => {
                    if !self.d.functions.iter().any(|x| x.name == f) {
                        self.rlog.push(format!("! {f} is not declared in Functions"));
                    }
                }
                Event::Wait(s) => {
                    self.stage.active = true;
                    self.stage.full = format!("[i]... {}s ...[/i]", num_text(s));
                    self.stage.tags.clear();
                    self.stage.shown = 1e9;
                    self.stage.choices.clear();
                    self.stage.wait = Some((s as f32).min(1.5));
                }
                Event::Finished => {
                    self.stage.choices.clear();
                    self.stage.wait = None;
                }
            }
        }
        if self.rlog.len() > 60 {
            let k = self.rlog.len() - 60;
            self.rlog.drain(..k);
        }
    }
    fn finish_typing(&mut self) -> bool {
        let v = runner::visible_len(&self.stage.full) as f32;
        if self.stage.shown < v {
            self.stage.shown = 1e9;
            true
        } else {
            false
        }
    }
    fn remember_step(&mut self) {
        if let Some(r) = &self.runner {
            self.past.push((r.clone(), self.stage.clone(), self.rlog.len()));
            if self.past.len() > 300 {
                self.past.remove(0);
            }
        }
    }
    fn step_back(&mut self) {
        if let Some((r, mut stage, log)) = self.past.pop() {
            stage.shown = 1e9;
            self.runner = Some(r);
            self.stage = stage;
            self.rlog.truncate(log);
        }
    }
    pub(super) fn advance(&mut self) {
        if self.finish_typing() || !self.can_go_on() {
            return;
        }
        self.remember_step();
        if let Some(mut r) = self.runner.take() {
            r.advance(&self.d);
            self.runner = Some(r);
            self.pump();
        }
    }
    fn choose(&mut self, i: usize) {
        self.remember_step();
        if let Some(mut r) = self.runner.take() {
            r.choose(&self.d, i);
            self.runner = Some(r);
            self.pump();
        }
    }
    pub(super) fn tick_stage(&mut self, dt: f32, ctx: &egui::Context) {
        let v = runner::visible_len(&self.stage.full) as f32;
        if self.stage.shown < v {
            self.stage.shown += dt * 55.0;
            ctx.request_repaint();
        } else if self.stage.choices.is_empty()
            && self.runner.as_ref().is_some_and(|r| r.choice_follows(&self.d))
            && let Some(mut r) = self.runner.take()
        {
            r.advance(&self.d);
            self.runner = Some(r);
            self.pump();
        }
        if let Some(w) = &mut self.stage.wait {
            *w -= dt;
            ctx.request_repaint();
            if *w <= 0.0 {
                self.stage.wait = None;
                if let Some(mut r) = self.runner.take() {
                    r.advance(&self.d);
                    self.runner = Some(r);
                    self.pump();
                }
            }
        }
    }
}

/// A part of the panel that keeps its size whatever is in it.
fn column(ui: &mut egui::Ui, size: egui::Vec2, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_min_size(size);
        add(ui);
    });
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/story/tabs/dialogue/playtest/tests.rs"]
mod tests;
