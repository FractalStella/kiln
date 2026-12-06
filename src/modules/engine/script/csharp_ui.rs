use super::*;
use crate::csharp::{
    self, install,
    server::Suggestion,
};
use crate::ember::{Diag, ide as eide};
use crate::lang::ide::Ide;
use eframe::egui::RichText;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(crate) struct CsState {
    pub looked: Option<(Option<PathBuf>, Instant)>,
    pub is_cs: bool,
    pub has_ember: bool,
    pub ready: bool,
    pub setup: Option<csharp::Setup>,
    pub shown: Vec<Suggestion>,
    pub ide: Ide,
    pub built: Arc<Mutex<Option<csharp::Built>>>,
    swap: Option<Option<PathBuf>>,
    pub build_wanted: bool,
    building: Arc<std::sync::atomic::AtomicBool>,
    loaded_exports: Option<u64>,
    start_seen: bool,
    reload_wanted: bool,
    reload_told: bool,
    reselect: Option<(String, String)>,
}

pub(super) fn needs_reload(loaded: Option<u64>, built: &csharp::Built) -> bool {
    built.ok && loaded != Some(built.exports)
}

const SHOWN: usize = 60;

pub(super) fn is_cs_path(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "cs")
}


pub(super) fn item_of(s: &Suggestion) -> eide::Item2 {
    eide::Item2 { label: s.label.clone(), insert: s.insert.clone(), detail: s.detail.clone(), kind: s.kind }
}

pub(super) fn problem_diag(p: &csharp::Problem) -> Diag {
    let mut d = Diag::err(p.line, p.col, format!("{}: {}", p.code, p.message));
    d.warn = p.warn;
    d
}

pub(super) fn build_lines(root: &Path, built: &csharp::Built) -> Vec<String> {
    let mut lines: Vec<String> = built
        .problems
        .iter()
        .filter(|p| !p.warn)
        .map(|p| {
            format!(
                "SCRIPT ERROR: res://{}:{} {}: {}",
                p.file.strip_prefix(root).unwrap_or(&p.file).display(),
                p.line + 1,
                p.code,
                p.message
            )
        })
        .collect();
    if lines.is_empty() && !built.ok {
        lines.push(format!(
            "SCRIPT ERROR: the C# build failed: {}",
            built.log.lines().find(|l| l.contains("error")).unwrap_or("see the output")
        ));
    }
    lines
}

impl Engine {
    pub(super) fn cs_refresh(&mut self) {
        let project = self.proj.clone();
        if self.xf.x.cs.looked.as_ref().is_some_and(|(p, at)| *p == project && at.elapsed() < Duration::from_secs(2)) {
            return;
        }
        let changed = self.xf.x.cs.looked.as_ref().is_none_or(|(p, _)| *p != project);
        let is_cs = project.as_deref().is_some_and(csharp::is_csharp_project);
        self.xf.x.cs.has_ember = self.files.iter().any(|(path, _, dir)| !dir && path.extension().is_some_and(|x| x == "kn"));
        let setup = if cfg!(test) && std::env::var_os("KILN_CSHARP_DATA").is_none() { None } else { csharp::setup() };
        let ready = is_cs && setup.as_ref().is_some_and(|s| s.ready()) && !matches!(install::job(), install::Job::Working(_));
        let rebin = is_cs != self.xf.x.cs.is_cs || ready != self.xf.x.cs.ready;
        self.xf.x.cs.looked = Some((project, Instant::now()));
        self.xf.x.cs.is_cs = is_cs;
        self.xf.x.cs.ready = ready;
        self.xf.x.cs.setup = setup;
        if changed {
            self.xf.x.cs.build_wanted = false;
            self.xf.x.cs.reload_wanted = false;
            self.xf.x.cs.reselect = None;
            self.xf.x.cs.loaded_exports = None;
            self.xf.x.cs.ide.reset();
        }
        if rebin {
            let launcher = if ready { self.xf.x.cs.setup.as_ref().and_then(|s| s.write_launcher().ok()) } else { None };
            self.xf.x.cs.swap = Some(launcher.or_else(bin_path));
        }
        self.cs_swap_engine();
    }

