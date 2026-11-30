use super::*;
use eframe::egui::RichText;

pub(super) struct Spec {
    pub file: &'static str,
    pub w: u32,
    pub h: u32,
    pub exact: bool,
    pub what: &'static str,
}

pub(super) const STEAM: &[Spec] = &[
    Spec { file: "steam/header.png", w: 460, h: 215, exact: true, what: "Header capsule" },
    Spec { file: "steam/capsule_small.png", w: 231, h: 87, exact: true, what: "Small capsule" },
    Spec { file: "steam/capsule_main.png", w: 616, h: 353, exact: true, what: "Main capsule" },
    Spec { file: "steam/library_capsule.png", w: 600, h: 900, exact: true, what: "Library capsule" },
    Spec { file: "steam/library_hero.png", w: 3840, h: 1240, exact: true, what: "Library hero" },
    Spec { file: "steam/library_logo.png", w: 1280, h: 720, exact: false, what: "Library logo (up to 1280x720)" },
];
pub(super) const ITCH: &[Spec] = &[
    Spec { file: "itch/cover.png", w: 630, h: 500, exact: false, what: "Cover image (at least 630x500)" },
    Spec { file: "itch/screenshot1.png", w: 640, h: 360, exact: false, what: "A screenshot (at least 640x360)" },
];

pub(super) fn check(project: &Path, specs: &[Spec]) -> Vec<(String, bool, String)> {
    specs
        .iter()
        .map(|s| {
            let p = project.join("store").join(s.file);
            match image::image_dimensions(&p) {
                Err(_) => (s.what.to_string(), false, format!("missing: store/{}", s.file)),
                Ok((w, h)) => {
                    let ok = if s.exact {
                        w == s.w && h == s.h
                    } else if s.file.contains("logo") {
                        w <= s.w && h <= s.h
                    } else {
                        w >= s.w && h >= s.h
                    };
                    (
                        s.what.to_string(),
                        ok,
                        if ok {
                            format!("{w}x{h}")
                        } else {
                            format!(
                                "{w}x{h}, needs {}{}x{}",
                                if s.exact {
                                    ""
                                } else if s.file.contains("logo") {
                                    "at most "
                                } else {
                                    "at least "
                                },
                                s.w,
                                s.h
                            )
                        },
                    )
                }
            }
        })
        .collect()
}

pub(super) fn steam_upload(project: &Path, app: &str, user: &str, log: &(dyn Fn(String) + Sync)) -> Result<String, String> {
    if user.trim().is_empty() {
        return Err("Type your Steam account name first".into());
    }
    let hist = std::fs::read_to_string(project.join("kiln").join("builds.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok())
        .unwrap_or_default();
    let out = hist.iter().rev().find_map(|h| h["out"].as_str().map(PathBuf::from)).ok_or("Build a profile first")?;
    let sd = out.parent().map(|p| p.join("steam")).ok_or("No build folder")?;
    let vdf = sd.join(format!("app_build_{}.vdf", app.trim()));
    if !vdf.exists() {
        return Err("Build the profile with the Steam app id filled in first (it writes the build files)".into());
    }
    let exe = crate::tabs::projects::remote::steamcmd(log)?;
    log(format!("Uploading with steamcmd as {user}… (the first time Steam may ask for a Guard code in a terminal)"));
    crate::tabs::projects::net::run(
        crate::engine_command::engine_command(exe).args(["+login", user.trim(), "+run_app_build"]).arg(&vdf).arg("+quit"),
        log,
    )?;
    Ok("Uploaded to Steam".into())
}

pub(super) fn history(project: &Path) -> Vec<Value> {
    let mut h = std::fs::read_to_string(project.join("kiln").join("builds.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok())
        .unwrap_or_default();
    h.reverse();
    h
}

pub(super) fn history_ui(ui: &mut egui::Ui, project: &Path) {
    let h = history(project);
    if h.is_empty() {
        crate::forge_ui::empty(ui, "export", "No builds yet", "");
        return;
    }
    egui::ScrollArea::vertical().id_salt("fire_history").max_height(150.0).show(ui, |ui| {
        for e in h.iter().take(60) {
            theme::row(ui, |ui| {
                let t = e["time"].as_u64().unwrap_or(0);
                ui.label(RichText::new(format!("{}", fmt_time(t))).monospace().size(11.0).color(theme::BONE3));
                ui.label(
                    RichText::new(format!(
                        "{} {}{}",
                        e["profile"].as_str().unwrap_or(""),
                        e["version"].as_str().unwrap_or(""),
                        e["tag"].as_str().filter(|t| !t.is_empty()).map(|t| format!(" ({t})")).unwrap_or_default()
                    ))
                    .size(12.0),
                );
                for a in e["artifacts"].as_array().into_iter().flatten().filter_map(|a| a.as_str()) {
                    if theme::sbtn(ui, a.rsplit('/').next().unwrap_or(a)).on_hover_text(a).clicked() {
                        let dir = Path::new(a);
                        let _ = if cfg!(windows) {
                            crate::engine_command::engine_command("explorer").arg(dir.parent().unwrap_or(dir)).spawn()
                        } else if cfg!(target_os = "macos") {
                            crate::engine_command::engine_command("open").arg(dir.parent().unwrap_or(dir)).spawn()
                        } else {
                            crate::engine_command::engine_command("xdg-open").arg(dir.parent().unwrap_or(dir)).spawn()
                        };
                    }
                }
            });
        }
    });
}

pub(super) fn fmt_time(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let (mut y, mut d) = (1970i64, days);
    loop {
        let yl = if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 366 } else { 365 };
        if d >= yl {
            d -= yl;
            y += 1;
        } else {
            break;
        }
    }
    let ml = [31, if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut m = 0;
    while d >= ml[m] {
        d -= ml[m];
        m += 1;
    }
    format!("{y}-{:02}-{:02} {:02}:{:02}", m + 1, d + 1, (secs % 86400) / 3600, (secs % 3600) / 60)
}

pub(super) fn checks_ui(ui: &mut egui::Ui, project: &Path, title: &str, specs: &[Spec]) {
    ui.label(RichText::new(title).color(theme::BONE2).size(11.5));
    for (what, ok, note) in check(project, specs) {
        theme::row(ui, |ui| {
            ui.label(RichText::new(if ok { "✓" } else { "✗" }).color(if ok { crate::theme::SUCCESS } else { crate::theme::DANGER }));
            ui.label(RichText::new(format!("{what}   {note}")).size(11.5).color(theme::BONE3));
        });
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/store/tests.rs"]
mod tests;
