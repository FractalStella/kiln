use crate::{
    tabs::{Level, fd, notify},
    theme,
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
    csharp_busy: bool,
    erase_examples: bool,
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

pub(super) fn human(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.0} KB", b / 1e3)
    } else {
        format!("{bytes} bytes")
    }
}

fn children(path: &Path) -> Vec<Item> {
    let Ok(dir) = std::fs::read_dir(path) else { return vec![] };
    dir.flatten()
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
        shelf("Pose figures and rigs", "Figures you imported and rigs saved as assets", &["pose", "rig_assets"], true),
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
            if let Some(home) = std::env::var_os("HOME") {
                list.insert(
                    0,
                    Shelf {
                        title: "Your Kiln folder",
                        about: "Documents/Kiln: your saved files and projects",
                        paths: vec![PathBuf::from(home).join("Documents/Kiln")],
                        removable: false,
                        bytes: 0,
                        items: vec![],
                    },
                );
            }
            let _ = tx.send(list.into_iter().map(measure).collect());
            wake.request_repaint();
        });
        self.loading = Some(rx);
    }

    fn examples_card(&mut self, ui: &mut egui::Ui) {
        let Some(data) = crate::shell::data_dir(cfg!(test)) else { return };
        let dir = crate::examples::dir(&data);
        let have = crate::examples::present_cached(&dir).len();
        let all = crate::examples::ALL.len();
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width().min(760.0));
            ui.horizontal(|ui| {
                ui.label(RichText::new("Example files").strong().color(theme::BONE));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(if have == 0 { "none on this computer".to_string() } else { format!("{have} of {all}") })
                            .color(theme::EMBER_HI),
                    );
                });
            });
            ui.add(egui::Label::new(RichText::new("One per module, in Documents/Kiln/Examples.").small().color(theme::BONE3)).wrap());
            ui.horizontal_wrapped(|ui| {
                if have > 0 && crate::theme::btn_any(ui, crate::theme::danger("Erase all examples…")).clicked() {
                    self.erase_examples = true;
                }
                if have < all && crate::theme::btn(ui, "Put the examples back").clicked() {
                    match crate::examples::write_all(&dir) {
                        Ok(n) => {
                            notify(Level::Success, format!("Added {n} example files"));
                            let ctx = ui.ctx().clone();
                            self.refresh(&ctx);
                        }
                        Err(e) => notify(Level::Error, e),
                    }
                }
            });
        });
        ui.add_space(6.0);
    }

    fn examples_confirm(&mut self, ctx: &egui::Context) {
        if !self.erase_examples {
            return;
        }
        let Some(data) = crate::shell::data_dir(cfg!(test)) else { return };
        let (mut go, mut close) = (false, false);
        let window = egui::Modal::new(egui::Id::new("storage_erase_examples")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading("Erase all examples?");
            ui.add(egui::Label::new("Deletes the unchanged examples. Ones you edited stay, and you can restore them here.").wrap());
            ui.horizontal(|ui| {
                if crate::theme::btn_any(ui, RichText::new("Erase them").color(theme::DANGER)).clicked() {
                    go = true;
                }
                if crate::theme::btn(ui, "Keep them").clicked() {
                    close = true;
                }
            });
        });
        if go {
            let gone = crate::examples::erase_all(&crate::examples::dir(&data));
            let kept =
                if gone.kept.is_empty() { String::new() } else { format!(". Kept because you changed them: {}", gone.kept.join(", ")) };
            notify(Level::Success, format!("Erased {} example files ({}){kept}", gone.files, human(gone.bytes)));
            self.refresh(ctx);
        }
        if go || close || window.should_close() {
            self.erase_examples = false;
        }
    }

    fn blender_card(&mut self, ui: &mut egui::Ui) {
        use crate::blender::{self, get};
        let ours = get::installed().is_some();
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Blender").strong().color(theme::BONE));
            let about = "An optional free program, not part of Kiln. USD and Alembic files, .blend figures and normal map baking need it.";
            ui.add(egui::Label::new(RichText::new(about).color(theme::BONE2)).wrap());
            match blender::ready_version() {
                Some(version) if ours => ui.label(format!("{version}, downloaded by Kiln")),
                Some(version) => ui.label(format!("{version}, your own copy")),
                None => ui.label(RichText::new("Not set up").color(theme::BONE3)),
            };
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, "Set up Blender…").clicked() {
                    blender::ui::ask("Using Blender features");
                }
                if ours {
                    let armed = ui.data(|d| d.get_temp::<bool>(ui.id().with("remove_blender"))).unwrap_or(false);
                    let label = if armed { "Click again to remove" } else { "Remove downloaded Blender…" };
                    if crate::theme::btn_any(ui, RichText::new(label).color(theme::DANGER)).clicked() {
                        ui.data_mut(|d| d.insert_temp(ui.id().with("remove_blender"), !armed));
                        if armed {
                            match get::remove() {
                                Ok(()) => notify(Level::Success, "The downloaded Blender was removed"),
                                Err(e) => notify(Level::Warn, e),
                            }
                        }
                    }
                }
            });
        });
    }

    fn csharp_card(&mut self, ui: &mut egui::Ui) {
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
        if let Some(file) = fd::take("csharp_pack") {
            let wake = ui.ctx().clone();
            install::start(setup.clone(), Some(file), move || wake.request_repaint());
            self.csharp_busy = true;
        }
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width().min(760.0));
            ui.horizontal(|ui| {
                ui.label(RichText::new("C# for Forge").strong().color(theme::BONE));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.label(RichText::new(if setup.ready() { "installed" } else if have > 0 { "partly installed" } else { "not installed" }).color(theme::EMBER_HI)); });
            });
            ui.add(egui::Label::new(RichText::new("An extra download, not part of Kiln: write game scripts in real C# with Unity-style completion and error checking. It takes about 1 GB. C# games cannot be exported to the web.").small().color(theme::BONE3)).wrap());
            if have > 0 && !setup.ready() { for (name, there) in parts { ui.label(RichText::new(format!("{}  {name}", if there { "✓" } else { "·" })).small().color(if there { theme::BONE2 } else { theme::BONE3 })); } }
            match &job {
                Job::Working(step) => { ui.add(egui::ProgressBar::new(install::fraction()).text(step.clone())); ui.ctx().request_repaint_after(std::time::Duration::from_millis(200)); }
                Job::Failed(why) => { ui.add(egui::Label::new(RichText::new(why).color(theme::WARN)).wrap()); }
                _ => {}
            }
            if !install::supported() { ui.add(egui::Label::new(RichText::new("C# support is made for 64-bit Windows and Linux.").color(theme::BONE3)).wrap()); return; }
            ui.horizontal_wrapped(|ui| {
                if !setup.ready() && !working {
                    if crate::theme::btn(ui, "Download C#").on_hover_text(format!("The C# engine from Kiln's download page, the .NET SDK ({} MB, from Microsoft) and the C# checker ({} MB, from nuget.org)", install::SDK_MB, install::ROSLYN_MB)).clicked() { let wake = ui.ctx().clone(); install::start(setup.clone(), None, move || wake.request_repaint()); self.csharp_busy = true; }
                    if crate::theme::btn(ui, "Install from a file…").on_hover_text("Use a Kiln C# package you already have").clicked() { fd::pick("csharp_pack", || crate::tabs::fd::Dialog::new().add_filter("Kiln C# package", &["gz"])); }
                }
                if have > 0 && !working && crate::theme::btn_any(ui, eframe::egui::RichText::new("Remove C#…").color(crate::theme::DANGER)).clicked() { self.remove_csharp = true; }
            });
        });
        ui.add_space(6.0);
    }

    fn csharp_confirm(&mut self, ctx: &egui::Context) {
        if !self.remove_csharp {
            return;
        }
        let Some(data) = crate::shell::data_dir(cfg!(test)) else { return };
        let (mut go, mut close) = (false, false);
        let window = egui::Modal::new(egui::Id::new("storage_remove_csharp")).show(ctx, |ui| {
            ui.set_width(420.0); ui.heading("Remove C#?");
            ui.add(egui::Label::new("The C# engine, the .NET SDK and the checker that Kiln installed are deleted. Your games and scripts stay. C# games will not run until you add C# again.").wrap());
            ui.horizontal(|ui| { if crate::theme::btn_any(ui, RichText::new("Remove").color(theme::DANGER)).clicked() { go = true; } if crate::theme::btn(ui, "Keep").clicked() { close = true; } });
        });
        if go {
            match crate::csharp::install::remove(&crate::csharp::Setup::at(&data)) {
                Ok(()) => notify(Level::Success, "C# was removed"),
                Err(e) => notify(Level::Error, e),
            }
            self.refresh(ctx);
        }
        if go || close || window.should_close() {
            self.remove_csharp = false;
        }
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
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let total: u64 = self.shelves.iter().map(|s| s.bytes).sum();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if self.loading.is_some() {
                        "Measuring…".to_string()
                    } else {
                        format!("Kiln uses {} on this computer", human(total))
                    })
                    .size(16.0)
                    .color(theme::BONE),
                );
                if self.loading.is_none() && crate::theme::btn(ui, "Measure again").clicked() {
                    let ctx = ui.ctx().clone();
                    self.refresh(&ctx);
                }
            });
            ui.add_space(8.0);
            self.examples_card(ui);
            self.csharp_card(ui);
            self.blender_card(ui);
            for shelf in &self.shelves {
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width().min(760.0));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(shelf.title).strong().color(theme::BONE));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(if shelf.paths.is_empty() { "nothing yet".to_string() } else { human(shelf.bytes) })
                                    .color(theme::EMBER_HI),
                            );
                        });
                    });
                    ui.add(egui::Label::new(RichText::new(shelf.about).small().color(theme::BONE3)).wrap());
                    if shelf.bytes > 0 {
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), egui::Sense::hover());
                        ui.painter().rect_filled(r, 2.0, theme::INK0);
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(r.min, vec2((r.width() * shelf.bytes as f32 / total.max(1) as f32).max(2.0), 4.0)),
                            2.0,
                            theme::EMBER,
                        );
                    }
                    if let Some(first) = shelf.paths.first() {
                        ui.horizontal(|ui| {
                            let open = self.open.contains(&shelf.title);
                            if !shelf.items.is_empty()
                                && ui
                                    .button(if open {
                                        "Hide list".to_string()
                                    } else {
                                        format!("Show {} item{}", shelf.items.len(), if shelf.items.len() == 1 { "" } else { "s" })
                                    })
                                    .clicked()
                            {
                                if open {
                                    self.open.retain(|t| *t != shelf.title);
                                } else {
                                    self.open.push(shelf.title);
                                }
                            }
                            if crate::theme::btn(ui, "Open folder").on_hover_text(first.display().to_string()).clicked() {
                                let at =
                                    if first.is_dir() { first.clone() } else { first.parent().map(Path::to_path_buf).unwrap_or_default() };
                                ui.ctx().open_url(egui::OpenUrl::new_tab(format!("file://{}", at.display())));
                            }
                        });
                    }
                    if self.open.contains(&shelf.title) {
                        for item in shelf.items.iter().take(200) {
                            ui.horizontal(|ui| {
                                if shelf.removable && crate::theme::small(ui, crate::theme::danger("Remove…")).clicked() {
                                    self.asked = Some(item.clone());
                                }
                                ui.label(RichText::new(human(item.bytes)).monospace().color(theme::BONE3));
                                ui.add(egui::Label::new(RichText::new(&item.name).color(theme::BONE2)).truncate());
                            });
                        }
                    }
                });
                ui.add_space(6.0);
            }
        });
        self.examples_confirm(ui.ctx());
        self.csharp_confirm(ui.ctx());
        if let Some(item) = self.asked.clone() {
            let (mut go, mut close) = (false, false);
            let window = egui::Modal::new(egui::Id::new("storage_remove")).show(ui.ctx(), |ui| {
                ui.set_width(420.0);
                ui.heading("Remove this?");
                ui.add(
                    egui::Label::new(format!(
                        "{} ({}) is deleted from this computer. This cannot be undone.",
                        item.name,
                        human(item.bytes)
                    ))
                    .wrap(),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if crate::theme::btn_any(ui, RichText::new("Delete").color(theme::DANGER)).clicked() {
                        go = true;
                    }
                    if crate::theme::btn(ui, "Keep it").clicked() {
                        close = true;
                    }
                });
            });
            if go {
                let result = if item.path.is_dir() { std::fs::remove_dir_all(&item.path) } else { std::fs::remove_file(&item.path) };
                match result {
                    Ok(()) => notify(Level::Success, format!("Removed {}", item.name)),
                    Err(e) => notify(Level::Error, format!("Could not remove {}: {e}", item.name)),
                }
                self.asked = None;
                let ctx = ui.ctx().clone();
                self.refresh(&ctx);
            }
            if close || window.should_close() {
                self.asked = None;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/customize/storage/tests.rs"]
mod tests;
