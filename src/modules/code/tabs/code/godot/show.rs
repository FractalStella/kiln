//! What Code draws around a script: its kind and problems, the paused game, the call hint, the outline, the shader picture, and its menu.

use super::super::Code;
use crate::ember::Style;
use crate::ember::ide::SymKind;
use crate::ember::project;
use crate::lang::ide::popups;
use crate::modules::request_tab;
use crate::modules::scripting::{Step, ToForge};
use crate::ui::code::outline;
use crate::ui::code::text::line_col;
use crate::ui::code::widget::{CodeDoc, Lang, Surround};
use crate::ui::theme;
use eframe::egui::{self, Key, Modifiers, RichText};
use std::path::Path;

const PREVIEW_W: f32 = 244.0;
const OUTLINE_W: f32 = 200.0;
/// The picture is drawn again this often even when the text did not change, for shaders that move with time.
const REDRAW: std::time::Duration = std::time::Duration::from_secs(2);

/// The buttons shown while the game is stopped at a line: icon, name, keys.
const STEPS: [(Step, &str, &str, &str); 4] = [
    (Step::Continue, "play", "Continue", "F5"),
    (Step::Over, "step_over", "Step over", "F10"),
    (Step::Into, "step_into", "Step into", "F11"),
    (Step::Out, "step_out", "Step out", "Shift+F11"),
];

fn is_shader(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "gdshader")
}

/// The panels at the right of a script. They only read; what was clicked is picked up after the editor is drawn.
pub struct Beside {
    outline: Option<Vec<(SymKind, String, usize)>>,
    preview: bool,
    pub jump: Option<usize>,
    shader: Option<ShaderPanel>,
}

struct ShaderPanel {
    picture: crate::ui::code::shader_preview::ShaderPreview,
    root: std::path::PathBuf,
    errors: Vec<String>,
    /// The engine that draws it runs.
    ready: bool,
}

impl Surround for Beside {
    fn right_width(&self) -> f32 {
        (if self.preview { PREVIEW_W } else { 0.0 }) + if self.outline.is_some() { OUTLINE_W } else { 0.0 }
    }
    fn right(&mut self, ui: &mut egui::Ui, _doc: &CodeDoc) {
        if let Some(shader) = &mut self.shader {
            ui.vertical(|ui| {
                ui.set_width(PREVIEW_W - theme::size::GAP_M * 2.0);
                theme::section(ui, "Preview");
                if !shader.ready {
                    ui.label(RichText::new("Open this game in Forge to see the shader").color(theme::TEXT_MUTED));
                    if theme::btn(ui, "Open Forge").clicked() {
                        request_tab("engine");
                    }
                    return;
                }
                shader.picture.picture(ui, &shader.root, PREVIEW_W - theme::size::GAP_M * 3.0);
                for line in &shader.errors {
                    ui.add(egui::Label::new(RichText::new(line).size(theme::text::SMALL).color(theme::DANGER)).wrap());
                }
            });
        }
        let Some(names) = &self.outline else { return };
        ui.vertical(|ui| {
            ui.set_width(OUTLINE_W);
            theme::section(ui, "Outline");
            egui::ScrollArea::vertical().id_salt("code_outline").auto_shrink([false, false]).show(ui, |ui| {
                for (kind, name, line) in names {
                    let mark = match kind {
                        SymKind::Func => 'f',
                        SymKind::Signal => 's',
                        SymKind::Class | SymKind::Enum => 't',
                        SymKind::Const | SymKind::EnumVal => 'c',
                        _ => 'v',
                    };
                    let row = ui.horizontal(|ui| {
                        let (icon, _) = ui.allocate_exact_size(egui::Vec2::splat(theme::text::BODY), egui::Sense::hover());
                        theme::glyph(ui.painter(), popups::kind_mark(mark).0, icon.center(), popups::kind_colour(mark));
                        theme::kit::link(ui, RichText::new(name).size(theme::text::BODY).color(theme::TEXT_SECONDARY)).clicked()
                    });
                    if row.inner {
                        self.jump = Some(*line);
                    }
                }
            });
        });
    }
}

impl Code {
    pub(in super::super) fn take_beside(&mut self) -> Beside {
        let mut beside = Beside { outline: None, preview: false, jump: None, shader: None };
        let Some(d) = self.current() else { return beside };
        let lang = d.lang();
        if self.godot.outline_open && matches!(lang, Lang::Gd | Lang::Kn | Lang::Cs) {
            let found = outline::symbols_of(&d.text, lang.style(&d.text), lang == Lang::Cs);
            beside.outline = Some(found.members.iter().map(|m| (m.kind, m.name.clone(), m.line as usize)).collect());
        }
        if self.godot.preview_open && is_shader(&d.path) {
            let text = d.text.clone();
            let stale = self.godot.preview.asked_at.is_none_or(|at| at.elapsed() > REDRAW);
            let ready = self.engine_ready();
            if ready && self.godot.preview.should_ask(&text, stale) {
                self.ask_shader(&text);
            }
            if let Some(root) = self.root.clone() {
                beside.preview = true;
                beside.shader = Some(ShaderPanel {
                    picture: std::mem::take(&mut self.godot.preview),
                    root,
                    errors: self.godot.preview_errors.clone(),
                    ready,
                });
            }
        }
        beside
    }

