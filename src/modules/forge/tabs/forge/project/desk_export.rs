use super::*;
use anyhow::Context as _;
use eframe::egui::RichText;
use std::sync::mpsc;

pub const TARGETS: [(&str, &str, &str); 3] = [
    ("Windows Desktop", "Windows", "A .exe your players double-click"),
    ("Linux", "Linux", "For Linux and the Steam Deck"),
    ("Web", "Web", "A page to put online"),
];

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Stage(String),
    Progress(f32),
    Log(String),
    Done(PathBuf),
    /// The folder of a finished web export, for the test server in the web page options.
    Web(PathBuf),
    Failed(String),
}

#[derive(Default)]
pub struct DeskUi {
    pub picked: Vec<&'static str>,
    pub chosen: bool,
    job: Option<mpsc::Receiver<Msg>>,
    pub stage: String,
    pub progress: Option<f32>,
    pub log: Vec<String>,
    pub made: Vec<PathBuf>,
    pub web_out: Option<PathBuf>,
    pub error: Option<String>,
    pub start_asked: bool,
}

impl DeskUi {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn take(&mut self, msg: Msg) {
        match msg {
            Msg::Stage(s) => {
                self.log.push(s.clone());
                self.stage = s;
                self.progress = None;
            }
            Msg::Progress(p) => self.progress = Some(p.clamp(0.0, 1.0)),
            Msg::Log(l) => {
                self.log.push(l);
                if self.log.len() > 400 {
                    self.log.remove(0);
                }
            }
            Msg::Done(path) => self.made.push(path),
            Msg::Web(path) => {
                self.made.push(path.clone());
                self.web_out = Some(path);
            }
            Msg::Failed(e) => self.error = Some(e),
        }
    }
    fn poll(&mut self) {
        let Some(rx) = &self.job else { return };
        let mut got = vec![];
        let ended = loop {
            match rx.try_recv() {
                Ok(m) => got.push(m),
                Err(mpsc::TryRecvError::Empty) => break false,
                Err(_) => break true,
            }
        };
        for m in got {
            self.take(m);
        }
        if ended {
            self.job = None;
            self.progress = None;
        }
    }
    pub fn start(&mut self, project: &Path, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.log.clear();
        self.made.clear();
        self.error = None;
        self.stage = "Getting ready".into();
        let (project, targets, ctx) = (project.to_path_buf(), self.picked.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _working = crate::modules::working("Exporting");
            let tell = |m: Msg| {
                let _ = tx.send(m);
                ctx.request_repaint();
            };
            if let Err(e) = run(&project, &targets, &tell) {
                tell(Msg::Failed(format!("{e:#}")));
            }
        });
    }
}

fn run(project: &Path, targets: &[&str], tell: &(dyn Fn(Msg) + Sync)) -> anyhow::Result<()> {
    for platform in targets {
        crate::csharp::check_export(project, platform, false)?;
    }
    let (version, _) = super::export::templates_ready();
    if !crate::csharp::is_csharp_project(project) {
        let Some(version) = version else {
            return Err(anyhow::anyhow!("Kiln's own engine program was not found. Reinstall Kiln"));
        };
        let mut packs: Vec<_> = targets.iter().map(|t| super::export::Pack::for_platform(t)).collect();
        packs.dedup();
        for pack in packs {
            if super::export::has_pack(&version, pack) {
                continue;
            }
            tell(Msg::Stage(format!("Downloading Kiln's {} export templates (only the first time)", pack.what())));
            let stage = |l: String| tell(Msg::Stage(l));
            let progress = |p: f32| tell(Msg::Progress(p));
            super::export::install_pack(pack, &stage, &progress)?;
        }
    }
    let mut made = vec![];
    for platform in targets {
        tell(Msg::Stage(format!("Building for {}", TARGETS.iter().find(|t| t.0 == *platform).map_or(*platform, |t| t.1))));
        if *platform == "Web" {
            let out = super::web::build_web(project, &|l| tell(Msg::Log(l)))?;
            made.push(out.display().to_string());
            tell(Msg::Web(out));
            continue;
        }
        let find = || crate::modules::git::tabs::projects::core::godot_presets(project).into_iter().find(|p| p.platform == *platform);
        let preset = match find() {
            Some(p) => p,
            None => {
                super::export::add_preset(project, platform)?;
                find().with_context(|| format!("Could not set up the {platform} export"))?
            }
        };
        let out = super::export::build(project, &preset, &serde_json::json!({}), &|l| tell(Msg::Log(l)))?;
        made.push(out.display().to_string());
        tell(Msg::Done(out));
    }
    // Forge home counts changed files from the last recorded export.
    super::hub::record_build(project, serde_json::json!({"profile": "Export", "artifacts": made}))?;
    tell(Msg::Stage("Finished".into()));
    Ok(())
}

