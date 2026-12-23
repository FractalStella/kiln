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
            Some(Act::Start) => self.start_test(false),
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
                ("loop", "Restart", "Restart: play again from the start of the conversation")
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
            theme::icon_toggle(ui, &mut self.follow, "Camera view", tip);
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
        let line = p.layout_job(bbcode_job(&stage.full, words)).size().y;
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
            ui.label(bbcode_job(&said, words));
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
        let runner = self.runner.get_or_insert_with(|| Runner::new(&self.d, self.seed >> 1));
        if runner.vars.0.is_empty() {
            ui.label(RichText::new("This story has no variables").color(DIM));
            return;
        }
        for (name, value) in runner.vars.0.iter_mut() {
            let edited = kit::prop_row(ui, name, "", |ui| match &mut *value {
                expr::V::Bool(b) => kit::checkbox(ui, b, if *b { "true" } else { "false" }).changed(),
                expr::V::Int(n) => ui.add(kit::DragValue::new(n).speed(0.2)).changed(),
                expr::V::Float(n) => ui.add(kit::DragValue::new(n).speed(0.05)).changed(),
                expr::V::Str(words) => ui.add(kit::TextEdit::singleline(words)).changed(),
                expr::V::Null => {
                    ui.label("Null");
                    false
                }
            });
            if edited {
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

    /// Space or Enter goes on, a number picks an answer.
    fn play_keys(&self, ctx: &egui::Context) -> Option<Act> {
        if !self.stage.active || ctx.egui_wants_keyboard_input() {
            return None;
        }
        let (go, number) = ctx.input(|i| {
            let go = i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter);
            (go, NUMBERS.iter().position(|k| i.key_pressed(*k)))
        });
        match number.filter(|n| *n < self.stage.choices.len()) {
            Some(n) => Some(Act::Choose(n)),
            None => (go && self.stage.choices.is_empty()).then_some(Act::GoOn),
        }
    }
}

/// A line with its bold, colours and other marks.
fn bbcode_job(text: &str, width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    for s in runner::spans(text) {
        let color = s.color.as_deref().and_then(canvas::hex_color).unwrap_or(TEXT);
        job.append(
            &s.text,
            0.0,
            egui::TextFormat {
                font_id: egui::FontId::proportional(text::BODY),
                color,
                italics: s.italic,
                underline: if s.underline { egui::Stroke::new(1.0, color) } else { egui::Stroke::NONE },
                strikethrough: if s.strike { egui::Stroke::new(1.0, color) } else { egui::Stroke::NONE },
                ..Default::default()
            },
        );
    }
    job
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
