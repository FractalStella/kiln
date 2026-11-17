//! Rig 2D chrome: the icon toolbar (clustered and labelled), collapsible inspector sections with an ember marker, the coach line, the empty state and the Export menu.
use super::*;
use crate::theme;
use egui::{Align2, FontId, RichText, Sense};

/// Collapsible section header: ember marker bar, chevron, title. Returns whether the body should be drawn (state is remembered per id).
pub fn sec(ui: &mut egui::Ui, id: &str, title: &str, default_open: bool) -> bool {
    let key = ui.make_persistent_id(("rig2d_sec", id)); let mut open = ui.data_mut(|d| *d.get_persisted_mut_or(key, default_open));
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click()); let p = ui.painter();
    p.rect_filled(rect, 0.0, if resp.hovered() { theme::INK3 } else { theme::INK2 }); p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, theme::EMBER);
    let c = pos2(rect.min.x + 14.0, rect.center().y); let col = if resp.hovered() { theme::EMBER_HI } else { theme::BONE2 };
    let tri = if open { vec![c + vec2(-4.0, -2.5), c + vec2(4.0, -2.5), c + vec2(0.0, 3.0)] } else { vec![c + vec2(-2.5, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.5, 4.0)] };
    p.add(egui::Shape::convex_polygon(tri, col, Stroke::NONE));
    p.text(pos2(rect.min.x + 24.0, rect.center().y), Align2::LEFT_CENTER, title, FontId::new(12.5, theme::semibold()), theme::BONE);
    if resp.clicked() { open = !open; ui.data_mut(|d| d.insert_persisted(key, open)); }
    ui.add_space(2.0); open
}
/// Small glyph inside a row (16px).
pub fn inline_glyph(ui: &mut egui::Ui, id: &str, col: Color32) { let (r, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover()); theme::glyph(ui.painter(), id, r.center(), col); }
/// Full-width menu row with an icon.
pub fn menu_item(ui: &mut egui::Ui, glyph: &str, text: &str, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(200.0), 24.0), Sense::click()); let p = ui.painter(); let hot = resp.hovered();
    if hot { p.rect_filled(rect, 2.0, theme::INK3); p.rect_stroke(rect, 2.0, Stroke::new(1.0, theme::EMBER_DIM), egui::StrokeKind::Inside); }
    theme::glyph(p, glyph, pos2(rect.min.x + 14.0, rect.center().y), if hot { Color32::WHITE } else { theme::BONE2 });
    p.text(pos2(rect.min.x + 30.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(13.5), if hot { Color32::WHITE } else { theme::BONE });
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
pub fn chan_name(c: Chan) -> &'static str { match c { Chan::X => "Position X", Chan::Y => "Position Y", Chan::Rot => "Rotation °", Chan::Sx => "Scale X", Chan::Sy => "Scale Y", Chan::Alpha => "Opacity" } }
pub fn chan_help(c: Chan) -> &'static str { match c { Chan::X => "Horizontal position relative to the parent (document units, right is positive)", Chan::Y => "Vertical position relative to the parent (up is positive)", Chan::Rot => "Rotation around the pivot in degrees (counter-clockwise is positive)", Chan::Sx => "Horizontal scale, 1 = original size (negative flips)", Chan::Sy => "Vertical scale, 1 = original size (negative flips)", Chan::Alpha => "Opacity, 1 = fully visible" } }

thread_local! { static COMPACT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
fn cluster(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 1.0; if !COMPACT.with(|c| c.get()) { ui.add(egui::Label::new(RichText::new(title).size(9.5).extra_letter_spacing(1.4).color(theme::BONE3)).extend()); } ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 2.0; add(ui); }); });
}
fn itb(ui: &mut egui::Ui, compact: bool, id: &str, text: &str, selected: bool, tip: &str) -> egui::Response { if compact { theme::tool_button(ui, id, selected, text, "", tip) } else { theme::icon_text_button(ui, id, text, selected, tip) } }
fn vsep(ui: &mut egui::Ui) { let (r, _) = ui.allocate_exact_size(vec2(9.0, 40.0), Sense::hover()); ui.painter().line_segment([pos2(r.center().x, r.min.y + 3.0), pos2(r.center().x, r.max.y - 1.0)], Stroke::new(1.0, theme::LINE)); }

