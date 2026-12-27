//! The Release panel: your game's own release in three steps. Build it, put it online, tell people.
use super::*;
use crate::ui::menu;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Step {
    Build,
    Online,
    Tell,
}

/// Somewhere a build can go. Each is a card, shown once it was added or filled in.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Place {
    Itch,
    Steam,
    Zip,
}

const PLACES: [Place; 3] = [Place::Itch, Place::Steam, Place::Zip];

impl Place {
    /// Its name in the saved settings.
    fn id(self) -> &'static str {
        match self {
            Place::Itch => "itch",
            Place::Steam => "steam",
            Place::Zip => "zip",
        }
    }
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Place::Itch => ("itch.io", "Upload builds to your game's page on itch.io"),
            Place::Steam => ("Steam", "Upload builds to Steam"),
            Place::Zip => ("Zip file", "For shops where you upload a file yourself (DLsite, Fanza, Patreon)"),
        }
    }
    fn filled(self, pc: &accounts::ProjCfg) -> bool {
        match self {
            Place::Itch => !pc.itch.is_empty(),
            Place::Steam => !pc.steam_app.is_empty() || pc.steam_depots.values().any(|id| !id.is_empty()),
            Place::Zip => false,
        }
    }
    fn on(self, pc: &accounts::ProjCfg) -> bool {
        self.filled(pc) || pc.places.iter().any(|p| p == self.id())
    }
}

/// A labelled field with an example in it.
fn field(ui: &mut egui::Ui, label: &str, text: &mut String, example: &str, width: f32) -> egui::Response {
    ui.label(label);
    ui.add(theme::kit::TextEdit::singleline(text).hint_text(example).desired_width(width))
}

const NOTHING_BUILT: &str = "Nothing to send yet. Start with step 1.";

impl Projects {
    pub(super) fn release_panel(&mut self, ui: &mut egui::Ui, p: &Project) {
        // Forge writes the presets too.
        let written = std::fs::metadata(p.path.join("export_presets.cfg")).and_then(|m| m.modified()).ok();
        if self.release_read != Some(written) {
            self.release_read = Some(written);
            self.presets = folder::godot_presets(&p.path);
        }
        let steps = [
            (Step::Build, "1. Build", "Make the files that players run"),
            (Step::Online, "2. Put it online", "Upload a build to the places you publish on"),
            (Step::Tell, "3. Tell people", "What is new since the last version"),
        ];
        theme::segmented(ui, &mut self.step, &steps);
        ui.add_space(size::GAP_S);
        let mut pc = self.pcfg(&p.path);
        let before = serde_json::to_string(&pc).unwrap_or_default();
        egui::ScrollArea::vertical().id_salt(("release", self.step as u8)).auto_shrink([false, false]).show(ui, |ui| match self.step {
            Step::Build => self.build_step(ui, p, &pc),
            Step::Online => self.online_step(ui, &mut pc),
            Step::Tell => self.tell_step(ui, p),
        });
        if serde_json::to_string(&pc).unwrap_or_default() != before {
            self.cfg.projects.insert(Self::key(&p.path), pc);
            accounts::save(&self.cfg);
        }
    }

