use super::get::{self, Job};
use crate::ui::dialog::{Answer, Dialog};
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
    // A click acts on the job that was drawn.
    let supported = get::supported();
    let form = Dialog::new("Set up Blender").cancel("Not now").room(2.0 * theme::ROW_H);
    let answer = form.show(ctx, |ui, buttons| {
        if let Some(version) = &ready {
            ui.add(egui::Label::new(format!("{version} is ready.")).wrap());
            buttons.main("Done");
            buttons.cancel("");
            buttons.other("Use another copy…", "Pick another Blender program on this computer");
            return;
        }
        ui.add(egui::Label::new(format!("{what} needs Blender, a free program made by others. Everything else in Kiln works without it.")).wrap());
        match &job {
            Job::Downloading => {
                let at = get::fraction();
                let text = format!("Downloading {:.0} of {} MB. It carries on when this closes", at * get::DOWNLOAD_MB as f32, get::DOWNLOAD_MB);
                ui.add(crate::theme::look::progress(at).text(text));
                buttons.cancel("Keep working");
                buttons.other("Stop the download", "");
            }
            Job::Unpacking => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Unpacking. This takes a minute");
                });
                buttons.cancel("Keep working");
            }
            other => {
                if let Job::Failed(why) = other {
                    theme::failure(ui, "Blender was not set up.", why);
                }
                if supported {
                    let note = format!(
                        "Blender {} ({} MB) comes from download.blender.org and is checked before use. It takes about {} GB, stays in Kiln's own folder and changes nothing else on this computer. Remove it any time in Settings > Storage.",
                        get::VERSION,
                        get::DOWNLOAD_MB,
                        get::DISK_GB
                    );
                    ui.add(egui::Label::new(RichText::new(note).small().color(theme::TEXT_SECONDARY)).wrap());
                }
                buttons.main(if supported { "Download Blender" } else { "Open Blender's download page" });
                buttons.other("I already have it…", "Pick the Blender program on this computer");
            }
        }
    });
    let is_ready = ready.is_some();
    match answer {
        Answer::Waiting => {}
        Answer::Main if is_ready => close(),
        Answer::Main if supported => get::start(ctx.clone()),
        Answer::Main => {
            let _ = crate::open_target::open_target(super::DOWNLOAD_PAGE);
        }
        Answer::Other(_) if !is_ready && matches!(job, Job::Downloading) => get::cancel(),
        Answer::Other(_) => pick(),
        Answer::Cancel => close(),
    }
}

fn pick() {
    crate::ui::files::pick("get_blender", || crate::ui::files::Dialog::new().set_title("Pick the Blender program"));
}
