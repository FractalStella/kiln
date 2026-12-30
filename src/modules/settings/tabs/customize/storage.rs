//! Settings' "Storage" page (what Kiln keeps on this computer) and "Extra tools" page (C# and Blender).
use crate::ui::dialog::{self, Answer};
use crate::util::text::size_text;
use crate::{
    modules::{Level, notify},
    theme::{self, kit},
};
use eframe::egui::{self, RichText, vec2};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};

#[derive(Clone)]
pub(super) struct Item {
    pub path: PathBuf,
    pub name: String,
    pub bytes: u64,
}
#[derive(Clone)]
pub(super) struct Shelf {
    pub title: &'static str,
    pub about: &'static str,
    pub paths: Vec<PathBuf>,
    pub removable: bool,
    pub bytes: u64,
    pub items: Vec<Item>,
}

#[derive(Default)]
pub(super) struct Storage {
    remove_csharp: bool,
    remove_blender: bool,
    csharp_busy: bool,
    shelves: Vec<Shelf>,
    loading: Option<mpsc::Receiver<Vec<Shelf>>>,
    asked: Option<Item>,
    open: Vec<&'static str>,
}

pub(super) fn size_of(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return 0 };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    std::fs::read_dir(path).map(|d| d.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0)
}

fn open_folder(dir: &Path) {
    if let Err(e) = crate::open_target::open_target(&dir.to_string_lossy()) {
        notify(Level::Error, format!("Could not open {}: {e}", dir.display()));
    }
}

/// What Kiln notes beside the user's pictures and brushes: the look that was picked, the starred brushes. Not theirs to
/// remove here.
const OWN_NOTES: [&str; 2] = ["config.json", "shelf.json"];

fn children(path: &Path) -> Vec<Item> {
    let Ok(dir) = std::fs::read_dir(path) else { return vec![] };
    dir.flatten()
        .filter(|e| !OWN_NOTES.iter().any(|n| e.file_name() == *n))
        .map(|e| {
            let p = e.path();
            Item { name: e.file_name().to_string_lossy().into_owned(), bytes: size_of(&p), path: p }
        })
        .collect()
}

pub(super) fn measure(mut shelf: Shelf) -> Shelf {
    shelf.paths.retain(|p| p.exists());
    shelf.bytes = shelf.paths.iter().map(|p| size_of(p)).sum();
    shelf.items = shelf
        .paths
        .iter()
        .flat_map(|p| {
            if p.is_dir() {
                children(p)
            } else {
                vec![Item {
                    name: p.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                    bytes: size_of(p),
                    path: p.clone(),
                }]
            }
        })
        .collect();
    shelf.items.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.name.cmp(&b.name)));
    shelf
}

/// The room between two parts of the bar of what is used.
const PART_GAP: f32 = 1.0;
const TOTAL_BAR_H: f32 = 8.0;

/// Where each size stands in a bar `width` wide that they fill together: (index, left, right). Parts too thin to see
/// are left out.
pub(super) fn bar_parts(sizes: &[u64], width: f32) -> Vec<(usize, f32, f32)> {
    let total = sizes.iter().sum::<u64>().max(1) as f64;
    let mut before = 0u64;
    let mut out = vec![];
    for (i, size) in sizes.iter().enumerate() {
        let at = |bytes: u64| (bytes as f64 / total) as f32 * width;
        let (left, right) = (at(before), at(before + size));
        before += size;
        if right - left >= 1.0 + PART_GAP {
            out.push((i, left, right - PART_GAP));
        }
    }
    out
}

/// One bar for everything Kiln keeps, a part per kind, named on hover. The parts are facts, so none is orange.
fn total_bar(ui: &mut egui::Ui, shelves: &[Shelf]) {
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), TOTAL_BAR_H), egui::Sense::hover());
    ui.painter().rect_filled(bar, theme::SPACE_XS, theme::BACKGROUND);
    let sizes: Vec<u64> = shelves.iter().map(|s| s.bytes).collect();
    for (n, (i, left, right)) in bar_parts(&sizes, bar.width()).into_iter().enumerate() {
        let part = egui::Rect::from_x_y_ranges(bar.left() + left..=bar.left() + right, bar.y_range());
        let ink = if n % 2 == 0 { theme::TEXT_SECONDARY } else { theme::TEXT_MUTED };
        ui.painter().rect_filled(part, 0.0, ink);
        ui.interact(part, ui.scope_id().with(("used", i)), egui::Sense::hover()).on_hover_text(format!(
            "{}: {}",
            shelves[i].title,
            size_text(shelves[i].bytes)
        ));
    }
}

