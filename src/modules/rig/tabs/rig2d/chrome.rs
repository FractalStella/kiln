use super::*;
use crate::theme;
use egui::{RichText, Sense};

pub fn inline_glyph(ui: &mut egui::Ui, id: &str, col: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
    theme::glyph(ui.painter(), id, r.center(), col);
}
pub fn chan_name(c: Chan) -> &'static str {
    match c {
        Chan::X => "Position X",
        Chan::Y => "Position Y",
        Chan::Rot => "Rotation °",
        Chan::Sx => "Scale X",
        Chan::Sy => "Scale Y",
        Chan::Alpha => "Opacity",
    }
}
pub fn chan_help(c: Chan) -> &'static str {
    match c {
        Chan::X => "Horizontal position relative to the parent (document units, right is positive)",
        Chan::Y => "Vertical position relative to the parent (up is positive)",
        Chan::Rot => "Rotation around the pivot in degrees (counter-clockwise is positive)",
        Chan::Sx => "Horizontal scale, 1 = original size (negative flips)",
        Chan::Sy => "Vertical scale, 1 = original size (negative flips)",
        Chan::Alpha => "Opacity, 1 = fully visible",
    }
}

/// One button of the tool column.
pub(super) struct ToolSpec {
    pub tool: Tool,
    glyph: &'static str,
    pub title: &'static str,
    key: &'static str,
    help: &'static str,
}

const fn spec(tool: Tool, glyph: &'static str, title: &'static str, key: &'static str, help: &'static str) -> ToolSpec {
    ToolSpec { tool, glyph, title, key, help }
}

/// The tools Simple keeps, then the ones it leaves out: they stand last, so the others never move.
pub(super) const BASIC_TOOLS: [ToolSpec; 4] = [
    spec(
        Tool::Select,
        "select",
        "Select",
        "Q",
        "Click a layer or bone to select it. Shift / Ctrl+click adds / toggles, drag empty space for a box (Alt = fully inside). Drag to \
         move; handles rotate and scale; Alt+drag the origin cross moves the pivot.",
    ),
    spec(
        Tool::Bone,
        "bone",
        "Bone",
        "B",
        "Drag in the view to draw a bone. While a bone is selected, new bones auto-parent to it (chain-style); Esc ends the chain, \
         Alt+drag draws unparented. Setup mode only.",
    ),
    spec(Tool::Mesh, "wire", "Mesh", "M", "Bend the selected layer: drag its points."),
    spec(Tool::Pivot, "pivot", "Pivot", "O", "Click to move the selected layer's pivot, the point it rotates and scales around."),
];
pub(super) const MORE_TOOLS: [ToolSpec; 5] = [
    spec(Tool::Weights, "weights", "Weights", "W", "Paint how strongly each bone moves the selected skinned layer."),
    spec(Tool::Text, "text", "Text and bubble", "T", "Click to place a speech bubble, thought, shout, caption or lettering, then type."),
    spec(Tool::Mask, "mask", "Mask", "K", "Draw a vector mask on the selected layer or group to reveal or hide parts of it."),
    spec(
        Tool::Hole,
        "hole",
        "Hole",
        "J",
        "Select the thing that goes in, then drag across the opening: moved near it, it bends in and disappears inside.",
    ),
    spec(Tool::Liquid, "liquid", "Liquid", "L", "Draw a path: a glossy liquid layer that grows, sags and drips."),
];

pub(super) const NO_FILE: &str = "Open a file first";
pub(super) const RAIL: &str = "rig_tools";
/// The red dot of recording on Animate.
const REC_DOT: f32 = 3.0;
/// The sliders of the options row: narrow enough for the Weights tool's row to stay one line at 1024.
const OPTION_SLIDER: f32 = 110.0;