    fn build_step(&mut self, ui: &mut egui::Ui, p: &Project, pc: &accounts::ProjCfg) {
        let in_forge = crate::project::godot::is_game(&p.path);
        if self.presets.is_empty() {
            let say = if in_forge {
                "Add one per platform in Forge, under Export."
            } else {
                "Import this game into a Kiln project in Forge first."
            };
            theme::empty_note(ui, "export", "No export presets yet", say);
        }
        let busy = self.commit.busy();
        for (i, preset) in self.presets.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&preset.name).color(theme::TEXT));
                ui.label(egui::RichText::new(&preset.platform).color(theme::TEXT_MUTED));
                theme::enabled_group(ui, !busy, commit::BUSY, |ui| {
                    if theme::quiet_button(ui, "Build", "Build the game with this export preset").clicked() {
                        self.acts.push(Act::Build(i));
                    }
                });
                if let Some(built) = release::last_build(pc, preset) {
                    ui.label(egui::RichText::new(built.to_string_lossy()).color(theme::TEXT_MUTED).size(theme::text::SMALL));
                }
            });
        }
        if !in_forge && self.presets.is_empty() {
            ui.vertical_centered(|ui| {
                if theme::btn(ui, "Open Forge").on_hover_text("Make a game or bring one in, to have something to release").clicked() {
                    crate::modules::request_tab("engine");
                }
            });
        }
        if in_forge && theme::btn(ui, "Open in Forge").on_hover_text("The export presets are under Export").clicked() {
            // Not `Act::Open`: that may be the editor chosen for the project.
            crate::modules::request_open_file(&crate::project::godot::settings_file(&p.path));
        }
    }

    fn online_step(&mut self, ui: &mut egui::Ui, pc: &mut accounts::ProjCfg) {
        for place in PLACES.into_iter().filter(|p| p.on(pc)).collect::<Vec<_>>() {
            let (name, tip) = place.words();
            theme::kit::section_card(ui, name, tip, "export", |ui| {
                match place {
                    Place::Itch => self.itch_card(ui, pc),
                    Place::Steam => self.steam_card(ui, pc),
                    Place::Zip => self.each_build(ui, pc, None, &[("Make a zip", "Package the last build as a .zip", Act::Zip)]),
                }
                if !place.filled(pc) && theme::quiet_button(ui, "Remove", "Take this place off the page").clicked() {
                    pc.places.retain(|p| p != place.id());
                }
            });
        }
        let left: Vec<Place> = PLACES.into_iter().filter(|p| !p.on(pc)).collect();
        if left.is_empty() {
            return;
        }
        let button = theme::btn_icon(ui, "plus", "Add a place");
        menu::of(&button).show(|ui| {
            for place in left {
                let (name, tip) = place.words();
                if menu::item(ui, "export", name).on_hover_text(tip).clicked() {
                    pc.places.push(place.id().to_string());
                    ui.close();
                }
            }
        });
    }

    /// A row for each export preset with these buttons (name, tip, what it does), off until that one was built and nothing
    /// is `missing` on the card.
    fn each_build(&mut self, ui: &mut egui::Ui, pc: &accounts::ProjCfg, missing: Option<&str>, buttons: &[(&str, &str, fn(usize) -> Act)]) {
        if self.presets.is_empty() {
            ui.label(egui::RichText::new(NOTHING_BUILT).color(theme::TEXT_MUTED));
        }
        let busy = self.commit.busy();
        for (i, preset) in self.presets.iter().enumerate() {
            let built = release::last_build(pc, preset).is_some();
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(&preset.name).color(theme::TEXT));
                let why = match missing {
                    _ if busy => Some(commit::BUSY),
                    _ if !built => Some("Build it first"),
                    missing => missing,
                };
                theme::enabled_group(ui, why.is_none(), why.unwrap_or_default(), |ui| {
                    for (label, tip, act) in buttons {
                        if theme::quiet_button(ui, label, tip).clicked() {
                            self.acts.push(act(i));
                        }
                    }
                });
            });
        }
    }

    fn itch_card(&mut self, ui: &mut egui::Ui, pc: &mut accounts::ProjCfg) {
        ui.horizontal_wrapped(|ui| {
            field(ui, "Your page", &mut pc.itch, "your-name/your-game", 200.0);
            if theme::quiet_button(ui, "Set itch.io API key…", "The key Kiln uploads with, kept on this computer only").clicked() {
                self.acts.push(Act::Key);
            }
        });
        let missing = (!pc.itch.contains('/')).then_some("Fill in your page first, like your-name/your-game");
        self.each_build(ui, pc, missing, &[("Push to itch.io", "Upload the last build", Act::Itch)]);
        let note = "The first upload also downloads butler, itch.io's own upload program";
        ui.label(egui::RichText::new(note).color(theme::TEXT_MUTED).size(theme::text::SMALL));
    }

    fn steam_card(&mut self, ui: &mut egui::Ui, pc: &mut accounts::ProjCfg) {
        ui.horizontal_wrapped(|ui| {
            field(ui, "App id", &mut pc.steam_app, "1234560", 90.0);
            field(ui, "Account", &mut self.steam_user, "your build account", 140.0);
        });
        if let [only] = self.presets.as_slice()
            && !pc.steam_depot.is_empty()
        {
            // With more presets nobody can say whose it was.
            let old = std::mem::take(&mut pc.steam_depot);
            pc.steam_depots.entry(release::slug(&only.name)).or_insert(old);
        }
        // Steam numbers the depots of a game after its app id.
        let app: u64 = pc.steam_app.trim().parse().unwrap_or(1234560);
        egui::Grid::new("steam_depots").num_columns(3).show(ui, |ui| {
            for (i, preset) in self.presets.iter().enumerate() {
                ui.label(egui::RichText::new(&preset.name).color(theme::TEXT));
                let mut depot = release::steam_depot(pc, preset).to_string();
                ui.horizontal(|ui| {
                    if field(ui, "Depot id", &mut depot, &app.saturating_add(i as u64 + 1).to_string(), 90.0).changed() {
                        pc.steam_depots.insert(release::slug(&preset.name), depot.clone());
                        pc.steam_depot.clear();
                    }
                });
                let state = match (depot.trim().is_empty(), release::last_build(pc, preset).is_some()) {
                    (true, _) => "Not sent",
                    (_, false) => "Not built yet",
                    _ => "",
                };
                ui.label(egui::RichText::new(state).color(theme::TEXT_MUTED).size(theme::text::SMALL));
                ui.end_row();
            }
        });
        if self.presets.is_empty() {
            ui.label(egui::RichText::new(NOTHING_BUILT).color(theme::TEXT_MUTED));
            return;
        }
        let why = match release::steam_builds(pc, &self.presets) {
            _ if self.job.is_some() || self.commit.busy() => Some(commit::BUSY.to_string()),
            Err(missing) => Some(missing.to_string()),
            Ok(_) => None,
        };
        let files = "Make the files Steam reads for the last builds (.vdf), without uploading";
        let upload = "Sends every preset that has a depot id, as one build. Needs Valve's steamcmd, installed or from ☰ > Project setup";
        theme::enabled_group(ui, why.is_none(), why.as_deref().unwrap_or_default(), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (label, tip, act) in [("Write build files", files, Act::SteamPrep), ("Upload to Steam", upload, Act::SteamUp)] {
                    if theme::quiet_button(ui, label, tip).clicked() {
                        self.acts.push(act);
                    }
                }
            });
        });
    }

    fn tell_step(&mut self, ui: &mut egui::Ui, p: &Project) {
        let (since, changes) = &self.repo.changelog;
        theme::section(ui, &format!("Changes since {}", if since.is_empty() { "the start" } else { since }));
        for line in changes.iter().take(20) {
            ui.label(egui::RichText::new(line).color(theme::TEXT_SECONDARY));
        }
        let loading = changes.is_empty() && self.reading.is_some();
        if loading {
            ui.label(egui::RichText::new("Loading…").color(theme::TEXT_MUTED));
        } else if changes.is_empty() {
            theme::empty_note(ui, "empty", "No commits yet", "Tick files in Changes and commit them.");
        }
        let text = changes.join("\n");
        theme::enabled_group(ui, !loading, "The history is still being read", |ui| {
            ui.horizontal_wrapped(|ui| {
                if theme::quiet_button(ui, "Copy changelog", "").clicked() {
                    self.acts.push(Act::Copy(format!("{} {}\n\n{text}", p.name(), self.repo.version)));
                }
                if theme::quiet_button(ui, "Copy Patreon post", "A ready post: version, changes, download line").clicked() {
                    self.acts.push(Act::Copy(format!(
                        "{} {} is out!\n\nWhat's new:\n{text}\n\nDownload: (add your link)",
                        p.name(),
                        self.repo.version
                    )));
                }
            });
        });
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/release_ui/tests.rs"]
mod tests;