pub fn ui(ui: &mut egui::Ui, st: &mut DeskUi, project: &Path, ctx: &egui::Context) {
    use crate::theme::Tone;
    use crate::theme::kit::Tile;
    if !st.chosen {
        st.chosen = true;
        st.picked = vec![if cfg!(windows) { "Windows Desktop" } else { "Linux" }];
    }
    st.poll();
    let sharp = crate::csharp::is_csharp_project(project);
    // A C# game has no web export.
    let targets = if sharp { &TARGETS[..2] } else { &TARGETS[..] };
    if sharp {
        st.picked.retain(|p| *p != "Web");
    }
    crate::theme::kit::section_card(ui, "Export", "Builds a release version into the project's builds folder", "export", |ui| {
        crate::theme::enabled_group(ui, !st.busy(), "An export is running", |ui| {
            let items: Vec<Tile> = targets
                .iter()
                .map(|t| Tile {
                    title: t.1,
                    about: t.2,
                    icon: if st.picked.contains(&t.0) { "check" } else { "export" },
                    ink: if st.picked.contains(&t.0) { theme::ACCENT } else { theme::INFO },
                    tip: "Click to include it in the build, or leave it out",
                })
                .collect();
            if let Some(i) = crate::theme::kit::tiles(ui, 240.0, &items, None) {
                let id = targets[i].0;
                if let Some(at) = st.picked.iter().position(|p| *p == id) {
                    st.picked.remove(at);
                } else {
                    st.picked.push(id);
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            crate::theme::enabled_group(ui, !st.busy() && !st.picked.is_empty(), "Pick a target, and wait for any running export", |ui| {
                if theme::primary_button(ui, "export", "Export the game", "Builds what is picked above").clicked() {
                    st.start_asked = true;
                }
            });
            if sharp {
                crate::theme::kit::chip(ui, "C# game: Windows and Linux only", Tone::Gold);
            }
        });
        if st.busy() {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.add(egui::Label::new(RichText::new(&st.stage).color(theme::TEXT)).wrap());
            });
            match st.progress {
                Some(p) => {
                    ui.add(crate::theme::look::progress(p).desired_width(ui.available_width()).text(format!("{:.0}%", p * 100.0)));
                }
                None => {
                    ui.add(crate::theme::look::progress(1.0).desired_width(ui.available_width()).animate(true));
                }
            }
            ui.label(RichText::new("You can keep working while this runs.").small().color(theme::TEXT_MUTED));
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(e) = &st.error {
            crate::theme::note(ui, Tone::Gold, &format!("The export stopped: {e}"));
        }
        for out in st.made.clone() {
            ui.horizontal_wrapped(|ui| {
                theme::icon_mark(ui, "check", theme::SUCCESS);
                ui.label(RichText::new("Ready").color(theme::SUCCESS));
                ui.add(
                    egui::Label::new(
                        RichText::new(out.display().to_string()).monospace().size(crate::theme::text::SMALL).color(theme::TEXT_SECONDARY),
                    )
                    .truncate(),
                );
                if crate::theme::btn(ui, "Open the folder").clicked() {
                    super::panels::open_path(&out);
                }
            });
        }
        if !st.log.is_empty() {
            crate::theme::kit::Fold::new("Details").show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("desk_export_log").max_height(150.0).stick_to_bottom(true).show(ui, |ui| {
                    for l in &st.log {
                        ui.label(RichText::new(l).monospace().size(crate::theme::text::SMALL).color(theme::TEXT_SECONDARY));
                    }
                });
            });
        }
    });
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/desk_export/tests.rs"]
mod tests;
