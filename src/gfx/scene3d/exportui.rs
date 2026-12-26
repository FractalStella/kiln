//! The Export card of Model and Level (`Tab::bar_end`): the formats, their options and what is in the file.
use super::formatui::OTHER_FORMATS;
use super::*;
use crate::theme::{self, kit};
use crate::ui::export_card::{self, End, ExportCard, Format};
use egui::RichText;

/// The formats written here; the others go by their key in `OTHER_FORMATS`.
const GLB: &str = "glb";
const BUNDLE: &str = "bundle";
const VRM: &str = "vrm";
const ENV: &str = "env";
/// The height of the environment's text before it scrolls.
const ENV_TEXT_H: f32 = 220.0;

/// How many rows a format has of its own in the card. The bundle has the most.
fn rows_of(format: &str) -> usize {
    match format {
        BUNDLE => 2,
        ENV => 1,
        _ => 0,
    }
}

fn quiet(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.add(egui::Label::new(RichText::new(text).small().color(theme::TEXT_MUTED)).wrap());
}

impl BuildTab {
    pub(super) fn export_card(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, cx: &mut TabCtx) {
        let level = self.kind == Kind::Level;
        let (id, tip, empty) = if level {
            ("level", "The level for your game, or as a glTF file for any 3D program", "Draw a room or add a shape first")
        } else {
            ("model", "The model for your game, or as a file for any 3D program", "Add a shape or import a model first")
        };
        let mut what = GLB;
        // Until one is picked the first of the list is shown.
        let shown = if self.export_format.is_empty() && level { BUNDLE } else { self.export_format };
        let pressed = ExportCard::new(id, tip)
            .nothing_when(scene.objects.is_empty(), empty)
            .keep_rows(rows_of(BUNDLE) - rows_of(shown))
            .show(ui, |ui, end| what = self.export_rows(ui, scene, end));
        if pressed {
            self.export_as(what, scene, cx);
        }
    }

    /// The rows of the card. The answer is the format in use.
    fn export_rows(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene, end: &mut End) -> &'static str {
        let level = self.kind == Kind::Level;
        // Without a name of its own the files take the scene's file name.
        let hint = scene.file_name();
        let name = export_card::name_row(ui, &mut scene.name, &hint).on_hover_text("The scene's name, and of the files");
        if name.changed() {
            scene.touch();
            self.edited("rename scene");
        }
        let glb = Format::new(GLB, "glTF (.glb)", "For any 3D program: Blender, Unity, Unreal, three.js");
        let bundle = Format::new(BUNDLE, "Godot bundle", "Ready to drag into a Godot game: colliders, materials, lights and clips");
        let mut list = if level { vec![bundle, glb] } else { vec![glb, bundle] };
        let blender = crate::platform::blender::ready();
        let needs: Vec<String> = OTHER_FORMATS.iter().map(|(_, label, _)| format!("{label} (needs Blender)")).collect();
        if level {
            list.push(Format::new(ENV, "Only the environment", "The sky, fog and light as a Godot resource, for a scene of your own"));
        } else {
            let skin = scene.objects.iter().any(|o| o.skin.is_some());
            let vrm = Format::new(VRM, "VRM character", "VRM 1.0. Shape keys become expressions");
            list.push(vrm.off_when(!skin, "Needs a character with a humanoid skeleton"));
            for ((key, label, about), needs) in OTHER_FORMATS.into_iter().zip(&needs) {
                let here = blender || super::formatui::without_blender(key);
                list.push(Format::new(key, if here { label } else { needs }, about));
            }
        }
        let what = export_card::formats(ui, &mut self.export_format, &list);
        if !level && (self.animating || !scene.anims.is_empty()) {
            let clips: Vec<String> =
                scene.anims.iter().map(|a| format!("{} ({:.2} s{})", a.name, a.length, if a.looped { ", loops" } else { "" })).collect();
            let text = if clips.is_empty() { "None yet".into() } else { clips.join(", ") };
            kit::prop_row(ui, "Clips", "", |ui| ui.add(egui::Label::new(RichText::new(text).color(theme::TEXT_SECONDARY)).truncate()));
        }
        match what {
            BUNDLE => {
                let tip = if scene.objects.iter().any(|o| o.fog.is_some()) {
                    "The sky, fog, ambient light and sun. Off: fog walls need volumetric fog turned on in your own environment"
                } else {
                    "The sky, fog, ambient light and sun. Off: your own scene's are used"
                };
                kit::switch(ui, &mut scene.export_env, "With the environment", tip);
                let to = scene.godot_dir.as_ref().map(|d| format!("Saving writes the bundle again into {}", d.display()));
                theme::enabled_group(ui, to.is_some(), "Export the bundle once first: saving then writes to that folder", |ui| {
                    kit::switch(ui, &mut scene.godot_sync, "Again after each save", to.as_deref().unwrap_or_default())
                });
                end.place("A folder in your Godot game");
                end.main("Export bundle…");
            }
            ENV => {
                kit::Fold::new("The file's text").id_salt("env_tres_text").show(ui, |ui| {
                    let mut text = glb::env_tres(&scene.env);
                    egui::ScrollArea::vertical().max_height(ENV_TEXT_H).show(ui, |ui| {
                        ui.add(kit::TextEdit::multiline(&mut text).code_editor().desired_width(f32::INFINITY).interactive(false))
                    });
                });
                end.main("Export environment…");
            }
            GLB => end.main("Export .glb…"),
            VRM => end.main("Export .vrm…"),
            key => {
                end.place("Into a folder you choose next");
                end.main(format!("Export .{key}…"));
            }
        }
        if !self.export_msg.is_empty() {
            quiet(ui, &self.export_msg);
        }
        what
    }

    fn export_as(&mut self, what: &'static str, scene: &mut BuildScene, cx: &mut TabCtx) {
        let owner = self.animating.then_some("animate");
        let save = |bytes: Vec<u8>, kind: &'static str, ext: &'static str| {
            let file = format!("{}.{ext}", scene.file_name());
            crate::ui::files::save_bytes(
                move || crate::ui::files::Dialog::new().for_module(owner).add_filter(kind, &[ext]).set_file_name(&file),
                bytes,
            );
        };
        match what {
            GLB => match glb::export_glb_plain(scene, cx.shared) {
                Ok(bytes) => {
                    let note = glb::export_note(scene);
                    if !note.is_empty() {
                        crate::modules::notify(crate::modules::Level::Warn, note.trim_start_matches(" - ").to_string());
                    }
                    save(bytes, "glTF binary", GLB);
                }
                Err(e) => crate::modules::notify_brief(format!("Export failed: {e}")),
            },
            VRM => {
                let role = &crate::gfx::gfx3d::humanoid::bone_role;
                match glb::export_glb_plain(scene, cx.shared).and_then(|b| crate::export::vrm::wrap(&b, &scene.file_name(), "", role)) {
                    Ok(bytes) => save(bytes, "VRM", VRM),
                    Err(why) => crate::modules::notify_brief(format!("{why:#}")),
                }
            }
            BUNDLE => crate::ui::files::export_folder("build_bundle", move || {
                let title = "Export the bundle into this folder of your Godot game";
                crate::ui::files::Dialog::new().for_module(owner).set_title(title)
            }),
            ENV => crate::gfx::scene3d::world::save_env_only(scene, cx.shared),
            key => self.ask_format_export(key),
        }
    }
}
