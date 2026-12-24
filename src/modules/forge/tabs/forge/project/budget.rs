use super::*;
use eframe::egui::{RichText, vec2};

/// What the game weighs, by kind of file, and what to look at first. Shown above the build profiles so size surprises come before shipping, not after.
#[derive(Clone, Default, Debug)]
pub(crate) struct Budget {
    pub kinds: Vec<(&'static str, u64)>,
    pub total: u64,
    pub biggest: Vec<(String, u64)>,
    pub warnings: Vec<String>,
}

const KINDS: [(&str, &[&str]); 7] = [
    ("Pictures", &["png", "jpg", "jpeg", "webp", "svg", "hdr", "exr"]),
    ("Sounds", &["wav", "ogg", "mp3", "flac"]),
    ("Models", &["glb", "gltf", "obj", "fbx", "bin"]),
    ("Fonts", &["ttf", "otf", "woff", "woff2"]),
    ("Scenes and resources", &["tscn", "scn", "tres", "res", "gdshader", "material"]),
    ("Scripts and data", &["gd", "kn", "json", "cfg", "csv", "kdlg", "txt", "md"]),
    ("Other", &[]),
];

pub(super) fn measure(project: &Path) -> Budget {
    fn walk(d: &Path, out: &mut Vec<(PathBuf, u64)>, depth: u8) {
        if depth > 12 {
            return;
        }
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            let n = e.file_name().to_string_lossy().to_string();
            if crate::util::files::not_source(&n) {
                continue;
            }
            if p.is_dir() {
                walk(&p, out, depth + 1);
            } else if let Ok(m) = e.metadata() {
                out.push((p, m.len()));
            }
        }
    }
    let mut files: Vec<(PathBuf, u64)> = vec![];
    walk(project, &mut files, 0);
    files.retain(|(p, _)| {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        !crate::suite::MODULES.iter().any(|m| m.ext == ext)
    });
    let mut sums: Vec<(&'static str, u64)> = KINDS.iter().map(|k| (k.0, 0)).collect();
    for (p, size) in &files {
        let ext: String = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext == "import" || ext == "uid" {
            continue;
        }
        let i = KINDS.iter().position(|k| k.1.contains(&ext.as_str())).unwrap_or(KINDS.len() - 1);
        sums[i].1 += size;
    }
    let total: u64 = sums.iter().map(|k| k.1).sum();
    let mut big: Vec<(String, u64)> = files
        .iter()
        .filter(|(p, _)| !p.extension().is_some_and(|e| e == "import" || e == "uid"))
        .map(|(p, s)| (p.strip_prefix(project).unwrap_or(p).display().to_string().replace('\\', "/"), *s))
        .collect();
    big.sort_by(|a, b| b.1.cmp(&a.1));
    big.truncate(5);
    let mut warnings: Vec<String> = vec![];
    for (p, s) in &files {
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let name = p.strip_prefix(project).unwrap_or(p).display().to_string().replace('\\', "/");
        if matches!(ext.as_str(), "png" | "jpg" | "jpeg") && *s > 4 * 1024 * 1024 {
            warnings.push(format!("{name} is {} MB: a picture this big usually wants a smaller size", s / 1_048_576));
        }
        if ext == "wav" && *s > 3 * 1024 * 1024 {
            warnings.push(format!("{name} is {} MB of uncompressed sound: Ogg is about ten times smaller", s / 1_048_576));
        }
        if matches!(ext.as_str(), "glb" | "gltf") && *s > 20 * 1024 * 1024 {
            warnings.push(format!("{name} is {} MB: consider fewer polygons or smaller textures", s / 1_048_576));
        }
    }
    if total > 200 * 1024 * 1024 {
        warnings.push(format!("The project is {} MB: a web build over about 200 MB loads slowly", total / 1_048_576));
    }
    warnings.truncate(6);
    sums.retain(|k| k.1 > 0);
    Budget { kinds: sums, total, biggest: big, warnings }
}

impl Engine {
    pub(super) fn budget_card(&mut self, ui: &mut egui::Ui, project: &Path) {
        let stale = self.xf.x.budget.as_ref().is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(4));
        if stale {
            self.xf.x.budget = Some((Instant::now(), measure(project)));
        }
        let Some((_, b)) = self.xf.x.budget.clone() else { return };
        theme::card().show(ui, |ui| {
            theme::row(ui, |ui| {
                ui.label(RichText::new("Budget").strong().size(crate::theme::text::BODY).color(theme::TEXT));
                ui.label(
                    RichText::new(format!(
                        "{} in the project; the exported program adds about 73 MB",
                        crate::util::text::size_text(b.total)
                    ))
                    .size(crate::theme::text::BODY)
                    .color(theme::TEXT_MUTED),
                );
            });
            let width = ui.available_width().min(560.0);
            let total = b.total.max(1) as f32;
            for (name, size) in &b.kinds {
                theme::row(ui, |ui| {
                    ui.add_sized(
                        [150.0, theme::ROW_H],
                        egui::Label::new(RichText::new(*name).size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY)),
                    );
                    let (rect, _) = ui.allocate_exact_size(vec2(width - 230.0, 10.0), egui::Sense::hover());
                    ui.painter().rect_filled(rect, 3.0, theme::BACKGROUND);
                    let w = rect.width() * (*size as f32 / total);
                    ui.painter().rect_filled(egui::Rect::from_min_size(rect.min, vec2(w.max(2.0), rect.height())), 3.0, theme::ACCENT);
                    ui.label(RichText::new(crate::util::text::size_text(*size)).size(crate::theme::text::BODY).color(theme::TEXT_MUTED));
                });
            }
            if !b.biggest.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new("Biggest files").size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY));
                for (name, size) in &b.biggest {
                    ui.label(
                        RichText::new(format!("{name}   {}", crate::util::text::size_text(*size)))
                            .size(crate::theme::text::BODY)
                            .color(theme::TEXT_MUTED),
                    );
                }
            }
            for w in &b.warnings {
                ui.label(RichText::new(format!("• {w}")).size(crate::theme::text::BODY).color(theme::WARNING));
            }
        });
        ui.add_space(8.0);
    }
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/budget/tests.rs"]
mod tests;