impl Rig2d {
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui) {
        let has = self.doc.is_some(); let compact = ui.available_width() < 1240.0; COMPACT.with(|c| c.set(ui.available_width() < 980.0));   // narrow window: labelled buttons become icons (tooltips keep the names), very narrow: no cluster titles
        // one row: on narrow windows the labelled buttons turn into icons, cluster titles go and the row scrolls sideways if it still does not fit
        egui::ScrollArea::horizontal().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0; ui.add_space(2.0);
            let simple = self.qa.simple;
            cluster(ui, "Level", |ui| {
                if itb(ui, compact, "sparkle", "Simple", simple, "Simple mode: only the basics for emotes and quick animations: bones, mesh bend, swap sets (mouths, eyes), opacity and show / hide keys. Click again for every tool.").clicked() { self.set_simple(!simple); }
            });
            vsep(ui);
            cluster(ui, "Tools", |ui| {
                for (t, g, title, key, desc) in [
                    (Tool::Select, "select", "Select", "Q", "Click a layer or bone to select it. Shift / Ctrl+click adds / toggles, drag empty space for a box (Alt = fully inside). Drag to move; handles rotate and scale; Alt+drag the origin cross moves the pivot."),
                    (Tool::Bone, "bone", "Bone", "B", "Drag in the view to draw a bone. While a bone is selected, new bones auto-parent to it (chain-style); Esc ends the chain, Alt+drag draws unparented. Setup mode only."),
                    (Tool::Mesh, "wire", "Mesh", "M", "Bend the selected layer: drag its points (soft radius and falloff in the tool bar)."),
                    (Tool::Weights, "weights", "Weights", "W", "Paint how strongly each bone moves the selected skinned layer (bone, size, strength in the tool bar)."),
                    (Tool::Pivot, "pivot", "Pivot", "O", "Click to move the selected layer's pivot, the point it rotates and scales around."),
                ] { if simple && t == Tool::Weights { continue; } if theme::tool_button(ui, g, self.tool == t, title, key, desc).clicked() { self.set_tool(t); } }
                if simple {
                    if ui.add_enabled(has, |ui: &mut egui::Ui| itb(ui, compact, "switch", "Swap set", false, "Wraps the selected layer as one of several options of which only one shows (mouths, eyes, hands). Pick the option in the inspector; in Animate mode picking records a key.")).clicked() { self.new_switch(self.dr.wrap_sibs); }
                    return;
                }
                let creating = matches!(self.tool, Tool::Liquid | Tool::Text | Tool::Mask | Tool::Hole);
                let r = ui.add_enabled(has, |ui: &mut egui::Ui| itb(ui, compact, "create", "Create", creating, "Add something new: text and speech bubbles, masks, holes, liquids, effect layers, cameras."));
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| { ui.set_min_width(250.0);
                    for (t, g, title, key, desc) in [
                        (Tool::Text, "text", "Text & bubble", "T", "Click to place a speech bubble, thought, shout, caption or lettering, then type"),
                        (Tool::Mask, "mask", "Mask", "K", "Draw a vector mask on the selected layer or group to reveal or hide parts of it"),
                        (Tool::Hole, "hole", "Hole", "J", "Select the thing that goes in, then drag across the opening: moved near it, it bends in and disappears inside"),
                        (Tool::Liquid, "liquid", "Liquid", "L", "Draw a path: a glossy liquid layer that grows, sags and drips"),
                    ] { if menu_item(ui, g, &format!("{title}   ({key})"), desc).clicked() { self.set_tool(t); } }
                    ui.separator();
                    if menu_item(ui, "fxlayer", "Effect layer", "Applies a Screen FX stack (god rays, rain, bloom...) to everything below it").clicked() { fx_layers::add_effect_layer(self); }
                    if menu_item(ui, "switch", "Swap set", "Wraps the selected layer as one of several options of which only one shows (mouths, hands)").clicked() { self.new_switch(self.dr.wrap_sibs); }
                    if menu_item(ui, "camera", "Camera (1920 x 1080)", "Frames the shot: exports and Camera view render through it").clicked() { self.add_camera(1920, 1080); }
                });
            });
            if !simple { vsep(ui);
            cluster(ui, "Scene", |ui| {
                let cur = if has { fx_layers::current_filter(self) } else { None };
                let r = ui.add_enabled(has, |ui: &mut egui::Ui| itb(ui, compact, "filter", "Look", cur.is_some(), "A look for the whole picture: manga, cel, pixel art, CRT, VHS, film... Exports include it."));
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| { ui.set_min_width(300.0); let mut f = cur.clone(); if crate::screenfx::filter::filter_ui(ui, "rig2d", &mut f) { if ui.input(|i| i.pointer.any_down()) { fx_layers::set_filter_live(self, f); } else { fx_layers::set_filter(self, f); } } });
                let r = theme::tool_button(ui, "wind", false, "Wind & gravity", "", "Global wind (strength, direction, speed, turbulence, gusts, seed) and gravity that push every bone with physics on. Keyable in Animate mode.");
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.wind_panel(ui));
                let r = theme::tool_button(ui, "camera", false, "Cameras", "", "Add and manage cameras: exports and Camera view render through the active camera (size, pan, zoom, rotate, shake, follow).");
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.camera_panel(ui));
                if ui.add_enabled(has, |ui: &mut egui::Ui| theme::tool_button(ui, "camview", self.sc.cam_view, "Camera view", "", "Render the viewport exactly as the active camera sees it. Esc leaves.")).clicked() {
                    if self.doc.as_ref().is_some_and(|d| d.active_camera().is_some()) { self.sc.cam_view = !self.sc.cam_view; self.dirty = true; } else { self.status = "Add a camera first (Create > Camera)".into(); } }
                if theme::tool_button(ui, "assets", self.ext_ui.assets_open, "Assets", "", "Open the asset browser: textures from the shared library to add as layers, fills or backgrounds.").clicked() { self.ext_ui.assets_open = !self.ext_ui.assets_open; }
                if theme::tool_button(ui, "drive", self.dr.open, "Drive controls", "", "Sliders and 2D handles that move many layers, bones and meshes at once (like Live2D parameters).").clicked() { self.dr.open = !self.dr.open; if self.dr.open { self.dr.overlay = true; } }
            }); }
            vsep(ui);
            cluster(ui, "Mode", |ui| {
                if itb(ui, compact, "setup", "Setup", self.mode == Mode::Setup, "Setup (Tab): edit the rest pose: draw bones, bind layers, shape meshes. Moves change the rest values.").clicked() { self.set_mode(Mode::Setup); }
                if itb(ui, compact, "animate", "Animate", self.mode == Mode::Animate, "Animate (Tab): moving, rotating or scaling records keys at the playhead on the timeline.").clicked() { self.set_mode(Mode::Animate); }
            });
            vsep(ui);
            cluster(ui, "View", |ui| {
                if theme::tool_button(ui, "fit", false, "Fit to window", "F", "Zoom and centre the whole document in the view.").clicked() { self.fit_next = true; }
                if theme::tool_button(ui, "eye", !self.clean, "Helpers", "H", "Show or hide everything drawn on top of the picture: bones, meshes, handles, gizmos. Off = clean view; clicking and dragging still work.").clicked() { self.clean = !self.clean; }
                if simple { if theme::tool_button(ui, "onion", self.onion, "Onion skin", "", "Ghost the previous (red) and next (blue) frames while posing in Animate mode").clicked() { self.onion = !self.onion; self.dirty = true; } }
                else { let r = theme::tool_button(ui, "overlays", false, "Overlays & preview", "", "Which helpers to draw, and what the preview simulates");
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| { ui.set_min_width(230.0);
                    ui.label(RichText::new("Draw").small().color(theme::BONE3));
                    ui.checkbox(&mut self.show_bones, "Bones").on_hover_text("While hidden, bones cannot be picked or box-selected");
                    ui.checkbox(&mut self.show_mesh, "Mesh wireframe of the selection");
                    ui.checkbox(&mut self.qa.show_names, "Bone names");
                    ui.separator(); ui.label(RichText::new("Posing").small().color(theme::BONE3));
                    ui.checkbox(&mut self.qa.ik, "IK drag").on_hover_text("Animate mode: dragging a bone bends its chain so the bone's tip follows the mouse (like Moho's bone tool / Spine IK). Alt+drag still moves a bone");
                    ui.add_enabled(self.qa.ik, egui::Checkbox::new(&mut self.qa.ik_full, "Whole chain")).on_hover_text("Off: the bone and its parent bend (arms, legs). On: every bone up to the root follows. A locked bone stops the chain");
                    ui.separator(); ui.label(RichText::new("Preview").small().color(theme::BONE3));
                    if ui.checkbox(&mut self.fx_on, "Effects").on_hover_text("Layer effects and effect layers while playing or in Animate mode").changed() { self.dirty = true; }
                    if ui.checkbox(&mut self.x.phys_on, "Bone physics").on_hover_text("Jiggle, gravity and wind in the preview. Exports always bake it in.").changed() { self.dirty = true; }
                    if ui.checkbox(&mut self.onion, "Onion skin").on_hover_text("Ghost the previous (red) and next (blue) frames while posing in Animate mode").changed() { self.dirty = true; }
                    if self.onion { ui.horizontal(|ui| {
                        if ui.add(crate::theme::drag_value(&mut self.onion_n).range(1..=4).prefix("±").suffix(" frames")).on_hover_text("How many frames to ghost on each side").changed() { self.dirty = true; }
                        if ui.add(crate::theme::slider(&mut self.onion_a, 0.1..=0.8).show_value(false)).on_hover_text("Ghost opacity").changed() { self.dirty = true; } }); }
                }); }
                if theme::tool_button(ui, "play", self.mini.on, "Mini preview", "P", "A small floating window that plays the current animation on its own loop, clean, while you keep editing.").clicked() { self.mini.on = !self.mini.on; }
            });
            vsep(ui);
            cluster(ui, "Edit", |ui| {
                if ui.add_enabled(self.undo.len() > 1, |ui: &mut egui::Ui| theme::tool_button(ui, "undo", false, "Undo", "Ctrl+Z", "Undo the last edit.")).clicked() { self.do_undo(); }
                if ui.add_enabled(!self.redo.is_empty(), |ui: &mut egui::Ui| theme::tool_button(ui, "redo", false, "Redo", "Ctrl+Shift+Z", "Redo the edit you just undid.")).clicked() { self.do_redo(); }
                if ui.add_enabled(has, |ui: &mut egui::Ui| theme::tool_button(ui, "duplicate", false, "Duplicate", "Ctrl+D", "Copy the selected layers or groups.")).clicked() { self.duplicate_selection(); }
                if ui.add_enabled(has, |ui: &mut egui::Ui| theme::tool_button(ui, "delete", false, "Delete", "Del", "Delete everything selected (layers, groups, bones). In Animate mode you are asked first.")).clicked() { self.request_delete(); }
            });
            vsep(ui);
            cluster(ui, "Import / export", |ui| {
                if itb(ui, compact, "open", "Open", false, "Open a layered file (.psd, .clip) or a PNG / JPG (Ctrl+O). You can also drop a file on the window.").clicked() { self.open_dialog(ui.ctx()); }
                if !simple { let r = itb(ui, compact, "import", "Import", false, "What to bring in the next time you open a file (masks, clipping groups, hidden layers, the paper layer), and the live source file the rig follows.");
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.label(RichText::new("Applies the next time you open a file").small().color(theme::BONE3));
                    ui.checkbox(&mut self.opts.masks, "Layer masks").on_hover_text("Apply the file's layer masks to the imported layers");
                    ui.checkbox(&mut self.opts.clip, "Clipping groups").on_hover_text("Keep clipping relationships (a layer drawn only where the one below is opaque)");
                    ui.checkbox(&mut self.opts.hidden, "Hidden layers").on_hover_text("Also import layers that are switched off in the file");
                    ui.checkbox(&mut self.opts.paper, "Paper layer").on_hover_text("Include the white paper / background layer of CLIP files");
                    ui.separator(); self.source_ui(ui);
                }); }
                let r = ui.add_enabled(has, |ui: &mut egui::Ui| itb(ui, compact, "export", "Export", false, "Export the rig: Godot .glb model, sprite sheet, PNG frames, GIF, APNG or video."));
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| { ui.set_min_width(270.0); self.export_ui(ui); });
            });
        }));
    }

    /// Export settings and buttons (the toolbar Export menu).
    pub(super) fn export_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Model").small().color(theme::BONE3));
        ui.horizontal(|ui| { ui.label("Scale (pixels per unit)").on_hover_text("How many image pixels make one engine unit in the .glb"); ui.add(crate::theme::drag_value(&mut self.ppu).range(1.0..=10000.0)).on_hover_text("Pixels per unit: 100 means a 1000 px tall character is 10 units tall"); });
        ui.checkbox(&mut self.cutout, "Hard edges (cutout)").on_hover_text("Cutout: alpha-tested hard edges instead of smooth blended transparency (cheaper, no sorting issues in the engine)");
        let unity = crate::unity::is_unity();
        if chrome_item(ui, "export", if unity { "Unity model (.glb + prefab)" } else { "Godot model (.glb)" }, if unity { "Pick a folder in Assets: the .glb, a prefab with its clips and sounds, and Kiln's editor scripts. Needs the glTFast package. Live screen effects stay in Godot: bake them to a sprite sheet for Unity" } else { "Pick a folder: the .glb is saved into it. Screen effects travel inside the .glb as a live Godot shader; a ready-to-drag <name>.tscn (and kiln_fx.gd when there are effects) is saved next to it" }).clicked() { self.run_export(0); }
        if let Some(k) = fx_layers::glb_warning(self, ui) { self.run_export(k); }
        if chrome_item(ui, "export", "glTF model (.glb) - any 3D app", "A standard .glb for Blender, Unity, Unreal, three.js...: meshes, skin, cameras and clips. No Godot extras (screen effects and sounds stay out; bake effects to a sheet / GIF if you need them).").clicked() { self.run_export(8); }
        ui.separator(); ui.label(RichText::new("Animation").small().color(theme::BONE3));
        ui.horizontal(|ui| { ui.add(crate::theme::drag_value(&mut self.sheet_scale).range(0.1..=4.0).speed(0.05).prefix("x ")).on_hover_text("Render size of sprite sheets, frames and videos (1 = document size)"); ui.label(RichText::new("render scale").small().color(theme::BONE3)); });
        if chrome_item(ui, "dope", if unity { "Sprite sheet + prefab" } else { "Sprite sheet + .tres" }, if unity { "A zip to extract under Assets: the sheet, sliced into sprites with an AnimationClip, Animator and prefab" } else { "One sheet image plus a Godot SpriteFrames resource" }).clicked() { self.run_export(1); }
        if chrome_item(ui, "layers", "PNG frames", "One PNG per frame").clicked() { self.run_export(2); }
        if chrome_item(ui, "play", "Animated GIF", "Transparent, palette quantised in parallel").clicked() { self.run_export(3); }
        if chrome_item(ui, "play", "Animated APNG", "Lossless, full alpha").clicked() { self.run_export(4); }
        for (k, f, tip) in [(5u8, Format::Mp4, "H.264 (NVENC on the GPU when available), opaque over black"), (6, Format::Webm, "VP9 with alpha"), (7, Format::Mov, "ProRes 4444 with alpha, for video editors")] { if Format::video_available_ui(f) && chrome_item(ui, "play", &format!("Video {}", f.label()), tip).clicked() { self.run_export(k); } }
    }

    /// One line telling what the active tool does and what to do next.
    pub(super) fn coach(&self) -> String {
        if self.doc.is_none() { return if self.loading.is_some() { "Loading, please wait…".into() } else { "Open a layered PSD or CLIP file (Ctrl+O), or drop one on the window.".into() }; }
        let n = self.sel_count(); let mode = if self.mode == Mode::Animate { "Animate: edits record keys at the playhead (I keys the selection). " } else { "" };
        let tool = match self.tool {
            Tool::Select => match n { 0 => "Click a layer or bone. Drag empty space for a box (Alt = fully inside), Shift/Ctrl+click to add. Pan: middle-drag or Space+drag. Ctrl+A selects all layers.".to_string(),
                1 => "Drag to move. Round handle rotates, square handle scales, Alt+drag the cross moves the pivot. The bar above the selection has the common actions.".to_string(),
                _ => format!("{n} selected: drag moves them all, the gizmo rotates and scales around the common pivot. Ctrl+click toggles, Ctrl+G groups, Del deletes.") },
            Tool::Bone => if matches!(self.sel, Sel::Bone(_)) { "Drag to add a child of the selected bone (chain: just keep dragging out bones). Esc ends the chain, Alt+drag draws an unparented bone.".into() } else { "Drag to draw a root bone. The next bone you draw auto-parents to the selected one, so a chain is just drag, drag, drag. Esc ends the chain, Alt+drag draws unparented.".into() },
            Tool::Mesh => "Select a layer, then drag its points to bend it. Soft radius above; mesh detail in the inspector (Mesh).".into(),
            Tool::Weights => "Click a bone to pick it (or choose it above), then paint over a skinned layer.".into(),
            Tool::Pivot => "Click where the selected layer should rotate and scale from.".into(),
            Tool::Liquid => "Drag from start to end (or click a polyline, double-click to finish) to create a liquid layer.".into(),
            Tool::Mask => "Select a layer or group, then draw its mask: polygon, freehand, ellipse or brush (options above).".into(),
            Tool::Text => "Click where the bubble goes (pick a style in the bar above), then type. Click an existing text to edit it; drag its white dot to aim the tail.".into(),
            Tool::Hole => if self.sel_node().is_some() { "Drag across the opening (its width and tilt), or just click it. Then move the object toward the hole: it bends in on its own. Pink handles move / size the hole.".into() } else { "Select the layer or group that should go into the hole first.".into() },
        };
        format!("{mode}{tool}")
    }
    /// One line: the latest notice (fades back to the tool tip after a few seconds), the selection count and the GPU.
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let now = ui.ctx().input(|i| i.time); let key = egui::Id::unique("rig2d_notice");
        let (last, since): (String, f64) = ui.ctx().data(|d| d.get_temp(key)).unwrap_or_default();
        let since = if last != self.status { ui.ctx().data_mut(|d| d.insert_temp(key, (self.status.clone(), now))); now } else { since };
        let fresh = !self.status.is_empty() && now - since < 6.0; if fresh { ui.ctx().request_repaint_after(std::time::Duration::from_millis(500)); }
        egui::Panel::bottom("status").frame(egui::Frame::NONE.fill(theme::INK0).inner_margin(egui::Margin::symmetric(12, 4))).show(ui, |ui| {
            ui.horizontal(|ui| {
                if fresh { ui.label(RichText::new("●").color(theme::EMBER_HI)); ui.label(RichText::new(&self.status).color(theme::BONE)); }
                else { ui.label(RichText::new(">").strong().color(theme::EMBER_HI)); ui.label(RichText::new(self.coach()).color(theme::BONE2)).on_hover_text(&self.status); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if theme::dev() { ui.label(RichText::new(self.rs.adapter.get_info().name).small().color(theme::BONE3)); } let n = self.sel_count(); if n > 0 { ui.label(RichText::new(format!("{n} selected")).small().color(theme::EMBER_HI)); } });
            });
        });
    }
    /// Shown in the canvas while no file is loaded.
    pub(super) fn empty_state(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect(); let loading = self.loading.as_ref().map(|l| l.0.clone());
        // centred, but never above the top of the canvas when the window is short
        let (w, h) = (520.0f32.min(rect.width() - 24.0), 420.0); let top = (rect.center().y - 30.0 - h * 0.5).max(rect.top() + 14.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(egui::pos2(rect.center().x - w * 0.5, top), vec2(w, h))), |ui| {
            egui::Frame::new().fill(theme::INK1).stroke(Stroke::new(1.0, theme::LINE)).inner_margin(20.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(4.0, 30.0), Sense::hover()); ui.painter().rect_filled(r, 0.0, theme::EMBER); ui.vertical(|ui| { ui.label(RichText::new("Rig 2D").font(FontId::new(22.0, theme::semibold())).color(theme::BONE)); ui.label(RichText::new("Cut a layered drawing into parts, rig it with bones, animate it, export it.").color(theme::BONE3)); }); });
                ui.add_space(10.0);
                if let Some(p) = loading { ui.horizontal(|ui| { ui.spinner(); ui.label(format!("Loading {} …", p.file_name().unwrap_or_default().to_string_lossy())); }); }
                else {
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(RichText::new("Open file…").strong().color(Color32::WHITE)).fill(theme::EMBER_DIM).stroke(Stroke::new(1.0, theme::EMBER)).min_size(vec2(130.0, 30.0))).on_hover_text("Choose a .psd, .clip, .png or .jpg (Ctrl+O)").clicked() { self.open_dialog(ui.ctx()); }
                        ui.label(RichText::new("or drop a PSD, CLIP or PNG anywhere on this window").color(theme::BONE2));
                    });
                }
                ui.add_space(12.0); ui.label(RichText::new("First steps").size(10.0).extra_letter_spacing(1.4).color(theme::BONE3));
                for (n, g, head, body) in [("1", "open", "Open a layered file", "Every layer of a PSD or CLIP becomes a movable part. A single PNG works too."),
                    ("2", "bone", "Draw bones (B) in Setup", "Drag in the view to draw a skeleton, then pin or skin layers in the inspector (Rig)."),
                    ("3", "animate", "Switch to Animate (Tab)", "Move, rotate or scale parts and keys are recorded on the timeline. I keys the selection."),
                    ("4", "export", "Export", "Godot .glb model, sprite sheet + .tres, GIF, APNG or video from the Export menu.")] {
                    ui.horizontal_top(|ui| { ui.label(RichText::new(n).font(FontId::new(14.0, theme::semibold())).color(theme::EMBER_HI)); chrome_glyph(ui, g); ui.vertical(|ui| { ui.label(RichText::new(head).strong().color(theme::BONE)); ui.label(RichText::new(body).small().color(theme::BONE2)); }); });
                    ui.add_space(3.0);
                }
                ui.add_space(6.0); ui.label(RichText::new("Selecting: click, Shift/Ctrl+click for several, drag a box. Lock layers with the padlock; Del deletes.").small().color(theme::BONE3));
            });
        });
    }
}
fn chrome_item(ui: &mut egui::Ui, g: &str, t: &str, tip: &str) -> egui::Response { menu_item(ui, g, t, tip) }
fn chrome_glyph(ui: &mut egui::Ui, g: &str) { inline_glyph(ui, g, theme::EMBER_HI); }
