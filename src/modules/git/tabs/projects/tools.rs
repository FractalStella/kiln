use super::{history, net, remote, vcs};
use crate::theme;
use eframe::egui::{self, RichText};
use std::{
    path::Path,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Default)]
pub enum TTab {
    #[default]
    Merge,
    Setup,
}

/// What the Git Tracker shows, read in the background: every read runs the git program.
#[derive(Default)]
struct Snapshot {
    files: Vec<vcs::FileState>,
    branches: Vec<(String, bool)>,
    merging: bool,
    submodules: Vec<(String, bool)>,
}

impl Snapshot {
    fn read(p: &Path) -> Self {
        Self {
            files: vcs::file_states(p),
            branches: vcs::branches(p),
            merging: vcs::in_merge(p),
            submodules: history::submodules(p),
        }
    }
}

#[derive(Default)]
pub struct GitTools {
    pub open: bool,
    tab: TTab,
    files: Vec<vcs::FileState>,
    loaded_for: String,
    loaded_at: Option<Instant>,
    snap: Snapshot,
    reading: Option<mpsc::Receiver<Snapshot>>,
    diff: Option<(String, bool, String)>,
    msg: String,
    merge_with: String,
    out: String,
    conflict: Option<(String, String)>,
    net_rx: Option<mpsc::Receiver<anyhow::Result<String>>>,
    device: Option<(remote::Device, std::time::Instant)>,
    dev_rx: Option<mpsc::Receiver<anyhow::Result<remote::Poll>>>,
    dev_state: String,
    ignore_pick: usize,
    license_pick: usize,
    owner: String,
    sure: Option<Sure>,
}

