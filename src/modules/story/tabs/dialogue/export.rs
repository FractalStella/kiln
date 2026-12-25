//! The Export card of Story and the files it writes.
use super::*;
use crate::ui::export_card::{self, ExportCard, Format};

/// What the Export card can write.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum StoryFile {
    Folder,
    Zip,
    Json,
    Ink,
}

/// What the Export card was set to last.
pub(super) struct ExportPick {
    file: StoryFile,
    name: String,
}
impl Default for ExportPick {
    fn default() -> Self {
        ExportPick { file: StoryFile::Folder, name: "story".into() }
    }
}

impl DialogueTab {
    pub(super) fn files(&self, name: &str) -> anyhow::Result<Vec<(String, Vec<u8>)>> {
        addon::build_files(&self.d, name, &|t| self.images.png(t))
    }
    fn files_or_say(&self, name: &str) -> Option<Vec<(String, Vec<u8>)>> {
        self.files(name).map_err(|e| notify(Level::Error, e.to_string())).ok()
    }
    pub(super) fn json_doc(&self) -> serde_json::Value {
        let used: HashSet<u32> = self.d.characters.iter().flat_map(|c| c.portraits.iter()).filter_map(|p| p.tex).collect();
        let imgs: Vec<_> = self
            .images
            .list
            .iter()
            .filter(|i| used.contains(&i.id))
            .filter_map(|i| Some(serde_json::json!({"id": i.id, "name": i.name, "png": b64(&self.images.png(i.id)?)})))
            .collect();
        serde_json::json!({"kiln": model::GRAPHS_KIND, "format": 1, "dialogue": self.d, "images": imgs})
    }

    /// Export at the right end of the top bar (`Tab::bar_end`): the story for a game, or as a file of its own.
    pub(super) fn export_card(&mut self, ui: &mut egui::Ui) {
        let card = ExportCard::new("dialogue", "Your story for a game, or as a file").nothing_when(self.gi().is_none(), NO_GRAPH);
        let mut what = StoryFile::Folder;
        let pressed = card.show(ui, |ui, end| {
            let nodes: usize = self.d.graphs.iter().map(|g| g.nodes.len()).sum();
            let (graphs, people) = (self.d.graphs.len(), self.d.characters.len());
            let counts = pl(format!("{graphs} conversation(s), {nodes} node(s), {people} character(s)"));
            export_card::name_row(ui, &mut self.export.name, "story").on_hover_text(counts);
            let list = [
                Format::new(
                    StoryFile::Folder,
                    "Game files",
                    "The story, its portraits and the Kiln Dialogue addon that plays it, in your game's folder",
                ),
                Format::new(StoryFile::Zip, "Game files as a .zip", "The same files in one archive"),
                Format::new(StoryFile::Json, "JSON", "Kiln's own format with every conversation, for other tools or a backup"),
                Format::new(StoryFile::Ink, "Ink script (.ink)", "One knot for each conversation, for Inky and the ink players"),
            ];
            what = export_card::formats(ui, &mut self.export.file, &list);
            if what == StoryFile::Folder {
                end.place("Your game's folder, picked next");
            }
            end.main(match what {
                StoryFile::Folder => "Export game files…",
                StoryFile::Zip => "Export .zip…",
                StoryFile::Json => "Export .json…",
                StoryFile::Ink => "Export .ink…",
            });
        });
        if pressed {
            self.export_as(what);
        }
    }

    pub(super) fn export_as(&mut self, what: StoryFile) {
        use crate::ui::files::{self, Dialog};
        let name = addon::slug(&self.export.name);
        let named = |ext: &str| format!("{name}.{ext}");
        match what {
            StoryFile::Folder => {
                let Some(written) = self.files_or_say(&name) else { return };
                let game = crate::workspace::current_folder().and_then(|f| crate::workspace::games_in(&f).into_iter().next());
                files::save_into(
                    move || {
                        let d = Dialog::new().set_title("The game folder");
                        match game {
                            Some(g) => d.set_directory(g),
                            None => d,
                        }
                    },
                    move |dir| {
                        let wrote = pl(format!("Wrote {} file(s) into {}", written.len(), dir.display()));
                        addon::write_dir(dir, &written).map(|_| wrote).map_err(|e| anyhow::anyhow!("Export failed: {e}"))
                    },
                );
            }
            StoryFile::Zip => {
                let Some(written) = self.files_or_say(&name) else { return };
                let file = format!("{name}_dialogue.zip");
                files::save(
                    move || Dialog::new().add_filter("zip", &["zip"]).set_file_name(file),
                    move |p| {
                        let wrote = pl(format!("Wrote {} file(s) to {}", written.len(), p.display()));
                        addon::write_zip(p, &written).map(|_| wrote).map_err(|e| anyhow::anyhow!("Zip failed: {e}"))
                    },
                );
            }
            StoryFile::Json => {
                let (bytes, file) = (serde_json::to_vec_pretty(&self.json_doc()).unwrap_or_default(), named("json"));
                files::save_bytes(move || Dialog::new().add_filter("Kiln dialogue", &["json"]).set_file_name(file), bytes);
            }
            StoryFile::Ink => {
                let (bytes, file) = (ink::to_ink(&self.d, &name, "").into_bytes(), named("ink"));
                files::save_bytes(move || Dialog::new().add_filter("Ink script", &["ink"]).set_file_name(file), bytes);
            }
        }
    }
}
