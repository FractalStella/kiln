use crate::{suite, theme};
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
            Step { module: "pixel", title: "Draw a character", text: "Start with a 32 × 32 picture. Add a second frame to make it move." },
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
            Step { module: "playtest", title: "Collect feedback", text: "Write down what testers run into and send it to the Board." },
        ],
    },
];

pub const WORDS: [(&str, &str); 14] = [
    ("Sprite", "A 2D picture in a game: a character, a coin, a tree."),
    ("Sprite sheet", "Many frames of one animation arranged in a single picture."),
    ("Tile / tileset", "A small square picture, and the set of them used to build levels."),
    ("Texture", "A picture wrapped onto a 3D surface."),
    ("Material", "How a surface looks: its texture, colour, shine."),
    ("Mesh / model", "A 3D shape made of flat faces."),
    ("Scene", "A group of things that belong together: a level, a menu, a character."),
    ("Node", "One building block inside a scene, such as a picture, a sound or a camera."),
    ("Script", "Written instructions that make something in the game behave."),
    ("Collision", "The invisible shapes that stop things passing through each other."),
    ("Asset", "Any file the game uses: art, sound, text."),
    ("Blockout", "A level built from plain boxes to test its size and flow before the art."),
    ("Playtest", "Having someone play it so you can see what goes wrong."),
    ("Export / build", "Turning your project into a game other people can run."),
];

#[derive(Default)]
pub struct Guide {
    pub open: bool,
    chosen: Option<usize>,
    words: bool,
}

pub enum Go {
    Open(&'static suite::Module),
    Example(&'static suite::Module),
}

impl Guide {
    pub fn show(&mut self, ctx: &egui::Context, examples: &[&str]) -> Option<Go> {
        if !self.open {
            return None;
        }
        let mut open = true;
        let mut go = None;
        let screen = ctx.content_rect().size();
        egui::Window::new("New to making games?")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                theme::window_heat(ui);
                let wide = (screen.x - 80.0).min(640.0).max(300.0);
                ui.set_width(wide);
                ui.horizontal(|ui| {
                    if ui.selectable_label(!self.words, "Where to start").clicked() {
                        self.words = false;
                    }
                    if ui.selectable_label(self.words, "What the words mean").clicked() {
                        self.words = true;
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height((screen.y - 220.0).max(160.0)).auto_shrink([false, true]).show(ui, |ui| {
                    if self.words {
                        for (word, means) in WORDS {
                            ui.label(RichText::new(word).strong().color(theme::ACCENT));
                            ui.add(egui::Label::new(RichText::new(means).color(theme::TEXT_SECONDARY)).wrap());
                            ui.add_space(4.0);
                        }
                        return;
                    }
                    match self.chosen.and_then(|i| PATHS.get(i)) {
                        None => {
                            ui.label(RichText::new("What would you like to make?").size(crate::theme::text::HEADING).color(theme::TEXT));
                            for (i, path) in PATHS.iter().enumerate() {
                                if path_row(ui, path).clicked() {
                                    self.chosen = Some(i);
                                }
                            }
                        }
                        Some(path) => {
                            if crate::theme::btn(ui, "◀ Something else").clicked() {
                                self.chosen = None;
                            }
                            ui.label(RichText::new(path.title).size(crate::theme::text::HEADING).strong().color(theme::TEXT));
                            ui.label(RichText::new("You can skip steps.").small().color(theme::TEXT_MUTED));
                            for (k, step) in path.steps.iter().enumerate() {
                                let Some(module) = suite::module(step.module) else { continue };
                                theme::card().show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(RichText::new(format!("{}. {}", k + 1, step.title)).strong().color(theme::TEXT));
                                    ui.add(egui::Label::new(RichText::new(step.text).color(theme::TEXT_SECONDARY)).wrap());
                                    ui.horizontal(|ui| {
                                        if crate::theme::btn_any(ui, format!("Open {}", module.title)).clicked() {
                                            go = Some(Go::Open(module));
                                        }
                                        if examples.contains(&module.id) && crate::theme::btn(ui, "Show me an example").clicked() {
                                            go = Some(Go::Example(module));
                                        }
                                    });
                                });
                            }
                        }
                    }
                });
            });
        if !open || go.is_some() {
            self.open = false;
        }
        go
    }
}

fn path_row(ui: &mut egui::Ui, path: &Path) -> egui::Response {
    let wide = ui.available_width();
    let room = (wide - 28.0).max(60.0);
    let title =
        ui.painter().layout(path.title.to_string(), egui::FontId::new(crate::theme::text::BODY, theme::semibold()), theme::TEXT, room);
    let blurb =
        ui.painter().layout(path.blurb.to_string(), egui::FontId::proportional(crate::theme::text::BODY), theme::TEXT_SECONDARY, room);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(wide, title.size().y + blurb.size().y + 20.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, path.title));
    let p = ui.painter();
    p.rect_filled(rect, 6.0, if resp.hovered() { theme::SURFACE_RAISED } else { theme::SURFACE });
    if resp.hovered() {
        p.rect_stroke(rect, 6.0, egui::Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
    }
    let at = rect.min + egui::vec2(14.0, 8.0);
    let under = at + egui::vec2(0.0, title.size().y + 4.0);
    p.galley(at, title, theme::TEXT);
    p.galley(under, blurb, theme::TEXT_SECONDARY);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
#[path = "../../tests/unit/app/home_guide/tests.rs"]
mod tests;