#[derive(Clone)]
pub enum Sure {
    Side(String, &'static str),
    AbortMerge,
}

impl GitTools {
    pub fn open_at(&mut self, tab: TTab) {
        self.open = true;
        self.tab = tab;
    }
    fn reload(&mut self, p: &Path) {
        self.loaded_for = p.to_string_lossy().into_owned();
        self.loaded_at = Some(Instant::now());
        let (tx, rx) = mpsc::channel();
        self.reading = Some(rx);
        let p = p.to_path_buf();
        std::thread::spawn(move || {
            let _ = tx.send(Snapshot::read(&p));
        });
    }
    fn take_snapshot(&mut self) {
        if let Some(snap) = self.reading.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.files = snap.files.clone();
            self.snap = snap;
            self.reading = None;
        }
    }
    fn run<E: std::fmt::Display>(&mut self, p: &Path, r: Result<String, E>) {
        self.out = match r {
            Ok(m) => m,
            Err(e) => format!("▲ {e:#}"),
        };
        self.reload(p);
    }
    fn bg<E: std::fmt::Display>(&mut self, ctx: &egui::Context, f: impl FnOnce() -> Result<String, E> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.net_rx = Some(rx);
        let c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f().map_err(|e| anyhow::anyhow!("{e:#}")));
            c.request_repaint();
        });
    }

    fn confirm(&mut self, ctx: &egui::Context, path: &Path) {
        let Some(sure) = self.sure.clone() else { return };
        let (title, warning, button) = match &sure {
            Sure::Side(f, side) => (
                format!("Keep {} version of {f}?", if *side == "ours" { "your" } else { "their" }),
                "The other side's changes to this file are thrown away.".to_string(),
                "Keep this version",
            ),
            Sure::AbortMerge => {
                ("Stop the merge?".to_string(), "Anything you fixed during this merge is lost.".to_string(), "Stop the merge")
            }
        };
        let (mut go, mut close) = (false, false);
        let window = egui::Modal::new(egui::Id::unique("gt_confirm")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading(title);
            ui.label(warning);
            ui.label(RichText::new("This cannot be undone.").color(theme::TEXT_SECONDARY));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if crate::theme::btn_any(ui, RichText::new(button).color(theme::DANGER)).clicked() {
                    go = true;
                }
                if crate::theme::btn(ui, "Cancel").clicked() {
                    close = true;
                }
            });
        });
        if go {
            let r = match &sure {
                Sure::Side(f, side) => vcs::resolve(path, f, side).map(|_| format!("Resolved {f}")),
                Sure::AbortMerge => vcs::merge_abort(path).map(|_| "Merge stopped".into()),
            };
            self.run(path, r);
        }
        if go || close || window.should_close() {
            self.sure = None;
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, path: &Path, branch: &str, cfg: &mut net::Cfg) -> bool {
        if !self.open {
            return false;
        }
        let mut cfg_changed = false;
        let mut open = true;
        let key = path.to_string_lossy().into_owned();
        self.take_snapshot();
        if self.reading.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.loaded_for == key && self.reading.is_none() && self.loaded_at.is_some_and(|t| t.elapsed() >= Duration::from_secs(3)) {
            self.reload(path);
        }
        if self.open {
            ctx.request_repaint_after(Duration::from_secs(3));
        }
        if self.loaded_for != key {
            self.reload(path);
            self.out.clear();
            self.diff = None;
        }
        if let Some(rx) = &self.net_rx {
            if let Ok(r) = rx.try_recv() {
                self.out = match r {
                    Ok(m) => m,
                    Err(e) => format!("▲ {e}"),
                };
                self.net_rx = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        if let Some(rx) = &self.dev_rx {
            if let Ok(r) = rx.try_recv() {
                self.dev_rx = None;
                match r {
                    Ok(remote::Poll::Token(t)) => {
                        cfg.token = t.clone();
                        if let Ok(l) = net::login(&t) {
                            cfg.login = l;
                        }
                        net::save(cfg);
                        cfg_changed = true;
                        self.device = None;
                        self.dev_state = "Signed in".into();
                    }
                    Ok(remote::Poll::Wait(s)) => {
                        if let Some(d) = &mut self.device {
                            d.0.interval = s;
                        }
                    }
                    Ok(remote::Poll::Failed(m)) => {
                        self.dev_state = m;
                        self.device = None;
                    }
                    Err(e) => {
                        self.dev_state = format!("{e:#}");
                    }
                }
            }
        }
        if let Some((d, t)) = &self.device {
            if self.dev_rx.is_none() && t.elapsed().as_secs() >= d.interval {
                let (cl, dev) = (
                    cfg.oauth_client.clone(),
                    remote::Device {
                        device_code: d.device_code.clone(),
                        user_code: String::new(),
                        url: String::new(),
                        interval: d.interval,
                        expires: d.expires,
                    },
                );
                let (tx, rx) = mpsc::channel();
                self.dev_rx = Some(rx);
                let c = ctx.clone();
                if let Some(dd) = &mut self.device {
                    dd.1 = std::time::Instant::now();
                }
                std::thread::spawn(move || {
                    let _ = tx.send(remote::device_poll(&cl, &dev));
                    c.request_repaint();
                });
            }
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if crate::theme::esc(ctx) {
            open = false;
        }
        egui::Window::new("Merge and setup").open(&mut open).default_size([640.0, 520.0]).show(ctx, |ui| {
            ui.horizontal(|ui| {
                theme::segmented(
                    ui,
                    &mut self.tab,
                    &[
                        (TTab::Merge, "Merge", "Merge and resolve conflicts"),
                        (TTab::Setup, "Setup", "Editor, .gitignore, licence, steamcmd"),
                    ],
                );
                ui.label(RichText::new(format!("on {branch}")).color(theme::TEXT_MUTED));
            });
            ui.add_space(6.0);
            match self.tab {
                TTab::Merge => {
                    if self.snap.merging {
                        ui.label(RichText::new("A merge is in progress").color(theme::ACCENT));
                    }
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("gt_merge")
                            .selected_text(if self.merge_with.is_empty() { "choose branch".into() } else { self.merge_with.clone() })
                            .show_ui(ui, |ui| {
                                for (b, cur) in self.snap.branches.clone() {
                                    if !cur {
                                        ui.selectable_value(&mut self.merge_with, b.clone(), b);
                                    }
                                }
                            });
                        if crate::theme::btn_any(ui, format!("Merge into {branch}")).clicked() && !self.merge_with.is_empty() {
                            let r = vcs::merge(path, &self.merge_with).map(|m| match m {
                                vcs::Merged::UpToDate => "Already up to date".to_string(),
                                vcs::Merged::FastForward => "Fast-forwarded".into(),
                                vcs::Merged::Merged(h) => format!("Merged ({h})"),
                                vcs::Merged::Conflicts(c) => format!("Conflicts in {}: resolve below", c.join(", ")),
                            });
                            self.run(path, r);
                        }
                        if self.snap.merging && crate::theme::btn(ui, "Abort merge").clicked() {
                            self.sure = Some(Sure::AbortMerge);
                        }
                    });
                    let conflicted: Vec<String> = self.files.iter().filter(|f| f.conflicted).map(|f| f.path.clone()).collect();
                    for f in conflicted {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&f).color(crate::theme::DANGER));
                            if crate::theme::small(ui, "Keep mine").clicked() {
                                self.sure = Some(Sure::Side(f.clone(), "ours"));
                            }
                            if crate::theme::small(ui, "Take theirs").clicked() {
                                self.sure = Some(Sure::Side(f.clone(), "theirs"));
                            }
                            if crate::theme::small(ui, "Edit by hand").clicked() {
                                self.conflict = Some((f.clone(), vcs::conflict_text(path, &f)));
                            }
                        });
                    }
                    let mut done = false;
                    if let Some((f, t)) = &mut self.conflict {
                        ui.label(
                            RichText::new(format!("{f}: remove the <<<<<<< ======= >>>>>>> lines you do not want"))
                                .size(crate::theme::text::BODY)
                                .color(theme::TEXT_SECONDARY),
                        );
                        egui::ScrollArea::vertical().id_salt("gt_conf").max_height(200.0).show(ui, |ui| {
                            ui.add(egui::TextEdit::multiline(t).code_editor().desired_width(f32::INFINITY).desired_rows(10));
                        });
                        if crate::theme::btn(ui, "Save and mark resolved").clicked() {
                            let r = crate::util::files::save_file(path.join(&*f), t.as_bytes())
                                .map_err(|e| anyhow::anyhow!("{f} could not be saved, so it is still marked as a conflict: {e}"))
                                .and_then(|_| {
                                    vcs::mark_resolved(path, f).map(|_| format!("Resolved {f}")).map_err(|e| anyhow::anyhow!("{e:#}"))
                                });
                            self.out = match r {
                                Ok(m) => {
                                    done = true;
                                    m
                                }
                                Err(e) => format!("▲ {e}"),
                            };
                        }
                    }
                    if done {
                        self.conflict = None;
                        self.reload(path);
                    }
                    if self.snap.merging {
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.msg).hint_text("Merge message").desired_width(260.0));
                            if crate::theme::btn(ui, "Finish the merge").clicked() {
                                let m = if self.msg.trim().is_empty() { "Merge".to_string() } else { self.msg.clone() };
                                let r = vcs::finish_merge(path, &m).map(|h| format!("Merge committed ({h})"));
                                self.run(path, r);
                            }
                        });
                    }
                }
                TTab::Setup => {
                    let modules = self.snap.submodules.clone();
                    if !modules.is_empty() {
                        for (name, present) in &modules {
                            let state = if *present { "fetched" } else { "not fetched yet" };
                            ui.label(RichText::new(format!("Submodule {name}: {state}")).size(crate::theme::text::BODY));
                        }
                        if crate::theme::btn(ui, "Fetch submodules").clicked() {
                            let p = path.to_path_buf();
                            self.bg(ctx, move || history::update_submodules(&p));
                        }
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("gt_ign").selected_text(vcs::GITIGNORES[self.ignore_pick].0).show_ui(ui, |ui| {
                            for (i, g) in vcs::GITIGNORES.iter().enumerate() {
                                ui.selectable_value(&mut self.ignore_pick, i, g.0);
                            }
                        });
                        if crate::theme::btn(ui, "Add .gitignore lines").clicked() {
                            let r = vcs::add_ignore_and_license(path, Some(vcs::GITIGNORES[self.ignore_pick].0), None, "")
                                .map(|_| "Updated .gitignore".into());
                            self.run(path, r);
                        }
                    });
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("gt_lic").selected_text(vcs::LICENSES[self.license_pick].0).show_ui(ui, |ui| {
                            for (i, g) in vcs::LICENSES.iter().enumerate() {
                                ui.selectable_value(&mut self.license_pick, i, g.0);
                            }
                        });
                        ui.add(egui::TextEdit::singleline(&mut self.owner).hint_text("Your name").desired_width(140.0));
                        if crate::theme::btn(ui, "Write LICENSE").clicked() {
                            let r = vcs::add_ignore_and_license(path, None, Some(vcs::LICENSES[self.license_pick].0), self.owner.trim())
                                .map(|_| "Wrote LICENSE".into());
                            self.run(path, r);
                        }
                    });
                    let key = path.to_string_lossy().into_owned();
                    let mut pc = cfg.projects.get(&key).cloned().unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.label("Open this project with");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut pc.editor)
                                    .hint_text("code  /  godot --editor --path  /  …")
                                    .desired_width(260.0),
                            )
                            .changed()
                        {
                            cfg.projects.insert(key.clone(), pc.clone());
                            net::save(cfg);
                            cfg_changed = true;
                        }
                        if crate::theme::btn(ui, "Open now").clicked() {
                            self.out =
                                remote::open_with(&pc.editor, path).map(|_| "Started".to_string()).unwrap_or_else(|e| format!("▲ {e}"));
                        }
                    });
                    ui.horizontal(|ui| {
                        if crate::theme::btn(ui, "Download steamcmd").on_hover_text("From Valve's own download").clicked() {
                            self.bg(ctx, || remote::steamcmd(&|_| {}).map(|p| format!("steamcmd ready at {}", p.display())));
                        }
                        ui.label(
                            RichText::new("SSH remotes use your ssh-agent or ~/.ssh keys")
                                .color(theme::TEXT_MUTED)
                                .size(crate::theme::text::BODY),
                        );
                    });
                }
            }
            if !self.out.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&self.out).size(crate::theme::text::BODY).color(if self.out.starts_with('▲') {
                    crate::theme::DANGER
                } else {
                    theme::TEXT
                }));
            }
        });
        self.confirm(ctx, path);
        if !open {
            self.open = false;
        }
        cfg_changed
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/tools/tests.rs"]
mod tests;