pub(super) fn shelves(data: &Path) -> Vec<Shelf> {
    let shelf = |title, about, names: &[&str], removable| Shelf {
        title,
        about,
        paths: names.iter().map(|n| data.join(n)).collect(),
        removable,
        bytes: 0,
        items: vec![],
    };
    vec![
        shelf("Asset library", "Parts you saved to reuse in games", &["parts"], true),
        shelf("Brushes", "Brushes you made or brought in", &["brushes"], true),
        shelf("Wallpapers", "Pictures you set as backgrounds", &["wallpaper"], true),
        shelf(
            "Saved poses and rigs",
            "Poses for cutscenes, rigs saved as assets, and figures from the old Pose tab",
            &["pose", "rig_assets"],
            true,
        ),
        shelf("Game jams", "Jam list and banner pictures", &["jams"], false),
        shelf("Converted models", "Models turned into a format the engine reads", &["convert"], true),
        shelf("Game engine", "The downloaded engine that runs your games", &["engine", "kiln", "ffmpeg"], false),
        shelf("Recovery copies", "Unsaved work kept in case of a crash. Kiln clears these itself", &["autosave"], false),
        shelf("Picture previews", "Small previews that are rebuilt when needed", &["thumbs"], true),
    ]
}

impl Storage {
    fn refresh(&mut self, ctx: &egui::Context) {
        let Some(data) = crate::shell::data_dir(cfg!(test)) else { return };
        let (tx, rx) = mpsc::channel();
        let wake = ctx.clone();
        std::thread::spawn(move || {
            let mut list = shelves(&data);
            list.insert(
                0,
                Shelf {
                    title: "Your Kiln folder",
                    about: "Your saved files and projects",
                    paths: vec![crate::workspace::Workspace::load(&data).root()],
                    removable: false,
                    bytes: 0,
                    items: vec![],
                },
            );
            let _ = tx.send(list.into_iter().map(measure).collect());
            wake.request_repaint();
        });
        self.loading = Some(rx);
    }

    fn blender_row(&mut self, ui: &mut egui::Ui) {
        use crate::platform::blender::{self, get};
        let ours = get::installed().is_some();
        let about = "An optional free program, not part of Kiln. USD and Alembic files and normal map baking need it.";
        kit::setting_row(ui, "Blender", about, |ui| {
            ui.horizontal_wrapped(|ui| {
                let status = match blender::ready_version() {
                    Some(version) if ours => format!("{version}, downloaded by Kiln"),
                    Some(version) => format!("{version}, your own copy"),
                    None => "Not set up".to_string(),
                };
                ui.label(RichText::new(status).color(theme::TEXT_MUTED));
                if theme::btn(ui, "Set up Blender…").clicked() {
                    blender::ui::ask("Using Blender features");
                }
                if ours {
                    if theme::btn_any(ui, theme::danger("Remove downloaded Blender…")).clicked() {
                        self.remove_blender = true;
                    }
                }
            });
        });
    }

