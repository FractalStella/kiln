use crate::{hearth, suite, theme};
use eframe::egui::{self, RichText};

pub struct Step {
    pub module: &'static str,
    pub title: &'static str,
    pub text: &'static str,
}
pub struct Path {
    pub title: &'static str,
    pub blurb: &'static str,
    pub steps: &'static [Step],
}

pub const PATHS: [Path; 6] = [
    Path {
        title: "A small 2D game",
        blurb: "Something you move around in, like a platformer or a top-down adventure",
        steps: &[
            Step {
                module: "notes",
                title: "Write the idea down",
                text: "A few lines: what the player does, and when they win or lose. Small is good for a first game.",
            },
            Step { module: "paint", title: "Draw a character", text: "Keep it small and simple, and save it as a picture." },
            Step {
                module: "tiles",
                title: "Build a level",
                text: "A level is made from small square pictures called tiles. Paint with them, then mark which ones are solid.",
            },
            Step { module: "audio", title: "Make some sounds", text: "Press Coin or Jump and keep the ones you like." },
            Step { module: "engine", title: "Put it together", text: "Make a new 2D game here, add your pictures, and press Play often." },
        ],
    },
    Path {
        title: "A visual novel",
        blurb: "A story told with pictures, dialogue and choices",
        steps: &[
            Step {
                module: "story",
                title: "Write the dialogue",
                text: "Each box is a line. Drag from a box to add what comes next, and add choices to branch.",
            },
            Step {
                module: "model",
                title: "Make backgrounds",
                text: "On the Rooms tab, choose Background shot, furnish a room and save a picture of it.",
            },
            Step { module: "paint", title: "Draw your characters", text: "One picture for each expression." },
            Step { module: "audio", title: "Add voice or music", text: "Record lines or compose a loop. Both are optional." },
            Step { module: "engine", title: "Put it together", text: "Make a game and add the dialogue package, then play it." },
        ],
    },
    Path {
        title: "A 3D level",
        blurb: "A place to walk through",
        steps: &[
            Step {
                module: "model",
                title: "Plan the layout",
                text: "On the Rooms tab, in Floor plan, draw rooms, doors and boxes. The level check tells you whether the player can get everywhere.",
            },
            Step {
                module: "level",
                title: "Block it out",
                text: "Build with simple shapes first. Walk through it before making anything pretty.",
            },
            Step { module: "texture", title: "Make surfaces", text: "Textures are the pictures wrapped on walls and floors." },
            Step { module: "engine", title: "Walk around in it", text: "Bring the level into a 3D game and press Play." },
        ],
    },
    Path {
        title: "Join a game jam",
        blurb: "Make a tiny game in a few days, with a deadline",
        steps: &[
            Step { module: "jams", title: "Pick a jam", text: "Browse the list, add one, and note the theme and the deadline." },
            Step {
                module: "mind",
                title: "Brainstorm",
                text: "Put the theme in the middle and branch out. Pick the smallest idea you like.",
            },
            Step {
                module: "board",
                title: "Plan the days",
                text: "One card per task. The roadmap shows whether it all fits before the deadline.",
            },
            Step {
                module: "engine",
                title: "Build and ship",
                text: "Get something playable on day one, then improve it. Export when you are done.",
            },
        ],
    },
    Path {
        title: "Just draw or make sound",
        blurb: "No game needed: art or audio on its own",
        steps: &[
            Step { module: "pixel", title: "Pixel art", text: "Sprites and small animations." },
            Step { module: "paint", title: "Painting", text: "Brushes, layers and larger pictures." },
            Step { module: "audio", title: "Sound effects", text: "One click per sound, then adjust." },
            Step { module: "audio", title: "Music and voice", text: "Record, compose and mix." },
        ],
    },
    Path {
        title: "Plan something with friends",
        blurb: "Keep a group project in order",
        steps: &[
            Step { module: "team", title: "Add your team", text: "Names and roles. They can then own tasks." },
            Step { module: "board", title: "Share out the work", text: "Cards with owners and dates. Say what waits for what." },
            Step { module: "notes", title: "Keep the decisions", text: "One note per topic, linked with [[double brackets]]." },
            Step { module: "playtest", title: "Collect feedback", text: "Write down what testers run into and send it to Board." },
        ],
    },
];

impl Path {
    /// The steps whose module can be opened.
    pub fn open_steps(&self) -> Vec<&'static Step> {
        self.steps.iter().filter(|s| suite::reachable(s.module)).collect()
    }
}

/// The plans worth offering: one with a single step left is no plan.
pub fn offered() -> Vec<usize> {
    (0..PATHS.len()).filter(|&i| PATHS[i].open_steps().len() > 1).collect()
}