    pub(in super::super) fn put_beside_back(&mut self, beside: Beside) {
        if let Some(shader) = beside.shader {
            self.godot.preview = shader.picture;
        }
        if let (Some(line), Some(d)) = (beside.jump, self.docs.get_mut(self.cur)) {
            d.goto = Some((line, 0));
        }
    }

    /// The end of the path line above the editor: what kind of script it is, its problems, and the side panels.
    pub(in super::super) fn script_status(&mut self, ui: &mut egui::Ui) {
        let Some(d) = self.current() else { return };
        let lang = d.lang();
        let shader = is_shader(&d.path);
        let kind = match lang {
            Lang::Gd => "GDScript",
            Lang::Kn if lang.style(&d.text) == Style::Cs => "Ember, C#-like",
            Lang::Kn => "Ember, GDScript-like",
            Lang::Cs => "C#",
            _ => "",
        };
        let written_from = self.is_generated(&d.path).then(|| d.path.with_extension("kn"));
        let errors = d.diags.iter().filter(|g| !g.warn).count();
        let warnings = d.diags.len() - errors;
        let (line, column) = line_col(&d.text, d.cursor);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let small = |text: String| RichText::new(text).size(theme::text::SMALL).color(theme::TEXT_MUTED);
            ui.label(small(format!("Line {}, column {}", line + 1, column + 1)));
            if kind.is_empty() && !shader {
                return;
            }
            let count = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
            let ink = |n: usize, colour| if n > 0 { colour } else { theme::TEXT_MUTED };
            if !shader {
                theme::status_item(ui, "warning", ink(warnings, theme::WARNING), &count(warnings, "warning"));
                theme::status_item(ui, "close", ink(errors, theme::DANGER), &count(errors, "error"));
                theme::kit::switch(ui, &mut self.godot.outline_open, "Outline", "")
                    .on_hover_text("The functions and variables of this script");
            } else {
                theme::kit::switch(ui, &mut self.godot.preview_open, "Preview", "")
                    .on_hover_text("The shader drawn beside the code as you type. The game has to be open in Forge");
            }
            match written_from {
                Some(from) => {
                    let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if theme::kit::link(ui, small(format!("Read only: Kiln writes this file from {name}"))).clicked() {
                        self.open_file(&from, None);
                    }
                }
                None => {
                    ui.label(small(kind.to_string()));
                }
            }
        });
    }

    /// While the game is stopped at a line: why, and the buttons to go on.
    pub(in super::super) fn paused_bar(&mut self, ui: &mut egui::Ui) {
        let Some(paused) = &self.godot.paused else { return };
        let ink = if paused.error.is_empty() { theme::ACCENT } else { theme::DANGER };
        let why = if paused.error.is_empty() { "The game is paused".into() } else { format!("The game is paused: {}", paused.error) };
        ui.horizontal(|ui| {
            ui.label(RichText::new(why).color(ink));
            for (step, glyph, name, keys) in STEPS {
                if theme::icon_btn(ui, glyph, &format!("{name} ({keys})")).clicked() {
                    self.tell_forge(ToForge::Step(step));
                }
            }
        });
    }

    /// The Debug tab while the game Forge runs is stopped at a line.
    pub(in super::super) fn paused_ui(&mut self, ui: &mut egui::Ui) {
        self.paused_bar(ui);
        let Some(paused) = &self.godot.paused else { return };
        egui::Grid::new("code_paused_values").num_columns(2).show(ui, |ui| {
            for (name, value) in &paused.vars {
                ui.label(RichText::new(name).color(theme::TEXT_SECONDARY));
                ui.label(RichText::new(value).monospace().size(theme::text::BODY));
                ui.end_row();
            }
        });
    }

    /// The keys that go on from a paused game. True when the game is paused, so the other debugger leaves them alone.
    pub(in super::super) fn paused_keys(&mut self, ctx: &egui::Context) -> bool {
        if self.godot.paused.is_none() {
            return false;
        }
        for (modifiers, key, step) in [
            (Modifiers::SHIFT, Key::F11, Step::Out),
            (Modifiers::NONE, Key::F5, Step::Continue),
            (Modifiers::NONE, Key::F10, Step::Over),
            (Modifiers::NONE, Key::F11, Step::Into),
        ] {
            if ctx.input_mut(|i| i.consume_key(modifiers, key)) {
                self.tell_forge(ToForge::Step(step));
            }
        }
        true
    }

    /// The value a name has where the game is paused.
    pub(in super::super) fn paused_value(&self, word: &str) -> Option<String> {
        let vars = &self.godot.paused.as_ref()?.vars;
        let (_, value) = vars.iter().find(|(name, _)| !word.is_empty() && (name == word || name.rsplit('/').next() == Some(word)))?;
        Some(format!("{word} = {value}"))
    }

    pub(in super::super) fn script_keys(&mut self, ctx: &egui::Context) {
        let kc = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        // The JetBrains keys use B to go to definitions.
        if !self.settings.jetbrains_keys {
            if kc(Modifiers::COMMAND | Modifiers::ALT, Key::B) {
                self.toggle_bookmark();
            }
            if kc(Modifiers::COMMAND | Modifiers::SHIFT, Key::B) {
                self.go_bookmark(false);
            }
            if kc(Modifiers::COMMAND, Key::B) {
                self.go_bookmark(true);
            }
        }
        // F1 alone is Kiln's own help in every module.
        if kc(Modifiers::SHIFT, Key::F1) {
            self.docs_for_caret();
        }
        if !self.script_here() {
            return;
        }
        if kc(Modifiers::COMMAND, Key::Space) {
            self.offer(true);
        }
        if kc(Modifiers::ALT | Modifiers::SHIFT, Key::F) {
            self.script_format();
        }
        if kc(Modifiers::NONE, Key::F2) {
            self.start_script_rename();
        }
    }

    /// The reference page of the name at the caret, or the whole reference.
    pub(in super::super) fn docs_for_caret(&mut self) {
        let here = self.current().map(|d| (d.text.clone(), d.cursor));
        if here.is_some_and(|(text, at)| self.show_docs(&text, at)) {
            return;
        }
        match self.name_here() {
            Some(word) => self.godot.reference.open_for(&word),
            None => self.godot.reference.open = true,
        }
    }

    pub(in super::super) fn script_popups(&mut self, ctx: &egui::Context, caret_top: Option<egui::Pos2>) {
        // Other languages have a server, which shows its own list and hints.
        if !self.script_here() {
            return;
        }
        self.close_stale_list();
        let typing = self.current().is_some_and(|d| ctx.memory(|m| m.has_focus(d.id()))) && self.selection(ctx).is_none();
        if self.comp.is_none()
            && typing
            && let Some(at) = caret_top
            && let Some((before, active, after)) = self.call_hint()
        {
            popups::call_hint(ctx, egui::Id::unique("code_call_hint"), at, (&before, &active, &after));
        }
    }

    pub(in super::super) fn reference_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let leave = theme::quiet_button(ui, "Close reference", "Escape").clicked();
                if leave || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                    self.godot.reference.open = false;
                }
            });
        });
        self.godot.reference.page(ui);
    }

    /// The entries of the editor's right-click menu that only scripts have.
    pub(in super::super) fn script_menu(&mut self, ui: &mut egui::Ui) {
        let named = self.name_here().is_some();
        if theme::editor_entry(ui, "help", "Show Documentation", "Shift+F1", named).clicked() {
            self.docs_for_caret();
            ui.close();
        }
        if theme::editor_entry(ui, "stop", "Stop When It Starts", "", named).clicked() {
            self.stop_when_it_starts();
            ui.close();
        }
        theme::kit::menu_button(ui, "Script", |ui| self.script_submenu(ui));
    }

    fn script_submenu(&mut self, ui: &mut egui::Ui) {
        let Some(d) = self.current() else { return };
        let ember = d.lang() == Lang::Kn;
        let gd_style = project::style_of(&d.path, &d.text) == Style::Gd;
        let editor_script = d.text.lines().any(|l| l.trim() == "extends EditorScript");
        let selection = self.selection(ui.ctx());
        let selected = selection.is_some();
        let (from, to) = selection.unwrap_or_default();
        if theme::editor_entry(ui, "text", self.other_style(), "", true).clicked() {
            self.rewrite_script();
            ui.close();
        }
        if ember && theme::editor_entry(ui, "open", "See the GDScript Made from It", "", true).clicked() {
            self.show_written_gdscript();
            ui.close();
        }
        ui.separator();
        let sum = theme::editor_entry(ui, "sparkle", "Work Out the Selection", "", selected);
        if sum.on_hover_text("Replaces a sum such as 60 * 60 * 24 with its result").clicked() {
            self.ask_evaluate(from, to);
            ui.close();
        }
        let extract = theme::editor_entry(ui, "sparkle", "Make a Function from the Selection", "", selected && gd_style);
        if extract.on_disabled_hover_text("Select whole lines inside a function of a GDScript-style script").clicked() {
            self.extract_selection(from, to);
            ui.close();
        }
        ui.separator();
        if editor_script {
            let run = theme::editor_entry(ui, "play", "Run as an Editor Script", "", true);
            if run.on_hover_text("Runs _run() on the scene open in Forge").clicked() {
                self.ask_editor_script();
                ui.close();
            }
        }
        if theme::editor_entry(ui, "help", "Online Class Reference", "", true).clicked() {
            self.open_online_reference();
            ui.close();
        }
    }
}