impl Rig2d {
    /// The mode at the left; what shows, the zoom and Export at the right. Tools are in the column, their options in the
    /// row below.
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui) {
        let has = self.doc.is_some();
        let me = std::cell::RefCell::new(&mut *self);
        let left = |ui: &mut egui::Ui| {
            let this = &mut **me.borrow_mut();
            for (mode, glyph, name, tip) in [
                (
                    Mode::Setup,
                    "setup",
                    "Setup",
                    "Setup (Tab): edit the rest pose: draw bones, bind layers, shape meshes. Moves change the rest values.",
                ),
                (
                    Mode::Animate,
                    "animate",
                    "Animate",
                    "Animate (Tab): moving, rotating or scaling records keys at the playhead on the timeline.",
                ),
            ] {
                let on = this.mode == mode;
                let button = theme::icon_text_button(ui, glyph, name, on, tip);
                // The one mark that keys are being recorded.
                if on && mode == Mode::Animate {
                    let at = button.rect.right_top() + vec2(-theme::size::GAP_S, theme::size::GAP_S);
                    ui.painter().circle_filled(at, REC_DOT, theme::DANGER);
                }
                if button.clicked() {
                    this.set_mode(mode);
                }
            }
        };
        let right = |ui: &mut egui::Ui| {
            let this = &mut **me.borrow_mut();
            crate::theme::enabled_group(ui, has, NO_FILE, |ui| {
                let tip = "Godot / glTF model, sprite sheet, PNG frames, GIF, APNG or video, with their settings";
                if theme::primary_button(ui, "export", "Export", tip).clicked() {
                    this.open_export();
                }
            });
            ui.separator();
            let tips = ["Zoom in (scroll)", "Zoom out (scroll)", "Actual size (100%)", "Fit the whole rig in the view (F)"];
            if let Some(z) = crate::ui::canvas2d::zoom_buttons(ui, this.view.zoom, has, tips) {
                this.view.press(z);
            }
            ui.separator();
            crate::ui::menu::named(ui, "eye", "Show", |ui| this.show_menu(ui));
        };
        theme::module_bar(ui, "rig_bar", left, right);
    }

    /// What is drawn over the picture, what the preview plays, and the panels.
    fn show_menu(&mut self, ui: &mut egui::Ui) {
        use crate::ui::menu;
        let mut helpers = !self.clean;
        if menu::check(ui, &mut helpers, "Helpers  H")
            .on_hover_text("Everything drawn over the picture: bones, meshes, handles. While off, clicking and dragging still work")
            .changed()
        {
            self.clean = !helpers;
        }
        theme::enabled_group(ui, helpers, "Turn on Helpers first", |ui| {
            menu::check(ui, &mut self.show_bones, "Bones").on_hover_text("While hidden, bones cannot be picked or box-selected");
            menu::check(ui, &mut self.show_mesh, "Mesh of the selection");
            menu::check(ui, &mut self.qa.show_names, "Bone names");
        });
        ui.separator();
        let mut changed = menu::check(ui, &mut self.fx_on, "Effects")
            .on_hover_text("Layer effects and effect layers while playing or in Animate mode")
            .changed();
        changed |= menu::check(ui, &mut self.x.phys_on, "Bone physics")
            .on_hover_text("Jiggle, gravity and wind in the preview. Exports always bake it in")
            .changed();
        self.dirty |= changed;
        ui.separator();
        self.panel_rows(ui);
        if menu::tick(ui, self.qa.simple, "Simple")
            .on_hover_text("Only the basics for emotes and quick animations: bones, mesh bend, swap sets, opacity and show / hide keys")
            .clicked()
        {
            self.set_simple(!self.qa.simple);
        }
    }

    pub(super) fn tool_rail(&mut self, ui: &mut egui::Ui) {
        let has = self.doc.is_some();
        let tools = |ui: &mut egui::Ui, columns: usize| {
            let more: &[ToolSpec] = if self.qa.simple { &[] } else { &MORE_TOOLS };
            for (n, t) in BASIC_TOOLS.iter().chain(more).enumerate() {
                // Several columns run on without a break, so no group leaves holes in its last row.
                if n == BASIC_TOOLS.len() && columns == 1 {
                    ui.add_space(theme::size::GAP_M);
                }
                let button = |ui: &mut egui::Ui| theme::tool_button(ui, t.glyph, self.tool == t.tool, t.title, t.key, t.help);
                if ui.add_enabled(has, button).on_disabled_hover_text(NO_FILE).clicked() {
                    self.set_tool(t.tool);
                }
            }
        };
        theme::rail(ui, RAIL, 0.0, tools, |_| {});
    }

    /// The options of the tool in use. The row is always there and always one line high, so picking a tool moves nothing.
    pub(super) fn options_row(&mut self, ui: &mut egui::Ui) {
        let options = |ui: &mut egui::Ui| {
            if self.doc.is_none() {
                return;
            }
            if let Some(t) = BASIC_TOOLS.iter().chain(&MORE_TOOLS).find(|t| t.tool == self.tool) {
                ui.label(RichText::new(t.title).color(theme::TEXT));
                ui.separator();
            }
            ui.spacing_mut().slider_width = OPTION_SLIDER;
            // Several of the options end in a word: with the bar's own gap the next box seems to belong to it.
            ui.spacing_mut().item_spacing.x = theme::size::GAP_L;
            self.tool_options(ui);
        };
        theme::tool_strip(ui, "rig_options", |ui| {
            theme::bar(ui, "rig_options", theme::size::BAR, theme::Slots { left: Some(Box::new(options)), ..Default::default() })
        });
    }

    /// Rig's rows of the shell's menu.
    pub(super) fn shell_menus(&mut self, ui: &mut egui::Ui) {
        if crate::ui::menu::item(ui, "import", "Import options…")
            .on_hover_text("What to bring in from a layered file, and the file the rig follows")
            .clicked()
        {
            self.qa.import_open = true;
            ui.close();
        }
    }

    pub(super) fn import_dialog(&mut self, ctx: &egui::Context) {
        if !self.qa.import_open {
            return;
        }
        let answer = crate::ui::dialog::Dialog::new("Import options").main("Done").show(ctx, |ui, _| {
            theme::section(ui, "The next file you open");
            for (on, name, tip) in [
                (&mut self.opts.masks, "Layer masks", "Apply the file's layer masks to the imported layers"),
                (&mut self.opts.clip, "Clipping groups", "Keep a layer drawn only where the one below is opaque"),
                (&mut self.opts.hidden, "Hidden layers", "Also import layers that are switched off in the file"),
                (&mut self.opts.paper, "Paper layer", "Include the white paper of CLIP files"),
            ] {
                theme::kit::form_row(ui, name, tip, |ui| theme::kit::switch(ui, on, "", name));
            }
            self.source_ui(ui);
        });
        if !answer.waiting() {
            self.qa.import_open = false;
        }
    }

    /// What to do next with the tool that is on; empty for Select, whose keys are in F1.
    pub(super) fn coach(&self) -> String {
        if self.doc.is_none() {
            return String::new();
        }
        if let Some(b) = self.qa.reparent {
            return format!("Click the new parent of {}. Empty space means no parent, Esc cancels.", self.bone_name(b));
        }
        match self.tool {
            Tool::Select => String::new(),
            Tool::Bone if matches!(self.sel, Sel::Bone(_)) => {
                "Drag to add a child of the selected bone. Esc ends the chain, Alt+drag draws one without a parent.".into()
            }
            Tool::Bone => "Drag to draw a bone. The next one you draw becomes its child.".into(),
            Tool::Mesh if self.sel_node().is_none() => "Click a layer to bend it.".into(),
            Tool::Mesh if self.mode == Mode::Animate => "Drag the points: the bend is keyed at the playhead.".into(),
            Tool::Mesh => "Drag the points to shape the layer at rest.".into(),
            Tool::Weights => self.weights_step().into(),
            Tool::Pivot => "Click where the selected layer should rotate and scale from.".into(),
            Tool::Liquid => "Drag from start to end, or click the points of a path and double-click to finish.".into(),
            Tool::Mask if self.sel_node().is_none() => "Click the layer or group to mask.".into(),
            Tool::Mask if self.ext_ui.mask_kind == tools::MaskKind::Polygon => {
                "Click the points of the mask. Click the first one or press Enter to close it.".into()
            }
            Tool::Mask => "Drag over the part to show.".into(),
            Tool::Text => "Click where the bubble goes, then type. Click a text to edit it, drag its white dot to aim the tail.".into(),
            Tool::Hole if self.sel_node().is_some() => {
                "Drag across the opening, or click it. Then move the layer near it: it bends in by itself.".into()
            }
            Tool::Hole => "Click the layer or group that goes into the hole.".into(),
        }
    }

    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        // A question that waits for a click goes before the last message.
        let fresh = theme::message_fresh(ui, "rig2d", &self.status) && self.qa.reparent.is_none();
        let step = self.coach();
        theme::status_bar(
            ui,
            "rig2d",
            |ui| {
                if let Some(d) = &self.doc {
                    theme::fact(ui, "layers", crate::util::text::pl(format!("{} layer(s)", d.nodes.len())));
                    theme::fact(ui, "bones", crate::util::text::pl(format!("{} bone(s)", d.bones.len())));
                    theme::fact(ui, "selected", format!("{} selected", self.sel_count()));
                    if let (Tool::Mesh, Some(l)) = (self.tool, self.sel_node().and_then(|i| d.layer(i))) {
                        theme::fact(
                            ui,
                            "points",
                            crate::util::text::pl(format!("{} point(s), {} triangles", l.uvs().len() / 2, l.tris().len() / 3)),
                        );
                    }
                }
                if fresh {
                    theme::hint(ui, &self.status);
                } else if !step.is_empty() {
                    theme::hint(ui, &step);
                }
            },
            |ui| {
                if theme::dev() {
                    theme::fact(ui, "gpu", self.rs.adapter.get_info().name);
                }
                if let Some(d) = &self.doc {
                    theme::fact(ui, "size", format!("{} × {} px", d.width, d.height));
                }
            },
        );
    }
    pub(super) fn empty_state(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        if let Some(p) = self.loading.as_ref().map(|l| l.0.clone()) {
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            theme::state_card(ui, rect, theme::StateKind::Loading, "", &format!("Loading {name}…"), "", &[], "", "");
            return;
        }
        let body = "Drop a PSD, CLIP or PNG on this window, draw bones (B), then animate (Tab).";
        if theme::empty_state(ui, rect, "Open a layered picture", body, &["Open file…"]) == Some(0) {
            self.open_dialog(ui.ctx());
        }
    }
}
