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

fn cluster(ui: &mut egui::Ui, _name: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        add(ui);
    });
}
fn itb(ui: &mut egui::Ui, compact: bool, id: &str, text: &str, selected: bool, tip: &str) -> egui::Response {
    if compact { theme::tool_button(ui, id, selected, text, "", tip) } else { theme::icon_text_button(ui, id, text, selected, tip) }
}
fn vsep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 28.0), Sense::hover());
    ui.painter().line_segment([pos2(r.center().x, r.min.y + 3.0), pos2(r.center().x, r.max.y - 1.0)], Stroke::new(1.0, theme::SEPARATOR));
}

impl Rig2d {
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui) {
        let has = self.doc.is_some();
        let compact = ui.available_width() < 1255.0;
        let me = std::cell::RefCell::new(&mut *self);
        let left = |ui: &mut egui::Ui| {
            let this = &mut **me.borrow_mut();
            let simple = this.qa.simple;
            cluster(ui, "Level", |ui| {
                if itb(ui, compact, "sparkle", "Simple", simple, "Simple mode: only the basics for emotes and quick animations: bones, mesh bend, swap sets (mouths, eyes), opacity and show / hide keys. Click again for every tool.").clicked() { this.set_simple(!simple); }
            });
            vsep(ui);
            cluster(ui, "Tools", |ui| {
                for (t, g, title, key, desc) in [
                    (
                        Tool::Select,
                        "select",
                        "Select",
                        "Q",
                        "Click a layer or bone to select it. Shift / Ctrl+click adds / toggles, drag empty space for a box (Alt = fully inside). Drag to move; handles rotate and scale; Alt+drag the origin cross moves the pivot.",
                    ),
                    (
                        Tool::Bone,
                        "bone",
                        "Bone",
                        "B",
                        "Drag in the view to draw a bone. While a bone is selected, new bones auto-parent to it (chain-style); Esc ends the chain, Alt+drag draws unparented. Setup mode only.",
                    ),
                    (
                        Tool::Mesh,
                        "wire",
                        "Mesh",
                        "M",
                        "Bend the selected layer: drag its points (soft radius and falloff in the tool bar).",
                    ),
                    (
                        Tool::Weights,
                        "weights",
                        "Weights",
                        "W",
                        "Paint how strongly each bone moves the selected skinned layer (bone, size, strength in the tool bar).",
                    ),
                    (
                        Tool::Pivot,
                        "pivot",
                        "Pivot",
                        "O",
                        "Click to move the selected layer's pivot, the point it rotates and scales around.",
                    ),
                ] {
                    if simple && t == Tool::Weights {
                        continue;
                    }
                    if theme::tool_button(ui, g, this.tool == t, title, key, desc).clicked() {
                        this.set_tool(t);
                    }
                }
                if simple {
                    if ui.add_enabled(has, |ui: &mut egui::Ui| itb(ui, compact, "switch", "Swap set", false, "Wraps the selected layer as one of several options of which only one shows (mouths, eyes, hands). Pick the option in the inspector; in Animate mode picking records a key.")).on_disabled_hover_text("Open a file first").clicked() { this.new_switch(this.dr.wrap_sibs); }
                    return;
                }
                let creating = matches!(this.tool, Tool::Liquid | Tool::Text | Tool::Mask | Tool::Hole);
                let r = ui
                    .add_enabled(has, |ui: &mut egui::Ui| {
                        itb(
                            ui,
                            compact,
                            "create",
                            "Create",
                            creating,
                            "Add something new: text and speech bubbles, masks, holes, liquids, effect layers, cameras.",
                        )
                    })
                    .on_disabled_hover_text("Open a file first");
                crate::ui::menu::of(&r).show(|ui| {
                    ui.set_min_width(250.0);
                    for (t, g, title, key, desc) in [
                        (
                            Tool::Text,
                            "text",
                            "Text & bubble",
                            "T",
                            "Click to place a speech bubble, thought, shout, caption or lettering, then type",
                        ),
                        (
                            Tool::Mask,
                            "mask",
                            "Mask",
                            "K",
                            "Draw a vector mask on the selected layer or group to reveal or hide parts of it",
                        ),
                        (
                            Tool::Hole,
                            "hole",
                            "Hole",
                            "J",
                            "Select the thing that goes in, then drag across the opening: moved near it, it bends in and disappears inside",
                        ),
                        (Tool::Liquid, "liquid", "Liquid", "L", "Draw a path: a glossy liquid layer that grows, sags and drips"),
                    ] {
                        if crate::ui::menu::item(ui, g, &format!("{title}  {key}")).on_hover_text(desc).clicked() {
                            this.set_tool(t);
                        }
                    }
                    ui.separator();
                    if crate::ui::menu::item(ui, "fxlayer", "Effect layer")
                        .on_hover_text("Applies a Screen FX stack (god rays, rain, bloom...) to everything below it")
                        .clicked()
                    {
                        fx_layers::add_effect_layer(this);
                    }
                    if crate::ui::menu::item(ui, "switch", "Swap set")
                        .on_hover_text("Wraps the selected layer as one of several options of which only one shows (mouths, hands)")
                        .clicked()
                    {
                        this.new_switch(this.dr.wrap_sibs);
                    }
                    if crate::ui::menu::item(ui, "camera", "Camera (1920 x 1080)")
                        .on_hover_text("Frames the shot: exports and Camera view render through it")
                        .clicked()
                    {
                        this.add_camera(1920, 1080);
                    }
                });
            });
            if !simple {
                vsep(ui);
                cluster(ui, "Scene", |ui| {
                    let cur = if has { fx_layers::current_filter(this) } else { None };
                    let r = ui
                        .add_enabled(has, |ui: &mut egui::Ui| {
                            itb(
                                ui,
                                compact,
                                "filter",
                                "Look",
                                cur.is_some(),
                                "A look for the whole picture: manga, cel, pixel art, CRT, VHS, film... Exports include it.",
                            )
                        })
                        .on_disabled_hover_text("Open a file first");
                    crate::ui::menu::of(&r).stays_open().show(|ui| {
                        ui.set_min_width(300.0);
                        let mut f = cur.clone();
                        if crate::screenfx::filter::filter_ui(ui, "rig2d", &mut f) {
                            if ui.input(|i| i.pointer.any_down()) {
                                fx_layers::set_filter_live(this, f);
                            } else {
                                fx_layers::set_filter(this, f);
                            }
                        }
                    });
                    let r = theme::tool_button(
                        ui,
                        "wind",
                        false,
                        "Wind & gravity",
                        "",
                        "Global wind (strength, direction, speed, turbulence, gusts, seed) and gravity that push every bone with physics on. Keyable in Animate mode.",
                    );
                    crate::ui::menu::of(&r).stays_open().show(|ui| this.wind_panel(ui));
                    let r = theme::tool_button(
                        ui,
                        "camera",
                        false,
                        "Cameras",
                        "",
                        "Add and manage cameras: exports and Camera view render through the active camera (size, pan, zoom, rotate, shake, follow).",
                    );
                    crate::ui::menu::of(&r).stays_open().show(|ui| this.camera_panel(ui));
                    if ui
                        .add_enabled(has, |ui: &mut egui::Ui| {
                            theme::tool_button(
                                ui,
                                "camview",
                                this.sc.cam_view,
                                "Camera view",
                                "",
                                "Render the viewport exactly as the active camera sees it. Esc leaves.",
                            )
                        })
                        .on_disabled_hover_text("Open a file first")
                        .clicked()
                    {
                        if this.doc.as_ref().is_some_and(|d| d.active_camera().is_some()) {
                            this.sc.cam_view = !this.sc.cam_view;
                            this.dirty = true;
                        } else {
                            this.status = "Add a camera first (Create > Camera)".into();
                        }
                    }
                    if theme::tool_button(
                        ui,
                        "assets",
                        this.ext_ui.assets_open,
                        "Assets",
                        "",
                        "Open the asset browser: textures from the shared library to add as layers, fills or backgrounds.",
                    )
                    .clicked()
                    {
                        this.ext_ui.assets_open = !this.ext_ui.assets_open;
                    }
                    if theme::tool_button(
                        ui,
                        "drive",
                        this.dr.open,
                        "Drive controls",
                        "",
                        "Sliders and 2D handles that move many layers, bones and meshes at once.",
                    )
                    .clicked()
                    {
                        this.dr.open = !this.dr.open;
                        if this.dr.open {
                            this.dr.overlay = true;
                        }
                    }
                });
            }
            vsep(ui);
            cluster(ui, "Mode", |ui| {
                if itb(
                    ui,
                    compact,
                    "setup",
                    "Setup",
                    this.mode == Mode::Setup,
                    "Setup (Tab): edit the rest pose: draw bones, bind layers, shape meshes. Moves change the rest values.",
                )
                .clicked()
                {
                    this.set_mode(Mode::Setup);
                }
                let animate = itb(
                    ui,
                    compact,
                    "animate",
                    "Animate",
                    this.mode == Mode::Animate,
                    "Animate (Tab): moving, rotating or scaling records keys at the playhead on the timeline.",
                );
                // The one mark that keys are being recorded.
                if this.mode == Mode::Animate {
                    ui.painter().circle_filled(animate.rect.right_top() + vec2(-4.0, 4.0), 3.0, theme::DANGER);
                }
                if animate.clicked() {
                    this.set_mode(Mode::Animate);
                }
            });
            vsep(ui);
            cluster(ui, "View", |ui| {
                if theme::tool_button(ui, "fit", false, "Fit to window", "F", "Zoom and centre the whole document in the view.").clicked() {
                    this.view.request_fit();
                }
                if theme::tool_button(ui, "eye", !this.clean, "Helpers", "H", "Show or hide everything drawn on top of the picture: bones, meshes, handles, gizmos. Off = clean view; clicking and dragging still work.").clicked() { this.clean = !this.clean; }
                if simple {
                    if theme::tool_button(
                        ui,
                        "onion",
                        this.onion,
                        "Onion skin",
                        "",
                        "Ghost the previous (red) and next (blue) frames while posing in Animate mode",
                    )
                    .clicked()
                    {
                        this.onion = !this.onion;
                        this.dirty = true;
                    }
                } else {
                    let r = theme::tool_button(
                        ui,
                        "overlays",
                        false,
                        "Overlays & preview",
                        "",
                        "Which helpers to draw, and what the preview simulates",
                    );
                    crate::ui::menu::of(&r).stays_open().show(|ui| { ui.set_min_width(230.0);
                    ui.label(RichText::new("Draw").small().color(theme::TEXT_MUTED));
                    crate::ui::menu::check(ui, &mut this.show_bones, "Bones").on_hover_text("While hidden, bones cannot be picked or box-selected");
                    crate::ui::menu::check(ui, &mut this.show_mesh, "Mesh wireframe of the selection");
                    crate::ui::menu::check(ui, &mut this.qa.show_names, "Bone names");
                    ui.separator(); ui.label(RichText::new("Posing").small().color(theme::TEXT_MUTED));
                    crate::ui::menu::check(ui, &mut this.qa.ik, "IK drag").on_hover_text("Animate mode: dragging a bone bends its chain so the bone's tip follows the mouse (like Moho's bone tool / Spine IK). Alt+drag still moves a bone");
                    ui.add_enabled(this.qa.ik, |ui: &mut egui::Ui| crate::ui::menu::check(ui, &mut this.qa.ik_full, "Whole chain")).on_disabled_hover_text("Turn IK on first").on_hover_text("Off: the bone and its parent bend (arms, legs). On: every bone up to the root follows. A locked bone stops the chain");
                    ui.separator(); ui.label(RichText::new("Preview").small().color(theme::TEXT_MUTED));
                    if crate::ui::menu::check(ui, &mut this.fx_on, "Effects").on_hover_text("Layer effects and effect layers while playing or in Animate mode").changed() { this.dirty = true; }
                    if crate::ui::menu::check(ui, &mut this.x.phys_on, "Bone physics").on_hover_text("Jiggle, gravity and wind in the preview. Exports always bake it in.").changed() { this.dirty = true; }
                    if crate::ui::menu::check(ui, &mut this.onion, "Onion skin").on_hover_text("Ghost the previous (red) and next (blue) frames while posing in Animate mode").changed() { this.dirty = true; }
                    if this.onion { ui.horizontal(|ui| {
                        if ui.add(crate::theme::drag_value(&mut this.onion_n).range(1..=4).prefix("±").suffix(" frames")).on_hover_text("How many frames to ghost on each side").changed() { this.dirty = true; }
                        if ui.add(crate::theme::slider(&mut this.onion_a, 0.1..=0.8).show_value(false)).on_hover_text("Ghost opacity").changed() { this.dirty = true; } }); }
                });
                }
                if theme::tool_button(
                    ui,
                    "play",
                    this.mini.on,
                    "Mini preview",
                    "P",
                    "A small floating window that plays the current animation on its own loop, clean, while you keep editing.",
                )
                .clicked()
                {
                    this.mini.on = !this.mini.on;
                }
            });
            vsep(ui);
            cluster(ui, "Edit", |ui| {
                if ui
                    .add_enabled(has, |ui: &mut egui::Ui| {
                        theme::tool_button(ui, "duplicate", false, "Duplicate", "Ctrl+D", "Copy the selected layers or groups.")
                    })
                    .on_disabled_hover_text("Open a file first")
                    .clicked()
                {
                    this.duplicate_selection();
                }
                if ui
                    .add_enabled(has, |ui: &mut egui::Ui| {
                        theme::tool_button(
                            ui,
                            "delete",
                            false,
                            "Delete",
                            "Del",
                            "Delete everything selected (layers, groups, bones). In Animate mode you are asked first.",
                        )
                    })
                    .on_disabled_hover_text("Open a file first")
                    .clicked()
                {
                    this.request_delete();
                }
            });
            vsep(ui);
            cluster(ui, "File", |ui| {
                if itb(
                    ui,
                    compact,
                    "open",
                    "Open",
                    false,
                    "Open a layered file (.psd, .clip) or a PNG / JPG (Ctrl+O). You can also drop a file on the window.",
                )
                .clicked()
                {
                    this.open_dialog(ui.ctx());
                }
                if ui
                    .add_enabled(has, |ui: &mut egui::Ui| {
                        itb(
                            ui,
                            compact,
                            "plus",
                            "New rig",
                            false,
                            "Put the open file away and start an empty rig (Ctrl+N). You are asked to save first if it has changes.",
                        )
                    })
                    .on_disabled_hover_text("Nothing is open")
                    .clicked()
                {
                    crate::modules::request_new_file();
                }
                if !simple {
                    let r = theme::tool_button(
                        ui,
                        "import",
                        false,
                        "Import options",
                        "",
                        "What to bring in the next time you open a file (masks, clipping groups, hidden layers, the paper layer), and the live source file the rig follows.",
                    );
                    crate::ui::menu::of(&r).stays_open().show(|ui| {
                        crate::theme::note(ui, crate::theme::Tone::Gold, "Applies the next time you open a file");
                        crate::ui::menu::check(ui, &mut this.opts.masks, "Layer masks")
                            .on_hover_text("Apply the file's layer masks to the imported layers");
                        crate::ui::menu::check(ui, &mut this.opts.clip, "Clipping groups")
                            .on_hover_text("Keep clipping relationships (a layer drawn only where the one below is opaque)");
                        crate::ui::menu::check(ui, &mut this.opts.hidden, "Hidden layers")
                            .on_hover_text("Also import layers that are switched off in the file");
                        crate::ui::menu::check(ui, &mut this.opts.paper, "Paper layer")
                            .on_hover_text("Include the white paper / background layer of CLIP files");
                        ui.separator();
                        this.source_ui(ui);
                    });
                }
            });
        };
        let right = |ui: &mut egui::Ui| {
            crate::theme::enabled_group(ui, has, "Open a file first", |ui| {
                if theme::primary_button(ui, "export", "Export", "Open the Export window: Godot / glTF model, sprite sheet, PNG frames, GIF, APNG or video, with their settings (open a file first)").clicked() {
                    me.borrow_mut().open_export();
                }
            });
        };
        theme::module_bar(ui, "rig_bar", left, right);
    }

    /// What to do next with the tool that is on; empty for Select, whose keys are in F1.
    pub(super) fn coach(&self) -> String {
        if self.doc.is_none() {
            return String::new();
        }
        match self.tool {
            Tool::Select => String::new(),
            Tool::Bone => if matches!(self.sel, Sel::Bone(_)) { "Drag to add a child of the selected bone (chain: just keep dragging out bones). Esc ends the chain, Alt+drag draws an unparented bone.".into() } else { "Drag to draw a root bone. The next bone you draw auto-parents to the selected one, so a chain is just drag, drag, drag. Esc ends the chain, Alt+drag draws unparented.".into() },
            Tool::Mesh => "Select a layer, then drag its points to bend it. Soft radius above; mesh detail in the inspector (Mesh).".into(),
            Tool::Weights => "Click a bone to pick it (or choose it above), then paint over a skinned layer.".into(),
            Tool::Pivot => "Click where the selected layer should rotate and scale from.".into(),
            Tool::Liquid => "Drag from start to end (or click a polyline, double-click to finish) to create a liquid layer.".into(),
            Tool::Mask => "Select a layer or group, then draw its mask: polygon, freehand, ellipse or brush (options above).".into(),
            Tool::Text => "Click where the bubble goes (pick a style in the bar above), then type. Click an existing text to edit it; drag its white dot to aim the tail.".into(),
            Tool::Hole => if self.sel_node().is_some() { "Drag across the opening (its width and tilt), or just click it. Then move the object toward the hole: it bends in on its own. Pink handles move / size the hole.".into() } else { "Select the layer or group that should go into the hole first.".into() },
        }
    }

    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let fresh = theme::message_fresh(ui, "rig2d", &self.status);
        let step = self.coach();
        theme::status_bar(
            ui,
            "rig2d",
            |ui| {
                if let Some(d) = &self.doc {
                    theme::fact(ui, "layers", format!("{} layers", d.nodes.len()));
                    theme::fact(ui, "bones", format!("{} bones", d.bones.len()));
                    theme::fact(ui, "selected", format!("{} selected", self.sel_count()));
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