    fn cs_swap_engine(&mut self) {
        let Some(next) = self.xf.x.cs.swap.clone() else { return };
        if next == self.bin {
            self.xf.x.cs.swap = None;
            return;
        }
        // Swapping to the C# engine waits until nothing is in flight and the scene is saved; never stop the host before that.
        if self.starting.is_some() || self.playing || self.play_import.is_some() {
            return;
        }
        if self.host.is_some() {
            if !self.pending.is_empty() {
                return;
            }
            if self.scene.as_ref().is_some_and(|s| s.dirty) {
                self.call("save", json!([]), Rk::Saved(false));
                return;
            }
            self.stop();
        }
        self.xf.x.cs.swap = None;
        self.bin = next;
        self.crash = Crash::default();
    }

    pub(super) fn cs_status(&self) -> String {
        if !self.xf.x.cs.ready {
            return "C#: not installed. Settings, under Storage, can add it".into();
        }
        self.xf.x.cs.ide.servers.get("csharp").map_or_else(|| "C#: waiting".into(), |s| s.status())
    }

    pub(super) fn cs_edit(&mut self, ctx: &egui::Context, f: &mut OpenFile) {
        let path = f.path.clone();
        self.with_ide(Some(f), |ide, h| ide.sync_file(ctx, h, &path));
    }

    pub(super) fn cs_saved(&mut self, path: &Path) {
        self.xf.x.cs.ide.saved(path);
        if is_cs_path(path)
            && self.xf.x.cs.ready
            && self.host.is_some()
            && let Some(root) = self.project()
            && self.xf.x.cs.loaded_exports != Some(csharp::export_signature(&root))
        {
            self.xf.x.cs.build_wanted = true;
        }
    }