    fn csharp_row(&mut self, ui: &mut egui::Ui) {
        use crate::csharp::install::{self, Job};
        let Some(data) = crate::shell::data_dir(cfg!(test)) else { return };
        let setup = crate::csharp::Setup::at(&data);
        let job = install::job();
        let working = matches!(job, Job::Working(_));
        if self.csharp_busy && !working {
            self.csharp_busy = false;
            let ctx = ui.ctx().clone();
            self.refresh(&ctx);
        }
        let parts = setup.parts();
        let have = parts.iter().filter(|p| p.1).count();
        if let Some(file) = crate::ui::files::take("csharp_pack") {
            let wake = ui.ctx().clone();
            install::start(setup.clone(), Some(file), move || wake.request_repaint());
            self.csharp_busy = true;
        }
        let about = "An extra download, not part of Kiln: game scripts in real C#, with completion and error checking. About 1 GB. C# games cannot be exported to the web.";
        kit::setting_row(ui, "C# for Forge", about, |ui| {
            ui.horizontal_wrapped(|ui| {
                let status = if setup.ready() {
                    "Installed"
                } else if have > 0 {
                    "Partly installed"
                } else {
                    "Not installed"
                };
                ui.label(RichText::new(status).color(theme::TEXT_MUTED));
                if !install::supported() {
                    return;
                }
                if !setup.ready() && !working {
                    let tip = format!(
                        "The C# engine from Kiln's download page, the .NET SDK ({} MB, from Microsoft) and the C# checker ({} MB, from nuget.org)",
                        install::SDK_MB,
                        install::ROSLYN_MB
                    );
                    if theme::btn(ui, "Download C#").on_hover_text(tip).clicked() {
                        let wake = ui.ctx().clone();
                        install::start(setup.clone(), None, move || wake.request_repaint());
                        self.csharp_busy = true;
                    }
                    if theme::btn(ui, "Install from a file…").on_hover_text("Use a Kiln C# package you already have").clicked() {
                        crate::ui::files::pick("csharp_pack", || crate::ui::files::Dialog::new().add_filter("Kiln C# package", &["gz"]));
                    }
                }
                if have > 0 && !working && theme::btn_any(ui, theme::danger("Remove C#…")).clicked() {
                    self.remove_csharp = true;
                }
            });
        });
        // What is going on stands under the row, across the page.
        if have > 0 && !setup.ready() {
            for (name, there) in parts {
                let state = format!("{name}: {}", if there { "ready" } else { "not yet" });
                ui.label(RichText::new(state).color(if there { theme::TEXT_SECONDARY } else { theme::TEXT_MUTED }));
            }
        }
        match &job {
            Job::Working(step) => {
                ui.add(theme::look::progress(install::fraction()).text(step.clone()));
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
            }
            Job::Failed(why) => {
                ui.add(egui::Label::new(RichText::new(why).color(theme::WARNING)).wrap());
            }
            _ => {}
        }
        if !install::supported() {
            ui.add(egui::Label::new(RichText::new("C# support is made for 64-bit Windows and Linux.").color(theme::TEXT_MUTED)).wrap());
        }
    }

