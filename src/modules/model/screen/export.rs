//! What leaves Model: the Export card in the top bar, and the file that a game gets with each save.
use super::{Modelling, keys};
use crate::{
    formats::glb,
    project::auto_export::{self, ForgeFile},
    ui::{
        export_card::{self, ExportCard, Format},
        files::{self, Dialog},
    },
    util::{files::save_file, text::file_name},
};
use eframe::egui;

/// The folder of a game that models go into (`ui::files::layout`).
const FOLDER: &str = "meshes";
const UNNAMED: &str = "model";
/// Nodes keep the names from Model. Without this Godot reads "wheel" or "col" at the end of one as an order.
const AS_NAMED: &str = "nodes/use_name_suffixes=false\nnodes/use_node_type_suffixes=false\n";

/// What the card is set to.
#[derive(Default)]
pub struct Exporting {
    /// What the file is called, or nothing for the name of the saved scene.
    name: String,
    /// The name of the saved scene.
    pub saved_as: String,
    format: &'static str,
}

impl Modelling {
    pub(super) fn export_card(&mut self, ui: &mut egui::Ui) {
        let is_empty = !self.work.doc().has_game_meshes();
        let card = ExportCard::new(keys::TAB, "The scene as a file for any game engine or 3D program")
            .nothing_when(is_empty, "Add an object with faces, or show one that is hidden");
        let set = &mut self.exporting;
        let saved_as = file_name(&set.saved_as, UNNAMED);
        let pressed = card.show(ui, |ui, end| {
            export_card::name_row(ui, &mut set.name, &saved_as);
            let about =
                "Shapes, colours and UVs for any engine or 3D program, and collision where the engine reads it. Hidden objects stay out";
            export_card::formats(ui, &mut set.format, &[Format::new("glb", "glTF (.glb)", about)]);
            end.main("Export .glb…");
        });
        if pressed {
            let name = file_name(&set.name, &saved_as);
            let doc = self.work.doc().clone();
            self.view.paintings.follow(&doc);
            let skins = self.view.paintings.skins(&doc);
            let file = format!("{name}.glb");
            let dialog = move || Dialog::new().for_module(Some(keys::TAB)).add_filter("glTF binary", &["glb"]).set_file_name(&file);
            files::save(dialog, move |path| {
                save_file(path, &doc.glb(&name, &skins)?)?;
                Ok(format!("Saved {}", path.display()))
            });
        }
    }
    /// The model for the game of the open project, made when the scene is saved.
    pub(super) fn game_files(&mut self, stem: &str) -> Vec<ForgeFile> {
        let Some((project, game)) = auto_export::game_folder().filter(|_| self.work.doc().has_game_meshes()) else { return vec![] };
        let folder = auto_export::res_dir(&project, &game, FOLDER);
        let (doc, name) = (self.work.doc().clone(), file_name(stem, UNNAMED));
        self.view.paintings.follow(&doc);
        let skins = self.view.paintings.skins(&doc);
        let make = move || {
            let file = format!("{name}.glb");
            let import = glb::godot_import(&format!("{folder}/{file}"), AS_NAMED);
            Ok(vec![(file.clone(), doc.glb(&name, &skins)?), (format!("{file}.import"), import.into_bytes())])
        };
        vec![ForgeFile::set(FOLDER, make)]
    }
}