    fn cs_follow_builds(&mut self, ctx: &egui::Context) {
        if self.starting.is_none() {
            self.xf.x.cs.start_seen = false;
        } else if !self.xf.x.cs.start_seen {
            self.xf.x.cs.start_seen = true;
            self.xf.x.cs.loaded_exports =
                self.proj.as_deref().filter(|root| csharp::assembly_is_current(root)).map(csharp::export_signature);
        }
        let building = self.xf.x.cs.building.load(std::sync::atomic::Ordering::Acquire);
        if self.xf.x.cs.build_wanted
            && !building
            && !self.playing
            && self.play_import.is_none()
            && let (Some(setup), Some(root)) = (self.xf.x.cs.setup.clone().filter(|_| self.xf.x.cs.ready), self.proj.clone())
        {
            self.xf.x.cs.build_wanted = false;
            let (flag, built, wake) = (self.xf.x.cs.building.clone(), self.xf.x.cs.built.clone(), ctx.clone());
            flag.store(true, std::sync::atomic::Ordering::Release);
            std::thread::spawn(move || {
                let _working = crate::tabs::working("Building C#");
                let result = csharp::build(&setup, &root);
                if let Ok(mut slot) = built.lock() {
                    *slot = Some(result);
                }
                flag.store(false, std::sync::atomic::Ordering::Release);
                wake.request_repaint();
            });
        }
        if building {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        self.cs_reload_engine(ctx);
        self.cs_reselect();
    }

    fn cs_reload_engine(&mut self, ctx: &egui::Context) {
        if !self.xf.x.cs.reload_wanted {
            return;
        }
        if self.host.is_none() {
            self.xf.x.cs.reload_wanted = false;
            return;
        }
        if self.playing || self.starting.is_some() || self.play_import.is_some() || self.pending_play.is_some() || !self.pending.is_empty()
        {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        if self.scene.as_ref().is_some_and(|s| s.dirty) {
            if !self.xf.x.cs.reload_told {
                self.xf.x.cs.reload_told = true;
                notify(Level::Info, "Save the scene to see the new C# fields in the Inspector");
            }
            return;
        }
        let scene: Option<String> = self.scene.as_ref().map(|s| s.path.clone());
        let selected: String = self.sel.clone();
        self.xf.x.cs.reload_wanted = false;
        self.stop();
        self.xf.x.cs.reselect = scene.clone().map(|s| (s, selected));
        self.crash = Crash::default();
        self.crash.scene = scene;
        self.crash.retry_at = Some(Instant::now());
        self.status = "Loading the new C# fields".into();
        ctx.request_repaint();
    }

    fn cs_reselect(&mut self) {
        let Some((path, selected)) = self.xf.x.cs.reselect.clone() else { return };
        let Some(scene) = self.scene.as_ref().filter(|s| !s.tree.is_null()) else { return };
        let found: bool = scene.path == path && find(&scene.tree, &selected).is_some();
        self.xf.x.cs.reselect = None;
        if found {
            self.select(selected);
        }
    }

    pub(super) fn cs_typed(&mut self, f: &mut OpenFile) {
        self.with_ide(Some(f), |ide, h| ide.typed(h));
    }

    pub(super) fn cs_ask_completion(&mut self, f: &mut OpenFile) {
        self.with_ide(Some(f), |ide, h| ide.ask_completion(h));
    }

    pub(super) fn cs_accepted(&mut self, path: &Path, text: &str, index: usize) {
        let Some(raw) = self.xf.x.cs.shown.get(index).map(|s| s.raw.clone()) else { return };
        self.xf.x.cs.ide.accepted(path, text, &raw);
    }

    pub(super) fn cs_signature(&mut self, f: &mut OpenFile) -> Option<String> {
        self.with_ide(Some(f), |ide, h| ide.signature(&*h))
    }

    pub(super) fn cs_hover(&mut self, f: &mut OpenFile, index: usize) -> Option<String> {
        self.with_ide(Some(f), |ide, h| ide.hover(&*h, index))
    }

    pub(super) fn cs_definition(&mut self, f: &mut OpenFile, index: usize, tell: bool) {
        self.with_ide(Some(f), |ide, h| ide.definition(h, index, tell));
    }

    pub(super) fn cs_references(&mut self, f: &mut OpenFile) {
        self.with_ide(Some(f), |ide, h| ide.references(h));
    }

    pub(super) fn cs_implementations(&mut self, f: &mut OpenFile) {
        self.with_ide(Some(f), |ide, h| ide.implementations(h));
    }

    pub(super) fn cs_callers(&mut self, f: &mut OpenFile) {
        self.with_ide(Some(f), |ide, h| ide.callers(h));
    }

    pub(super) fn cs_peek(&mut self, f: &mut OpenFile) {
        self.with_ide(Some(f), |ide, h| ide.peek_definition(h));
    }

    pub(super) fn cs_symbols(&mut self, project: bool) {
        self.xf.x.cs.ide.open_symbols(project);
    }

    pub(super) fn cs_format(&mut self, f: &mut OpenFile) {
        self.with_ide(Some(f), |ide, h| ide.format(h));
    }

    pub(super) fn cs_format_save(&mut self, f: &mut OpenFile) -> bool {
        let path = f.path.clone();
        self.with_ide(Some(f), |ide, h| ide.format_then_save(h, &path))
    }

    pub(super) fn cs_fixes(&mut self, f: &mut OpenFile) {
        self.with_ide(Some(f), |ide, h| ide.quick_fixes(h));
    }

    pub(super) fn cs_rename(&mut self, path: &Path, old: &str, new: &str) {
        let Some(f) = self.open_files.iter().find(|f| f.path == path) else { return };
        if crate::ui::code::text::ide_word(&f.text, f.cursor) != old {
            notify(Level::Warn, "Put the cursor back on the name, then rename again");
            return;
        }
        self.with_ide(None, |ide, h| ide.rename_to(h, new));
    }

    pub(super) fn cs_popups(&mut self, ctx: &egui::Context) {
        self.with_ide(None, |ide, h| ide.popups(ctx, h, None));
    }

    pub(super) fn cs_tick(&mut self, ctx: &egui::Context) {
        self.cs_refresh();
        if self.xf.x.cs.swap.is_some() {
            self.cs_swap_engine();
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(problems) = self.xf.x.cs.built.lock().ok().and_then(|mut b| b.take()) {
            self.project_diags.retain(|(p, _)| !is_cs_path(p));
            for p in &problems.problems {
                self.project_diags.push((p.file.clone(), problem_diag(p)));
            }
            if self.host.is_some() && needs_reload(self.xf.x.cs.loaded_exports, &problems) {
                self.xf.x.cs.reload_wanted = true;
                self.xf.x.cs.reload_told = false;
            }
        }
        if !self.xf.x.cs.is_cs {
            return;
        }
        self.cs_follow_builds(ctx);
        self.with_ide(None, |ide, h| ide.pump(ctx, h));
    }

    pub(super) fn cs_banner(&mut self, ui: &mut egui::Ui) {
        if !self.xf.x.cs.is_cs {
            return;
        }
        if !self.xf.x.cs.ready {
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("This game uses C#, which is an extra download that is not installed.").color(theme::WARN));
                    if crate::theme::btn(ui, "Open Settings").on_hover_text("Settings, then Storage, then C#").clicked() {
                        crate::tabs::request_tab("customize");
                    }
                });
            });
        }
    }
}