    /// One row for each language server Kiln can download for the code editor.
    fn server_rows(ui: &mut egui::Ui) {
        use crate::lang::servers;
        for (spec, download) in servers::SPECS.iter().filter_map(|s| Some((s, s.download?))) {
            let about = format!("An extra download, not part of Kiln: completion and error checking for {} in Code.", spec.name);
            kit::setting_row(ui, &format!("{} language server", spec.name), &about, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let working = servers::installing(spec);
                    let had = servers::version(spec);
                    let (status, button) = match had {
                        _ if working => ("Downloading…", None),
                        Some(servers::Version::Older) => ("Installed, an older version", Some("Update")),
                        Some(servers::Version::Unknown) => ("Installed, version unknown", Some("Update")),
                        None if servers::find(spec).is_none() => ("Not installed", Some("Download")),
                        _ => ("Installed", None),
                    };
                    ui.label(RichText::new(status).color(theme::TEXT_MUTED));
                    let Some(button) = button else { return };
                    let program = download.binary.trim_end_matches(".exe");
                    let tip = format!("{program} {}, from github.com", download.version);
                    if theme::btn(ui, &format!("{button} {program}")).on_hover_text(tip).clicked() {
                        let wake = ui.ctx().clone();
                        servers::start_install(spec, move |done| {
                            match done {
                                Ok(_) if had.is_some() => {
                                    // The old one may be running.
                                    let done = format!("The {} language server is updated. Code uses it after Kiln restarts", spec.name);
                                    notify(Level::Success, done);
                                }
                                Ok(_) => notify(Level::Success, format!("The {} language server is ready", spec.name)),
                                Err(e) => notify(Level::Error, format!("Could not get the {} language server: {e:#}", spec.name)),
                            }
                            wake.request_repaint();
                        });
                    }
                });
            });
        }
    }

    fn csharp_confirm(&mut self, ctx: &egui::Context) {
        if !self.remove_csharp {
            return;
        }
        let Some(data) = crate::shell::data_dir(cfg!(test)) else { return };
        let what = "The C# engine, the .NET SDK and the checker that Kiln installed are deleted. Your games and scripts stay. C# games will not run until you add C# again.";
        let answer = dialog::confirm(ctx, "Remove C#?", what, "Remove C#");
        if answer == Answer::Main {
            match crate::csharp::install::remove(&crate::csharp::Setup::at(&data)) {
                Ok(()) => notify(Level::Success, "C# was removed"),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
            self.refresh(ctx);
        }
        if !answer.waiting() {
            self.remove_csharp = false;
        }
    }

    fn blender_confirm(&mut self, ctx: &egui::Context) {
        if !self.remove_blender {
            return;
        }
        let what = "The Blender that Kiln downloaded is deleted. A copy you installed yourself stays.";
        let answer = dialog::confirm(ctx, "Remove Blender?", what, "Remove Blender");
        if answer == Answer::Main {
            match crate::platform::blender::get::remove() {
                Ok(()) => notify(Level::Success, "The downloaded Blender was removed"),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
        }
        self.remove_blender = answer.waiting();
    }

    /// The "Extra tools" page: optional programs Kiln can use.
    pub(super) fn tools_ui(&mut self, ui: &mut egui::Ui) {
        self.csharp_row(ui);
        Self::server_rows(ui);
        self.blender_row(ui);
        self.csharp_confirm(ui.ctx());
        self.blender_confirm(ui.ctx());
    }

    pub(super) fn ui(&mut self, ui: &mut egui::Ui) {
        if self.shelves.is_empty() && self.loading.is_none() {
            self.refresh(ui.ctx());
        }
        if let Some(rx) = &self.loading
            && let Ok(list) = rx.try_recv()
        {
            self.shelves = list;
            self.loading = None;
        }
        let total: u64 = self.shelves.iter().map(|s| s.bytes).sum();
        ui.horizontal_wrapped(|ui| {
            let used =
                if self.loading.is_some() { "Counting…".to_string() } else { format!("Kiln uses {} on this computer", size_text(total)) };
            ui.label(RichText::new(used).color(theme::TEXT));
            if self.loading.is_none() && theme::icon_text_button(ui, "refresh", "Count again", false, "Count the sizes again").clicked() {
                let ctx = ui.ctx().clone();
                self.refresh(&ctx);
            }
            // Moved here from Forge's Editor menu (user, 2026-12-21): settings, layouts and caches of every module.
            if theme::btn(ui, "Open the data folder").on_hover_text("Where Kiln keeps its settings, layouts and caches").clicked()
                && let Some(dir) = crate::shell::data_dir(false)
            {
                let _ = std::fs::create_dir_all(&dir);
                open_folder(&dir);
            }
        });
        ui.add_space(theme::SPACE_S);
        total_bar(ui, &self.shelves);
        ui.add_space(theme::SPACE_M);
        for shelf in &self.shelves {
            kit::setting_row(ui, shelf.title, shelf.about, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let size = if shelf.paths.is_empty() { "Nothing yet".to_string() } else { size_text(shelf.bytes) };
                    ui.label(RichText::new(size).color(theme::TEXT_MUTED));
                    let Some(first) = shelf.paths.first() else { return };
                    let open = self.open.contains(&shelf.title);
                    let count = shelf.items.len();
                    let list =
                        if open { "Hide list".to_string() } else { format!("Show {count} item{}", if count == 1 { "" } else { "s" }) };
                    if count > 0 && theme::btn_any(ui, list).clicked() {
                        if open {
                            self.open.retain(|t| *t != shelf.title);
                        } else {
                            self.open.push(shelf.title);
                        }
                    }
                    if theme::btn(ui, "Open folder").on_hover_text(first.display().to_string()).clicked() {
                        let at = if first.is_dir() { first.clone() } else { first.parent().map(Path::to_path_buf).unwrap_or_default() };
                        open_folder(&at);
                    }
                });
            });
            if self.open.contains(&shelf.title) {
                for item in shelf.items.iter().take(200) {
                    ui.horizontal(|ui| {
                        ui.add_space(theme::size::ICON);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if shelf.removable && theme::small(ui, theme::danger("Remove…")).clicked() {
                                self.asked = Some(item.clone());
                            }
                            ui.label(RichText::new(size_text(item.bytes)).color(theme::TEXT_MUTED));
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.add(egui::Label::new(RichText::new(&item.name).color(theme::TEXT_SECONDARY)).truncate());
                            });
                        });
                    });
                }
            }
        }
        if let Some(item) = self.asked.clone() {
            let title = format!("Remove {}?", item.name);
            let what = format!("{} is deleted from this computer. This cannot be undone.", size_text(item.bytes));
            let answer = dialog::confirm(ui.ctx(), &title, what, "Remove");
            if answer == Answer::Main {
                let result = if item.path.is_dir() { std::fs::remove_dir_all(&item.path) } else { std::fs::remove_file(&item.path) };
                match result {
                    Ok(()) => notify(Level::Success, format!("Removed {}", item.name)),
                    Err(e) => notify(Level::Error, format!("Could not remove {}: {e}", item.name)),
                }
                self.asked = None;
                let ctx = ui.ctx().clone();
                self.refresh(&ctx);
            }
            if answer == Answer::Cancel {
                self.asked = None;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/settings/tabs/customize/storage/tests.rs"]
mod tests;