#[derive(Default)]
pub struct Guide {
    pub open: bool,
    chosen: Option<usize>,
}

pub enum Go {
    Open(&'static suite::Module),
    Example(&'static suite::Module),
}

// The guide's own sizes: a plan card and a step's icon disc.
const PLAN_H: f32 = 132.0;
const DISC: f32 = 44.0;
const SPACE: f32 = 16.0;

impl Guide {
    /// Opens the guide on a plan, for screenshots.
    #[cfg(test)]
    pub fn show_at(&mut self, plan: Option<usize>) {
        self.open = true;
        self.chosen = plan;
    }
    /// Draws the guide as a full page in `area` (in place of Home's wall). Returns what to open.
    pub fn page(&mut self, ui: &mut egui::Ui, area: egui::Rect, examples: &[&str]) -> Option<Go> {
        let mut go = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            egui::ScrollArea::vertical().id_salt("home_guide").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(theme::beside_scrollbar(ui, area.width(), SPACE));
                ui.horizontal(|ui| {
                    if theme::btn(ui, "Back to Home").on_hover_text("Close the guide (Esc)").clicked() {
                        self.open = false;
                    }
                    ui.add_space(SPACE);
                    ui.label(RichText::new("New to making games?").size(theme::text::TITLE).strong().color(theme::TEXT));
                });
                ui.add_space(SPACE * 1.5);
                match self.chosen.and_then(|i| PATHS.get(i)) {
                    None => {
                        ui.label(RichText::new("What would you like to make?").size(theme::text::HEADING).color(theme::TEXT));
                        ui.add_space(SPACE);
                        if let Some(i) = plans(ui) {
                            self.chosen = Some(i);
                        }
                    }
                    Some(path) => {
                        if theme::btn(ui, "All plans").clicked() {
                            self.chosen = None;
                        }
                        ui.add_space(SPACE);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(path.title).size(theme::text::TITLE).strong().color(theme::TEXT));
                            ui.label(RichText::new("You can skip steps.").color(theme::TEXT_MUTED));
                        });
                        ui.add_space(SPACE);
                        go = steps(ui, path, examples);
                    }
                }
            });
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.open = false;
        }
        if go.is_some() {
            self.open = false;
        }
        go
    }
}

/// The modules of a plan as a row of coloured icons joined by a line: the plan at a glance.
fn trail(p: &egui::Painter, left: egui::Pos2, steps: &[&Step], size: f32) {
    let gap = size * 0.6;
    let mut prev: Option<egui::Pos2> = None;
    let mut n = 0;
    for (k, step) in steps.iter().enumerate() {
        // A module used by two steps in a row shows once: the trail is the modules, not the steps.
        if k > 0 && steps[k - 1].module == step.module {
            continue;
        }
        let c = left + egui::vec2(size * 0.5 + n as f32 * (size + gap), 0.0);
        n += 1;
        let col = hearth::glaze(step.module);
        if let Some(a) = prev {
            p.line_segment([a + egui::vec2(size * 0.5, 0.0), c - egui::vec2(size * 0.5, 0.0)], egui::Stroke::new(2.0, theme::a(col, 120)));
        }
        hearth::mark(p, step.module, c, size / 36.0, col);
        prev = Some(c);
    }
}

fn columns(width: f32, min: f32) -> usize {
    ((width + SPACE) / (min + SPACE)).floor().clamp(1.0, 3.0) as usize
}

fn plans(ui: &mut egui::Ui) -> Option<usize> {
    let wide = ui.available_width();
    let n = columns(wide, 300.0);
    let w = (wide - SPACE * (n - 1) as f32) / n as f32;
    let mut picked = None;
    for row in offered().chunks(n) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE;
            for &i in row {
                let path = &PATHS[i];
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, PLAN_H), egui::Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, path.title));
                let p = ui.painter();
                p.rect_filled(rect, 8.0, if resp.hovered() { theme::CONTROL } else { theme::DOCK });
                if resp.hovered() {
                    p.rect_stroke(rect, 8.0, egui::Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
                }
                let inner = rect.shrink(SPACE);
                let title = p.layout(
                    path.title.to_string(),
                    egui::FontId::new(theme::text::HEADING, theme::semibold()),
                    theme::TEXT,
                    inner.width(),
                );
                let blurb =
                    p.layout(path.blurb.to_string(), egui::FontId::proportional(theme::text::BODY), theme::TEXT_SECONDARY, inner.width());
                let under = inner.min + egui::vec2(0.0, title.size().y + 4.0);
                p.galley(inner.min, title, theme::TEXT);
                p.galley(under, blurb, theme::TEXT_SECONDARY);
                trail(p, egui::pos2(inner.left(), inner.bottom() - 14.0), &path.open_steps(), 28.0);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    picked = Some(i);
                }
            }
        });
        ui.add_space(SPACE);
    }
    picked
}