impl Engine {
    pub(super) fn language_badge(&self, ui: &mut egui::Ui) {
        if self.xf.x.cs.has_ember {
            badge(ui, "Ember", theme::EMBER, "This game has Ember scripts (.kn). Kiln turns them into GDScript.");
        }
        let sharp = self.xf.x.cs.is_cs;
        let (text, tint, tip) = if sharp {
            (
                "C# · .NET",
                egui::Color32::from_rgb(168, 120, 220),
                "This is a .NET game: its scripts include C#.\nIt exports to Windows and Linux. It cannot export to the web.",
            )
        } else {
            (
                "GDScript",
                egui::Color32::from_rgb(72, 170, 180),
                "This is a standard game (GDScript and Ember). It can export to every platform, the web included.\nAdding a C# script turns it into a .NET game.",
            )
        };
        badge(ui, text, tint, tip);
    }
}

fn badge(ui: &mut egui::Ui, text: &str, tint: egui::Color32, tip: &str) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::new(12.0, theme::semibold()), theme::BONE);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(galley.size().x + 18.0, 22.0), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    ui.painter().rect_filled(rect, 11.0, tint.gamma_multiply(0.3));
    ui.painter().rect_stroke(rect, 11.0, egui::Stroke::new(1.0, tint), egui::StrokeKind::Inside);
    ui.painter().galley(rect.center() - galley.size() * 0.5, galley, theme::BONE);
    resp.on_hover_text(tip);
}

fn text_for(class: &str, base: &str, template: u8) -> String {
    csharp::script_text(
        class,
        base,
        match template {
            3 => 2,
            0 => 1,
            _ => 0,
        },
    )
}
pub(super) fn preview(class: &str, base: &str, template: u8) -> String {
    text_for(class, base, template)
}

pub(super) fn add_script(project: &Path, dir: &Path, name: &str, template: u8, base: &str) -> Result<PathBuf, String> {
    let stem = csharp::identifier(name);
    if name.trim().is_empty() {
        return Err("Enter a script name".into());
    }
    let source = dir.join(format!("{stem}.cs"));
    if source.exists() {
        return Err("A script with that name already exists".into());
    }
    csharp::ensure_project(project)?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(&source, text_for(&stem, base, template)).map_err(|e| e.to_string())?;
    super::scripts::ensure_uid(&source);
    Ok(source)
}

#[cfg(test)]
#[path = "../../../../tests/unit/modules/engine/csharp_ui/tests.rs"]
mod tests;
