use super::*;
use crate::theme::{self, menu_item_icon, menu_text};
use egui::RichText;

impl Rig2d {
    fn doc_title(&self) -> String {
        let src = self.doc.as_ref().and_then(|d| d.ext.source.as_ref());
        src.and_then(|s| std::path::Path::new(&s.path).file_stem().map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_else(|| "Untitled rig".into())
    }

    /// The module bar: the open rig's tab, File / Edit / Keys / View, then undo, redo, Setup / Animate and the one main action.
    pub(super) fn module_bar(&mut self, ui: &mut egui::Ui) {
        let has = self.doc.is_some();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::size::GAP_S;
            let title = self.doc_title();
            chrome::inline_glyph(ui, "bone", theme::GROUP_5);
            ui.label(RichText::new(title).font(egui::FontId::new(theme::text::BODY, theme::semibold())).color(theme::TEXT));
            ui.add_space(theme::size::GAP_L);
            self.file_menu(ui, has);
            self.edit_menu(ui, has);
            menu_text(ui, "key", "Keys", |ui| {
                if has {
                    self.keys_menu(ui)
                } else {
                    ui.label(RichText::new("Open a file first").small().color(theme::TEXT_MUTED));
                }
            });
            self.view_menu(ui, has);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = theme::size::GAP_S;
                theme::enabled_group(ui, has, "Open a file first", |ui| {
                    if theme::primary_button(
                        ui,
                        "export",
                        "Export",
                        "Open the Export window: Godot / glTF model, sprite sheet, PNG frames, GIF, APNG or video, with their settings",
                    )
                    .clicked()
                    {
                        self.open_export();
                    }
                });
                ui.add_space(theme::size::GAP_M);
                let (can_undo, can_redo) = (self.undo.len() > 1, !self.redo.is_empty());
                if ui.add_enabled(can_redo, |ui: &mut egui::Ui| theme::tool_button(ui, "redo", false, "Redo", "Ctrl+Y", "")).clicked() {
                    self.do_redo();
                }
                if ui.add_enabled(can_undo, |ui: &mut egui::Ui| theme::tool_button(ui, "undo", false, "Undo", "Ctrl+Z", "")).clicked() {
                    self.do_undo();
                }
                ui.add_space(theme::size::GAP_M);
                // Right to left: Animate first, so Setup lands on its left.
                if theme::icon_text_button(
                    ui,
                    "animate",
                    "Animate",
                    self.mode == Mode::Animate,
                    "Animate (Tab): moving, rotating or scaling records keys at the playhead on the timeline.",
                )
                .clicked()
                {
                    self.set_mode(Mode::Animate);
                }
                if theme::icon_text_button(
                    ui,
                    "setup",
                    "Setup",
                    self.mode == Mode::Setup,
                    "Setup (Tab): edit the rest pose: draw bones, bind layers, shape meshes. Moves change the rest values.",
                )
                .clicked()
                {
                    self.set_mode(Mode::Setup);
                }
            });
        });
    }

    fn file_menu(&mut self, ui: &mut egui::Ui, has: bool) {
        menu_text(ui, "folder", "File", |ui| {
            if menu_item_icon(ui, "open", theme::INFO, "Open…   Ctrl+O")
                .on_hover_text("Open a layered file (.psd, .clip) or a PNG / JPG. You can also drop a file on the window.")
                .clicked()
            {
                self.open_dialog(ui.ctx());
                ui.close();
            }
            if ui
                .add_enabled(has, |ui: &mut egui::Ui| menu_item_icon(ui, "plus", theme::SUCCESS, "New rig   Ctrl+N"))
                .on_hover_text("Put the open file away and start an empty rig. You are asked to save first if it has changes.")
                .clicked()
            {
                crate::modules::request_new_file();
                ui.close();
            }
            if !self.qa.simple {
                theme::sub_menu(ui, "Import options", "import", |ui| {
                    crate::forge_ui::callout(ui, crate::forge_ui::Tone::Gold, "Applies the next time you open a file");
                    crate::forge_ui::toggle(ui, &mut self.opts.masks, "Layer masks", "Apply the file's layer masks to the imported layers");
                    crate::forge_ui::toggle(
                        ui,
                        &mut self.opts.clip,
                        "Clipping groups",
                        "Keep clipping relationships (a layer drawn only where the one below is opaque)",
                    );
                    crate::forge_ui::toggle(
                        ui,
                        &mut self.opts.hidden,
                        "Hidden layers",
                        "Also import layers that are switched off in the file",
                    );
                    crate::forge_ui::toggle(
                        ui,
                        &mut self.opts.paper,
                        "Paper layer",
                        "Include the white paper / background layer of CLIP files",
                    );
                    ui.separator();
                    self.source_ui(ui);
                });
            }
            ui.separator();
            if ui.add_enabled(has, |ui: &mut egui::Ui| menu_item_icon(ui, "export", theme::ACCENT, "Export…")).clicked() {
                self.open_export();
                ui.close();
            }
        });
    }

    fn edit_menu(&mut self, ui: &mut egui::Ui, has: bool) {
        menu_text(ui, "pen", "Edit", |ui| {
            if ui
                .add_enabled(self.undo.len() > 1, |ui: &mut egui::Ui| menu_item_icon(ui, "undo", theme::TEXT_SECONDARY, "Undo   Ctrl+Z"))
                .clicked()
            {
                self.do_undo();
                ui.close();
            }
            if ui
                .add_enabled(!self.redo.is_empty(), |ui: &mut egui::Ui| menu_item_icon(ui, "redo", theme::TEXT_SECONDARY, "Redo   Ctrl+Y"))
                .clicked()
            {
                self.do_redo();
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(has, |ui: &mut egui::Ui| menu_item_icon(ui, "duplicate", theme::INFO, "Duplicate   Ctrl+D"))
                .on_hover_text("Copy the selected layers or groups.")
                .clicked()
            {
                self.duplicate_selection();
                ui.close();
            }
            if ui
                .add_enabled(has, |ui: &mut egui::Ui| menu_item_icon(ui, "delete", theme::DANGER, "Delete   Del"))
                .on_hover_text("Delete everything selected (layers, groups, bones). In Animate mode you are asked first.")
                .clicked()
            {
                self.request_delete();
                ui.close();
            }
        });
    }

    fn view_menu(&mut self, ui: &mut egui::Ui, has: bool) {
        menu_text(ui, "eye", "View", |ui| {
            let tick = |on: bool, icon: &'static str| if on { "check" } else { icon };
            if ui.add_enabled(has, |ui: &mut egui::Ui| menu_item_icon(ui, "fit", theme::INFO, "Fit to window   F")).clicked() {
                self.view.request_fit();
                ui.close();
            }
            if menu_item_icon(ui, tick(!self.clean, "eye"), theme::INFO, "Helpers   H")
                .on_hover_text("Show or hide everything drawn on top of the picture: bones, meshes, handles, gizmos.")
                .clicked()
            {
                self.clean = !self.clean;
            }
            if menu_item_icon(ui, tick(self.mini.on, "play"), theme::GROUP_6, "Mini preview   P")
                .on_hover_text("A small floating window that plays the current animation on its own loop while you keep editing.")
                .clicked()
            {
                self.mini.on = !self.mini.on;
            }
            let simple = self.qa.simple;
            if menu_item_icon(ui, tick(simple, "sparkle"), theme::GROUP_7, "Simple mode")
                .on_hover_text("Only the basics for emotes and quick animations. Click again for every tool.")
                .clicked()
            {
                self.set_simple(!simple);
            }
        });
    }

    /// The tool bar row: the tool's badge, its own options, and the hint for what a drag does on the right.
    pub(super) fn options_bar(&mut self, ui: &mut egui::Ui) {
        let (glyph, name, col) = match self.tool {
            Tool::Select => ("select", "Select", theme::GROUP_6),
            Tool::Bone => ("bone", "Bone", theme::GROUP_5),
            Tool::Mesh => ("wire", "Mesh", theme::GROUP_2),
            Tool::Weights => ("weights", "Weights", theme::GROUP_4),
            Tool::Pivot => ("pivot", "Pivot", theme::GROUP_6),
            Tool::Liquid => ("liquid", "Liquid", theme::GROUP_8),
            Tool::Mask => ("mask", "Mask", theme::GROUP_7),
            Tool::Text => ("text", "Text", theme::GROUP_7),
            Tool::Hole => ("hole", "Hole", theme::GROUP_8),
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::size::GAP_M;
            chrome::inline_glyph(ui, glyph, col);
            ui.label(RichText::new(name).font(egui::FontId::new(theme::text::BODY, theme::semibold())).color(theme::TEXT));
            if self.has_options_bar() {
                ui.add_space(theme::size::GAP_M);
                self.ext_options_bar(ui);
            }
            let hint = self.coach();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(hint).size(theme::text::SMALL).color(theme::TEXT_MUTED)).truncate());
            });
        });
    }

    /// The Clips tab beside the timeline: every clip, click to open it, drag to reorder.
    pub(super) fn clips_tab(&mut self, ui: &mut egui::Ui) {
        let anims: Vec<(u32, String)> =
            self.doc.as_ref().map(|d| d.anims.iter().map(|a| (a.id, a.name.clone())).collect()).unwrap_or_default();
        let (pick, drop) = timeline::clip_list(ui, &anims, self.anim);
        if let Some(id) = pick {
            self.anim = Some(id);
            self.t = 0.0;
            self.x.ksel.clear();
            self.x.frames.clear();
            self.dirty = true;
            self.refresh_pose();
        }
        if let Some((aid, slot)) = drop {
            self.drop_clip(aid, slot);
        }
    }

    /// What the game gets from this rig: clips and their rate, parts and bones.
    pub(super) fn game_use(&mut self, ui: &mut egui::Ui) {
        let Some(d) = &self.doc else {
            ui.label(RichText::new("Open a file to see what it gives the game").size(theme::text::SMALL).color(theme::TEXT_MUTED));
            return;
        };
        let fps = d.anims.first().map_or(30.0, |a| a.fps);
        let rows = [
            ("Exports", ".glb · sprite sheet · GIF · video".to_string()),
            ("Clips", format!("{} · {fps:.0} fps", d.anims.len())),
            ("Parts", format!("{} layers · {} bones", d.nodes.iter().filter(|n| matches!(n.kind, Kind::Layer(_))).count(), d.bones.len())),
        ];
        egui::Frame::NONE.inner_margin(egui::Margin::same(theme::size::GAP_M as i8)).show(ui, |ui| {
            for (k, v) in rows {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(k).size(theme::text::SMALL).color(theme::TEXT_MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(v).size(theme::text::BODY).color(theme::TEXT)).truncate());
                    });
                });
            }
        });
    }
}