fn steps(ui: &mut egui::Ui, path: &Path, examples: &[&str]) -> Option<Go> {
    let mut go = None;
    let wide = ui.available_width();
    let shown = path.open_steps();
    let n = shown.len().max(1);
    let across = wide >= 180.0 * n as f32;
    let w = if across { (wide - SPACE * (n - 1) as f32) / n as f32 } else { wide };
    // The path: one disc per step, joined by a line, numbered, in the step's module colour.
    if across {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(wide, DISC + 8.0), egui::Sense::hover());
        let p = ui.painter();
        let centre = |k: usize| egui::pos2(rect.left() + w * 0.5 + k as f32 * (w + SPACE), rect.center().y);
        for k in 1..n {
            p.line_segment(
                [centre(k - 1) + egui::vec2(DISC * 0.5, 0.0), centre(k) - egui::vec2(DISC * 0.5, 0.0)],
                egui::Stroke::new(2.0, theme::SEPARATOR),
            );
        }
        for (k, step) in shown.iter().enumerate() {
            let col = hearth::glaze(step.module);
            let c = centre(k);
            p.circle_filled(c, DISC * 0.5, theme::BACKGROUND);
            p.circle_stroke(c, DISC * 0.5, egui::Stroke::new(1.0, col));
            hearth::mark(p, step.module, c, DISC / 40.0, col);
            let badge = c + egui::vec2(DISC * 0.38, -DISC * 0.38);
            p.circle_filled(badge, 9.0, theme::BACKGROUND);
            p.text(
                badge,
                egui::Align2::CENTER_CENTER,
                (k + 1).to_string(),
                egui::FontId::new(theme::text::SMALL, theme::semibold()),
                theme::TEXT,
            );
        }
        ui.add_space(SPACE * 0.5);
    }
    let tall_id = egui::Id::unique(("guide_card_h", n));
    let tallest = if across { ui.ctx().data(|d| d.get_temp::<f32>(tall_id)).unwrap_or(0.0) } else { 0.0 };
    let mut tallest_now = 0.0_f32;
    let mut card = |ui: &mut egui::Ui, k: usize, step: &Step| {
        let Some(module) = suite::module(step.module) else { return };
        // The same flat card as the plans: one fill, no outline (fewer boxes).
        let frame = egui::Frame::new().fill(theme::DOCK).corner_radius(8.0).inner_margin(egui::Margin::same(SPACE as i8));
        let inner = w - SPACE * 2.0;
        ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            frame.show(ui, |ui| {
                ui.set_width(inner);
                if !across {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(DISC, DISC), egui::Sense::hover());
                        let col = hearth::glaze(step.module);
                        hearth::mark(ui.painter(), step.module, r.center(), DISC / 40.0, col);
                        ui.label(
                            RichText::new(format!("{}. {}", k + 1, step.title)).size(theme::text::HEADING).strong().color(theme::TEXT),
                        );
                    });
                } else {
                    ui.label(RichText::new(step.title).size(theme::text::HEADING).strong().color(theme::TEXT));
                }
                ui.add_space(4.0);
                ui.add(egui::Label::new(RichText::new(step.text).color(theme::TEXT_SECONDARY)).wrap());
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if theme::btn_any(ui, format!("Open {}", module.title)).clicked() {
                        go = Some(Go::Open(module));
                    }
                    if examples.contains(&module.id) && theme::btn_any(ui, format!("Open a {} example", module.title)).clicked() {
                        go = Some(Go::Example(module));
                    }
                });
                // Measured before the stretch below, so the row can shrink again when the page widens.
                tallest_now = tallest_now.max(ui.min_rect().height());
                // Cards in a row take the height of the tallest one last frame, so the row is even.
                ui.set_min_height(tallest);
            })
        });
    };
    if across {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = SPACE;
            for (k, step) in shown.iter().enumerate() {
                card(ui, k, step);
            }
        });
    } else {
        for (k, step) in shown.iter().enumerate() {
            card(ui, k, step);
            ui.add_space(SPACE * 0.5);
        }
    }
    if across {
        ui.ctx().data_mut(|d| d.insert_temp(tall_id, tallest_now));
    }
    go
}

#[cfg(test)]
#[path = "../../../tests/unit/app/home/guide.rs"]
mod tests;
