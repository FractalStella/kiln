use super::get::{self, Job};
use crate::ui::window;
use crate::{
    modules::{Level, notify},
    theme,
};
use eframe::egui::{self, RichText};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

static WANTED: Mutex<Option<String>> = Mutex::new(None);
static TELL_WHEN_DONE: AtomicBool = AtomicBool::new(false);

pub const DIMMED_TIP: &str = "Needs Blender, a free separate program. Click to set it up";

pub fn ask(what: &str) {
    if let Ok(mut wanted) = WANTED.lock() {
        *wanted = Some(what.to_string());
    }
}

/// Takes the ask back. Also lets the screenshots start each screen without the one before it's.
pub(crate) fn close() {
    if let Ok(mut wanted) = WANTED.lock() {
        *wanted = None;
    }
}

pub fn require(what: &str) -> bool {
    let ready = super::ready();
    if !ready {
        ask(what);
    }
    ready
}

pub fn button(ui: &mut egui::Ui, label: &str, tip: &str, what: &str) -> bool {
    if super::ready() {
        return crate::theme::btn_any(ui, label).on_hover_text(tip).clicked();
    }
    let dimmed = crate::theme::kit::Button::new(RichText::new(format!("{label}  (needs Blender)")).color(theme::TEXT_MUTED));
    if ui.add(dimmed).on_hover_text(DIMMED_TIP).clicked() {
        ask(what);
        ui.close();
    }
    false
}

pub fn window(ctx: &egui::Context) {
    if let Some(picked) = crate::ui::files::take("get_blender") {
        match super::choose(&picked) {
            Ok(version) => notify(Level::Success, format!("Kiln will use {version}")),
            Err(e) => notify(Level::Warn, format!("{e:#}")),
        }
    }
    let job = get::job();
    if job.working() {
        TELL_WHEN_DONE.store(true, Ordering::Relaxed);
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    } else if TELL_WHEN_DONE.swap(false, Ordering::Relaxed) {
        match &job {
            Job::Done => notify(Level::Success, "Blender is ready. The dimmed features work now"),
            Job::Failed(e) => {
                let what = format!("Blender was not set up. {}", crate::util::text::network_advice(e));
                crate::modules::notify_detail(Level::Warn, what, Some(e.clone()));
            }
            _ => {}
        }
    }
    let Some(what) = WANTED.lock().ok().and_then(|w| w.clone()) else { return };
    let ready = super::ready_version();
    let mut open = true;
    let mut done = false;
    window::Window::new("Set up Blender")
        .room(2.0 * theme::ROW_H)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_width(420.0);
            if let Some(version) = &ready {
                ui.add(egui::Label::new(format!("{version} is ready.")).wrap());
                ui.add_space(8.0);
                window::footer(ui, |ui| {
                    done |= crate::theme::btn(ui, "Done").clicked();
                    if crate::theme::btn(ui, "Use another copy…").clicked() {
                        pick();
                    }
                });
                return;
            }
            ui.add(egui::Label::new(format!("{what} needs Blender, a free program made by others. Everything else in Kiln works without it.")).wrap());
            ui.add_space(10.0);
            match &job {
                Job::Downloading => {
                    let at = get::fraction();
                    let text = format!("Downloading {:.0} of {} MB", at * get::DOWNLOAD_MB as f32, get::DOWNLOAD_MB);
                    ui.add(crate::theme::look::progress(at).text(text));
                    ui.add_space(8.0);
                    window::footer(ui, |ui| {
                        done |= crate::theme::btn(ui, "Keep working").on_hover_text("The download carries on. Kiln tells you when it is ready").clicked();
                        if crate::theme::btn(ui, "Cancel download").clicked() {
                            get::cancel();
                        }
                    });
                }
                Job::Unpacking => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Unpacking. This takes a minute");
                    });
                    ui.add_space(8.0);
                    window::footer(ui, |ui| done |= crate::theme::btn(ui, "Keep working").clicked());
                }
                other => {
                    if let Job::Failed(why) = other {
                        theme::failure(ui, "Blender was not set up.", why);
                        ui.add_space(8.0);
                    }
                    if get::supported() {
                        let label = format!("Download Blender {} ({} MB)", get::VERSION, get::DOWNLOAD_MB);
                        if theme::primary_button(ui, "export", &label, "From download.blender.org").clicked() {
                            get::start(ui.ctx().clone());
                        }
                        ui.add_space(4.0);
                        let note = format!(
                            "From download.blender.org, and checked before use. It takes about {} GB, stays in Kiln's own folder and changes nothing else on this computer. Remove it any time in Settings > Storage.",
                            get::DISK_GB
                        );
                        ui.add(egui::Label::new(RichText::new(note).small().color(theme::TEXT_SECONDARY)).wrap());
                    } else if crate::theme::btn(ui, "Open Blender's download page").clicked() {
                        let _ = crate::open_target::open_target(super::DOWNLOAD_PAGE);
                    }
                    ui.add_space(10.0);
                    window::footer(ui, |ui| {
                        if crate::theme::btn(ui, "I already have it…").on_hover_text("Pick the Blender program on this computer").clicked() {
                            pick();
                        }
                        done |= crate::theme::btn(ui, "Not now").clicked();
                    });
                }
            }
        });
    if done || !open {
        close();
    }
}

fn pick() {
    crate::ui::files::pick("get_blender", || crate::ui::files::Dialog::new().set_title("Pick the Blender program"));
}
