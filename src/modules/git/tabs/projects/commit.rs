use super::vcs::{self, FileState};
use crate::ui::window;
use crate::{
    modules::{Level, notify},
    theme,
};
use eframe::egui::{self, Color32, RichText, vec2};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

const WATCH_EVERY: Duration = Duration::from_millis(1500);
enum Preview {
    Picture(egui::TextureHandle, [usize; 2]),
    Diff(Vec<String>),
    Text(String),
    Note(String),
}

#[derive(Clone)]
pub(super) enum Danger {
    Discard(String),
    ResetAll,
    Side(String, &'static str),
    AbortMerge,
    ResetTo { hash: String, subject: String },
    Revert { hash: String, subject: String },
}

pub(super) struct DiffRow {
    pub kind: char,
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
    pub changed: Option<(usize, usize)>,
}

fn mark_changes(rows: &mut [DiffRow]) {
    let mut i = 0;
    while i < rows.len() {
        if rows[i].kind != '-' {
            i += 1;
            continue;
        }
        let start = i;
        while i < rows.len() && rows[i].kind == '-' {
            i += 1;
        }
        let mid = i;
        while i < rows.len() && rows[i].kind == '+' {
            i += 1;
        }
        if mid - start != i - mid {
            continue;
        }
        for k in 0..mid - start {
            let a: Vec<char> = rows[start + k].text.chars().collect();
            let b: Vec<char> = rows[mid + k].text.chars().collect();
            let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
            let suf = a[pre..].iter().rev().zip(b[pre..].iter().rev()).take_while(|(x, y)| x == y).count();
            if pre + suf >= a.len().min(b.len()) && a.len() == b.len() {
                continue;
            }
            rows[start + k].changed = Some((pre, a.len() - suf));
            rows[mid + k].changed = Some((pre, b.len() - suf));
        }
    }
}

pub(super) fn diff_rows(lines: &[String]) -> Vec<DiffRow> {
    let (mut old, mut new, mut inside) = (0u32, 0u32, false);
    let mut out = vec![];
    for line in lines {
        if let Some(rest) = line.strip_prefix("@@ -") {
            let number = |t: &str| t.split([',', ' ']).next().and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
            old = number(rest);
            new = rest.split_once('+').map_or(0, |x| number(x.1));
            inside = true;
            out.push(DiffRow { kind: '@', old: None, new: None, text: format!("From line {}", new.max(1)), changed: None });
            continue;
        }
        if !inside || line.is_empty() {
            continue;
        }
        let mut chars = line.chars();
        let kind = chars.next().unwrap_or(' ');
        let text = chars.as_str().replace('\t', "    ");
        let (a, b) = match kind {
            '+' => (None, Some(new)),
            '-' => (Some(old), None),
            ' ' => (Some(old), Some(new)),
            _ => continue,
        };
        old += u32::from(a.is_some());
        new += u32::from(b.is_some());
        out.push(DiffRow { kind, old: a, new: b, text, changed: None });
    }
    mark_changes(&mut out);
    out
}

fn draw_row(ui: &mut egui::Ui, row: &DiffRow) {
    let font = egui::FontId::monospace(crate::theme::text::BODY);
    let (fill, ink) = match row.kind {
        '+' => (theme::a(theme::SUCCESS, 30), theme::TEXT),
        '-' => (theme::a(theme::DANGER, 30), theme::TEXT),
        '@' => (theme::DOCK, theme::TEXT_MUTED),
        _ => (Color32::TRANSPARENT, theme::TEXT_SECONDARY),
    };
    let text = ui.painter().layout_no_wrap(row.text.clone(), font.clone(), ink);
    let gutter = 84.0;
    let width = (gutter + text.size().x + 12.0).max(ui.available_width());
    let (rect, _) = ui.allocate_exact_size(vec2(width, 17.0), egui::Sense::hover());
    let paint = ui.painter();
    paint.rect_filled(rect, 0.0, fill);
    if let Some((from, to)) = row.changed.filter(|(a, b)| b > a) {
        let a = text.pos_from_cursor(egui::text::CCursor::new(from));
        let b = text.pos_from_cursor(egui::text::CCursor::new(to));
        let strong = if row.kind == '+' { theme::SUCCESS } else { theme::DANGER };
        let at = rect.left_top() + vec2(gutter, (17.0 - text.size().y) / 2.0);
        paint.rect_filled(
            egui::Rect::from_min_max(at + vec2(a.min.x, 1.0), at + vec2(b.min.x.max(a.min.x + 3.0), 16.0)),
            2.0,
            theme::a(strong, 90),
        );
    }
    for (n, x) in [(row.old, 36.0), (row.new, 74.0)] {
        if let Some(n) = n {
            paint.text(
                rect.left_center() + vec2(x, 0.0),
                egui::Align2::RIGHT_CENTER,
                n,
                egui::FontId::monospace(crate::theme::text::SMALL),
                theme::TEXT_MUTED,
            );
        }
    }
    paint.galley(rect.left_top() + vec2(gutter, (17.0 - text.size().y) / 2.0), text, ink);
}

pub(super) fn dot(ui: &mut egui::Ui, m: &crate::team::Member) {
    let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::hover());
    ui.painter().circle_filled(r.center(), 9.0, Color32::from_rgb(m.colour[0], m.colour[1], m.colour[2]));
    let initials: String = m.name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect();
    ui.painter().text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        initials.to_uppercase(),
        egui::FontId::new(crate::theme::text::SMALL, theme::semibold()),
        crate::theme::TEXT,
    );
}

#[derive(Default)]
pub(crate) struct Commit {
    project: PathBuf,
    files: Vec<FileState>,
    pub(crate) summary: String,
    pub(super) body: String,
    with: Vec<String>,
    skip: std::collections::BTreeSet<String>,
    merging: bool,
    profile: Option<mpsc::Receiver<anyhow::Result<crate::team::Member>>>,
    pub(crate) branch: String,
    picked: Option<String>,
    preview: Option<Preview>,
    watch: Option<mpsc::Receiver<(Vec<FileState>, Option<String>)>>,
    looked: Option<Instant>,
    ask: Option<Danger>,
    /// Why git would refuse a commit for lack of a name or e-mail.
    unnamed: Option<String>,
    /// Shown outside Git Tracker (Forge's dock), where there is no Push button.
    elsewhere: bool,
}

fn unnamed(project: &Path) -> Option<String> {
    vcs::author(project).err().map(|e| e.to_string())
}

/// What to say after a commit. It only names a button that is on screen: a branch that was never pushed has none.
fn committed(hash: &str, has_remote: bool, ahead: usize, elsewhere: bool) -> String {
    let at = if elsewhere { " in Git Tracker" } else { "" };
    if !has_remote {
        format!("Committed {hash}. Press Publish to GitHub{at} to share it")
    } else if ahead > 0 {
        format!("Committed {hash}. Press Push{at} to share it")
    } else {
        format!("Committed {hash}")
    }
}

pub(super) fn full_message(summary: &str, body: &str) -> String {
    if body.trim().is_empty() { summary.trim().to_string() } else { format!("{}\n\n{}", summary.trim(), body.trim()) }
}

pub(super) fn with_people(message: &str, team: &crate::team::Team, with: &[String]) -> String {
    let lines: Vec<String> =
        with.iter().filter_map(|n| team.who(n)).map(|m| format!("Co-authored-by: {} <{}>", m.name.trim(), m.email.trim())).collect();
    if lines.is_empty() { message.to_string() } else { format!("{message}\n\n{}", lines.join("\n")) }
}

fn letter(f: &FileState) -> char {
    if f.conflicted { '!' } else { f.unstaged.or(f.staged).unwrap_or('M') }
}

fn look(ctx: &egui::Context, project: &Path, file: &FileState) -> Preview {
    let full = project.join(&file.path);
    let ext = full.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if crate::imgfmt::is_ext(&ext)
        && let Ok(img) = crate::imgfmt::open(&full)
    {
        let size = [img.width() as usize, img.height() as usize];
        let side = ctx.input(|i| i.max_texture_side).min(1600) as u32;
        let img = if img.width().max(img.height()) > side { img.thumbnail(side, side) } else { img };
        let rgba = img.to_rgba8();
        return Preview::Picture(
            crate::ui::texture::upload(
                ctx,
                "projects_preview",
                [rgba.width() as usize, rgba.height() as usize],
                &rgba,
                egui::TextureOptions::LINEAR,
            ),
            size,
        );
    }
    let length = std::fs::metadata(&full).map(|m| m.len()).unwrap_or(0);
    if length > 1_500_000 {
        return Preview::Note(format!("A large file ({:.1} MB), not shown", length as f64 / 1_048_576.0));
    }
    if file.conflicted {
        return match std::fs::read(&full) {
            Ok(bytes) if !bytes.contains(&0) => Preview::Text(format!(
                "Both versions are below, between the <<<<<<< and >>>>>>> lines.\nPick one with “Keep mine” or “Use theirs”.\n\n{}",
                String::from_utf8_lossy(&bytes)
            )),
            _ => Preview::Note("Pick “Keep mine” or “Use theirs” for this file".into()),
        };
    }
    let mut patch = vcs::diff(project, &file.path, false).unwrap_or_default();
    if patch.trim().is_empty() {
        patch = vcs::diff(project, &file.path, true).unwrap_or_default();
    }
    if patch.contains('\0') {
        return Preview::Note(format!("Not a text file ({length} bytes)"));
    }
    if !patch.trim().is_empty() {
        return Preview::Diff(patch.lines().take(1500).map(String::from).collect());
    }
    match std::fs::read(&full) {
        Ok(bytes) if !bytes.contains(&0) => Preview::Text(String::from_utf8_lossy(&bytes).chars().take(60_000).collect()),
        Ok(bytes) => Preview::Note(format!("Not a text file ({} bytes)", bytes.len())),
        Err(_) => Preview::Note("This file was deleted".into()),
    }
}

impl Commit {
    // Used by Forge's git dock only.
    #[cfg(feature = "m-engine")]
    pub(crate) fn picked(&self) -> Option<&str> {
        self.picked.as_deref()
    }

    #[cfg(feature = "m-engine")]
    pub(crate) fn follow(&mut self, project: &Path) {
        if self.project != project {
            self.open(project);
        }
        self.elsewhere = true;
    }

    pub(crate) fn open(&mut self, project: &Path) {
        if self.project != project {
            *self = Commit { project: project.to_path_buf(), ..Default::default() };
        }
        let mut files = vcs::file_states(project);
        if files.iter().any(|f| f.conflicted && vcs::can_combine(&f.path)) && vcs::auto_combine(project) > 0 {
            notify(Level::Success, "Combined: everyone's work is kept");
            files = vcs::file_states(project);
        }
        self.take(files);
        self.unnamed = unnamed(project);
        self.looked = Some(Instant::now());
    }

    fn take(&mut self, files: Vec<FileState>) {
        self.merging = !self.project.as_os_str().is_empty() && vcs::in_merge(&self.project);
        if files != self.files {
            self.preview = None;
        }
        self.files = files;
        if self.picked.as_ref().is_some_and(|p| !self.files.iter().any(|f| &f.path == p)) {
            self.picked = None;
        }
    }

    fn watch(&mut self, ctx: &egui::Context) -> bool {
        let mut changed = false;
        if let Some(rx) = &self.watch {
            match rx.try_recv() {
                Ok((files, unnamed)) => {
                    self.unnamed = unnamed;
                    changed = files != self.files;
                    self.take(files);
                    self.watch = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.watch = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let back = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true))));
        if self.watch.is_none() && (back || self.looked.is_none_or(|at| at.elapsed() >= WATCH_EVERY)) {
            let (tx, rx) = mpsc::channel();
            let project = self.project.clone();
            let wake = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send((vcs::file_states(&project), unnamed(&project)));
                wake.request_repaint();
            });
            self.watch = Some(rx);
            self.looked = Some(Instant::now());
            if back {
                self.preview = None;
            }
        }
        ctx.request_repaint_after(WATCH_EVERY);
        changed
    }

    pub(crate) fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = self.watch(ui.ctx());
        self.skip.retain(|p| self.files.iter().any(|f| &f.path == p));
        if !self.picked.as_ref().is_some_and(|p| self.files.iter().any(|f| &f.path == p)) {
            self.picked = self.files.first().map(|f| f.path.clone());
            self.preview = None;
        }
        let mut did: Option<anyhow::Result<()>> = None;
        let full = ui.available_width();
        let room = ui.clip_rect().bottom() - ui.cursor().top() - 6.0;
        // Too short to stack the commit fields under the files (Forge's bottom dock): put them side by side.
        let short = room < 420.0 && full >= 760.0;
        // Otherwise never less than the pinned commit area and a few files.
        let height = room.clamp(if short { 180.0 } else { 300.0 }, 4000.0);
        if short {
            ui.horizontal_top(|ui| {
                let (list, form) = ((full * 0.22).clamp(220.0, 320.0), (full * 0.26).clamp(260.0, 360.0));
                let column = |ui: &mut egui::Ui, width: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
                    ui.allocate_ui_with_layout(vec2(width, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(width);
                        ui.set_max_height(height);
                        add(ui);
                    });
                    ui.add_space(6.0);
                };
                column(ui, list, &mut |ui| {
                    // The conflict list needs its own scroll; without one the file list is the only scroll.
                    if self.merging {
                        egui::ScrollArea::vertical()
                            .id_salt("commit_side")
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.changed_files(ui, true));
                    } else {
                        self.changed_files(ui, false);
                    }
                });
                column(ui, form, &mut |ui| {
                    // The button stays put; only the fields above it scroll.
                    crate::theme::edge_bar(ui, "commit_button", false, |ui| self.commit_button(ui, &mut did));
                    egui::ScrollArea::vertical().id_salt("commit_form").auto_shrink([false, false]).show(ui, |ui| self.fields(ui));
                });
                let rest = ui.available_width();
                column(ui, rest, &mut |ui| self.look_at(ui, height));
            });
        } else if full >= 660.0 {
            ui.horizontal_top(|ui| {
                let left = (full * 0.34).clamp(290.0, 400.0);
                ui.allocate_ui_with_layout(vec2(left, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(left);
                    self.side(ui, false, &mut did);
                });
                ui.add_space(6.0);
                let right = ui.available_width();
                ui.allocate_ui_with_layout(vec2(right, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(right);
                    self.look_at(ui, height);
                });
            });
        } else {
            ui.allocate_ui_with_layout(vec2(full, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(full);
                self.side(ui, true, &mut did);
            });
        }
        if let Some(result) = did {
            if let Err(e) = result {
                notify(Level::Error, format!("{e:#}"));
            }
            self.preview = None;
            self.open(&self.project.clone());
            changed = true;
        }
        changed
    }

    fn conflict_panel(&mut self, ui: &mut egui::Ui) {
        let clashing: Vec<String> = self.files.iter().filter(|f| f.conflicted).map(|f| f.path.clone()).collect();
        let mut fixed = None;
        egui::Frame::new().stroke(egui::Stroke::new(1.5, theme::WARNING)).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if clashing.is_empty() {
                ui.label(RichText::new("All conflicts are solved. Write a summary and commit to finish the merge.").color(theme::SUCCESS));
            } else {
                ui.label(RichText::new("You and a teammate changed the same files").strong().color(theme::WARNING));
                ui.label(
                    RichText::new("Pick whose version wins where you both changed the same spot (everything else from both of you is kept), or fix it by hand. Both versions are saved in .git/kiln-rescue.")
                        .color(theme::TEXT_SECONDARY),
                );
                egui::ScrollArea::vertical().id_salt("commit_conflicts").max_height(150.0).show(ui, |ui| {
                    for file in &clashing {
                        ui.add(egui::Label::new(RichText::new(file).color(theme::TEXT)).truncate()).on_hover_text(file);
                        // Text with conflict markers can be fixed in Code; art and other binary files only by picking a side.
                        let text = std::fs::read(self.project.join(file)).ok().filter(|b| vcs::is_text(b)).map(|b| String::from_utf8_lossy(&b).into_owned());
                        ui.horizontal(|ui| {
                            if crate::theme::btn(ui, "Keep mine").clicked() {
                                self.ask = Some(Danger::Side(file.clone(), "ours"));
                            }
                            if crate::theme::btn(ui, "Use theirs").clicked() {
                                self.ask = Some(Danger::Side(file.clone(), "theirs"));
                            }
                            if let Some(text) = &text {
                                let marked = vcs::has_markers(text);
                                if marked
                                    && crate::suite::reachable("code")
                                    && crate::theme::btn(ui, "Fix by hand")
                                        .on_hover_text("Open it in Code: keep what you want between the <<<<<<< and >>>>>>> lines, delete the marker lines, save")
                                        .clicked()
                                {
                                    let line = text.lines().position(|l| l.starts_with("<<<<<<< ")).unwrap_or(0);
                                    crate::modules::scripting::open_in_code(&self.project, &self.project.join(file), Some((line, 0)));
                                }
                                if crate::theme::enabled_group(
                                    ui,
                                    !marked,
                                    "The file still has conflict markers (<<<<<<<, =======, >>>>>>>)",
                                    |ui| crate::theme::btn(ui, "Mark as fixed"),
                                )
                                .inner
                                .clicked()
                                {
                                    fixed = Some(file.clone());
                                }
                            }
                        });
                    }
                });
            }
            if crate::theme::btn_any(ui, theme::danger("Cancel the merge")).on_hover_text("Go back to how things were before the pull").clicked() {
                self.ask = Some(Danger::AbortMerge);
            }
        });
        if let Some(file) = fixed {
            match vcs::mark_resolved(&self.project, &file) {
                Ok(()) => notify(Level::Success, format!("Solved {file}")),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
            self.open(&self.project.clone());
        }
    }

    /// The commit fields stay pinned at the foot; everything above them scrolls. `narrow` puts the diff there too.
    fn side(&mut self, ui: &mut egui::Ui, narrow: bool, did: &mut Option<anyhow::Result<()>>) {
        crate::theme::edge_bar(ui, "commit_foot", false, |ui| {
            egui::Frame::new().inner_margin(crate::theme::SPACE_M).show(ui, |ui| self.foot(ui, did));
        });
        egui::ScrollArea::vertical().id_salt("commit_side").auto_shrink([false, false]).show(ui, |ui| {
            self.changed_files(ui, narrow);
            if narrow {
                ui.add_space(8.0);
                self.look_at(ui, 340.0);
            }
        });
    }

    fn changed_files(&mut self, ui: &mut egui::Ui, narrow: bool) {
        let merging = self.merging;
        if merging {
            self.skip.clear();
            self.conflict_panel(ui);
        }
        let ticked = self.files.iter().filter(|f| !self.skip.contains(&f.path)).count();
        ui.horizontal(|ui| {
            let mut all = ticked == self.files.len() && ticked > 0;
            let some = ticked > 0 && !all;
            if ui
                .add_enabled(!self.files.is_empty(), crate::theme::kit::Checkbox::new(&mut all, "").indeterminate(some))
                .on_hover_text("Tick or untick every file")
                .on_disabled_hover_text("Nothing has changed")
                .changed()
            {
                self.skip = if all { Default::default() } else { self.files.iter().map(|f| f.path.clone()).collect() };
            }
            let count = self.files.len();
            ui.label(RichText::new(format!("{count} changed file{}", if count == 1 { "" } else { "s" })).strong().color(if count == 0 {
                theme::TEXT_SECONDARY
            } else {
                theme::WARNING
            }));
            if !self.files.is_empty()
                && !merging
                && theme::btn(ui, "Discard all…").on_hover_text("Put every file back to the last commit. You are asked first").clicked()
            {
                self.ask = Some(Danger::ResetAll);
            }
        });
        let mut click = None;
        let list_height = if narrow { 200.0 } else { ui.available_height() };
        egui::ScrollArea::vertical()
            .id_salt("commit_files")
            .max_height(list_height.max(90.0))
            .min_scrolled_height(90.0)
            .auto_shrink([false, false])
            .show_rows(ui, 24.0, self.files.len(), |ui, range| {
                for f in &self.files[range] {
                    ui.horizontal(|ui| {
                        ui.visuals_mut().selection.bg_fill = theme::CONTROL;
                        ui.visuals_mut().selection.stroke = egui::Stroke::new(1.0, theme::TEXT);
                        let mut on = !self.skip.contains(&f.path);
                        if ui
                            .add_enabled(!merging, crate::theme::kit::Checkbox::new(&mut on, ""))
                            .on_hover_text("Ticked files go in the commit")
                            .on_disabled_hover_text("While finishing a merge every file goes in the commit")
                            .changed()
                        {
                            if on {
                                self.skip.remove(&f.path);
                            } else {
                                self.skip.insert(f.path.clone());
                            }
                        }
                        let (c, word, colour) = match letter(f) {
                            'A' => ('+', "New file", theme::SUCCESS),
                            'D' => ('−', "Deleted", theme::DANGER),
                            '!' => ('!', "Conflict: both sides changed it", theme::DANGER),
                            'R' => ('→', "Renamed", theme::WARNING),
                            _ => ('•', "Changed", theme::WARNING),
                        };
                        ui.label(RichText::new(c.to_string()).monospace().strong().color(colour)).on_hover_text(word);
                        let (folder, name) = f.path.rsplit_once('/').map_or(("", f.path.as_str()), |(a, b)| (a, b));
                        let mut text = egui::text::LayoutJob::default();
                        let font = egui::TextStyle::Button.resolve(ui.style());
                        text.append(name, 0.0, egui::TextFormat::simple(font.clone(), theme::TEXT));
                        if !folder.is_empty() {
                            text.append(
                                folder,
                                8.0,
                                egui::TextFormat::simple(egui::FontId::proportional(crate::theme::text::SMALL), theme::TEXT_MUTED),
                            );
                        }
                        let row = ui
                            .add(crate::theme::kit::Button::selectable(self.picked.as_deref() == Some(f.path.as_str()), text).truncate())
                            .on_hover_text(&f.path);
                        if row.clicked() {
                            click = Some(f.path.clone());
                        }
                        row.context_menu(|ui| {
                            if crate::theme::btn_any(ui, RichText::new("Discard changes to this file…").color(theme::DANGER)).clicked() {
                                self.ask = Some(Danger::Discard(f.path.clone()));
                                ui.close();
                            }
                        });
                    });
                }
            });
        if let Some(path) = click {
            self.picked = Some(path);
            self.preview = None;
        }
    }

    fn foot(&mut self, ui: &mut egui::Ui, did: &mut Option<anyhow::Result<()>>) {
        self.fields(ui);
        self.commit_button(ui, did);
    }

    fn fields(&mut self, ui: &mut egui::Ui) {
        let team = crate::team::load();
        self.identity(ui, &team);
        ui.add(
            crate::theme::kit::TextEdit::singleline(&mut self.summary)
                .id(egui::Id::unique("commit_summary"))
                .desired_width(f32::INFINITY)
                .hint_text("Summary: what changed"),
        );
        ui.add(
            crate::theme::kit::TextEdit::multiline(&mut self.body)
                .id(egui::Id::unique("commit_body"))
                .desired_rows(2)
                .desired_width(f32::INFINITY)
                .hint_text("Description (optional)"),
        );
        ui.horizontal(|ui| {
            self.with.retain(|n| team.who(n).is_some() && *n != team.me);
            let others: Vec<String> = team.names().into_iter().filter(|n| *n != team.me).collect();
            if !others.is_empty() {
                let label = if self.with.is_empty() { "Co-authors".to_string() } else { format!("{} co-authors", self.with.len()) };
                crate::theme::kit::menu_button(ui, label, |ui| {
                    for name in others {
                        let mut on = self.with.contains(&name);
                        if crate::theme::kit::checkbox(ui, &mut on, &name).changed() {
                            if on {
                                self.with.push(name);
                            } else {
                                self.with.retain(|n| n != &name);
                            }
                        }
                    }
                })
                .response
                .on_hover_text("Teammates who also worked on this commit");
            }
        });
    }

    fn commit_button(&mut self, ui: &mut egui::Ui, did: &mut Option<anyhow::Result<()>>) {
        let merging = self.merging;
        let ticked = if merging { self.files.len() } else { self.files.iter().filter(|f| !self.skip.contains(&f.path)).count() };
        let conflicts = self.files.iter().filter(|f| f.conflicted).count();
        let team = crate::team::load();
        let why = if conflicts > 0 {
            "Solve the conflicts above first".to_string()
        } else if ticked == 0 {
            "Tick the files to put in the commit".to_string()
        } else if let Some(missing) = &self.unnamed {
            if team.mine().is_none() { "Set your name to commit first".to_string() } else { missing.clone() }
        } else {
            "Write a summary first".to_string()
        };
        let can = ticked > 0 && conflicts == 0 && self.unnamed.is_none() && !self.summary.trim().is_empty();
        let on = if self.branch.is_empty() { String::new() } else { format!(" to {}", self.branch) };
        let label = format!("Commit {ticked} file{}{on}", if ticked == 1 { "" } else { "s" });
        crate::theme::enabled_group(ui, can, &why, |ui| {
            if theme::primary_button(ui, "", &label, "Save the ticked files as one step in the history").clicked() {
                let message = with_people(&full_message(&self.summary, &self.body), &team, &self.with);
                match self.commit_ticked(&message) {
                    Ok(hash) => {
                        let has_remote = crate::platform::git::remote_url(&self.project, "origin").is_some();
                        let ahead = crate::platform::git::status(&self.project).map_or(0, |s| s.ahead);
                        notify(Level::Success, committed(&hash, has_remote, ahead, self.elsewhere));
                        self.summary.clear();
                        self.body.clear();
                        self.with.clear();
                        self.skip.clear();
                        *did = Some(Ok(()));
                    }
                    Err(e) => *did = Some(Err(anyhow::anyhow!("{e:#}"))),
                }
            }
        });
    }

    fn commit_ticked(&self, message: &str) -> anyhow::Result<String> {
        let p = &self.project;
        vcs::stage_all(p)?;
        if vcs::in_merge(p) {
            return vcs::finish_merge(p, message);
        }
        let done = self
            .files
            .iter()
            .filter(|f| self.skip.contains(&f.path))
            .try_for_each(|f| vcs::unstage(p, &f.path))
            .and_then(|_| vcs::commit_staged(p, message, false));
        if done.is_err() {
            for f in vcs::file_states(p).iter().filter(|f| f.staged.is_some()) {
                let _ = vcs::unstage(p, &f.path);
            }
        }
        done
    }

    fn identity(&mut self, ui: &mut egui::Ui, team: &crate::team::Team) {
        if let Some(rx) = &self.profile {
            match rx.try_recv() {
                Ok(done) => {
                    self.profile = None;
                    match done {
                        Ok(me) => {
                            let mut team = team.clone();
                            let at = team.add(me);
                            team.me = team.members[at].name.clone();
                            let saved = crate::team::set_identity(Some(&team.members[at])).and_then(|_| crate::team::store(&team));
                            match saved {
                                Err(e) => notify(Level::Error, format!("{e:#}")),
                                Ok(()) => {
                                    self.unnamed = unnamed(&self.project);
                                    notify(Level::Success, format!("Connected to GitHub as {}", team.members[at].name));
                                }
                            }
                        }
                        Err(e) => {
                            if !crate::github_login::ask_if_auth(&format!("{:#}", e)) {
                                notify(Level::Error, format!("{e:#}"));
                            }
                        }
                    }
                }
                Err(_) => ui.ctx().request_repaint_after(Duration::from_millis(250)),
            }
        }
        let mine = team.mine().cloned();
        let mut pick: Option<String> = None;
        let mut connect = false;
        let mut open_team = false;
        ui.horizontal(|ui| {
            let label = match &mine {
                Some(m) => {
                    dot(ui, m);
                    RichText::new(format!("Committing as {}", m.name)).color(theme::TEXT)
                }
                None if self.unnamed.is_some() => RichText::new("Set your name to commit").color(theme::WARNING).strong(),
                None => RichText::new("Who are you?").color(theme::WARNING).strong(),
            };
            crate::theme::kit::menu_button(ui, label, |ui| {
                for m in team.members.iter().filter(|m| !m.name.trim().is_empty()) {
                    if crate::theme::kit::selectable_label(ui, m.name == team.me, format!("I am {}", m.name)).clicked() {
                        pick = Some(m.name.clone());
                        ui.close();
                    }
                }
                if crate::theme::btn(ui, "Connect GitHub").on_hover_text("Fills in your name, e-mail and handle").clicked() {
                    connect = true;
                    ui.close();
                }
                if crate::theme::btn(ui, "Manage people…").clicked() {
                    open_team = true;
                    ui.close();
                }
            })
            .response
            .on_hover_text("Your commits carry this person's name and e-mail");
            if self.profile.is_some() {
                ui.spinner();
            }
        });
        if let Some(name) = pick {
            let mut team = team.clone();
            team.me = name;
            let saved = crate::team::set_identity(team.mine()).and_then(|_| crate::team::store(&team));
            if let Err(e) = saved {
                notify(Level::Error, format!("{e:#}"));
            }
            self.unnamed = unnamed(&self.project);
        }
        if connect || crate::github_login::ready("git_connect") {
            let token = super::net::load().token;
            if token.is_empty() {
                crate::github_login::ask_then("Sign in to fill in your name, e-mail and handle", "git_connect");
            } else {
                let (tx, rx) = mpsc::channel();
                self.profile = Some(rx);
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let _ = tx.send(super::remote::my_profile(&token));
                    ctx.request_repaint();
                });
            }
        }
        if open_team {
            crate::modules::mailbox::post("workspace", "module", "team".to_string());
        }
    }

    fn look_at(&mut self, ui: &mut egui::Ui, height: f32) {
        let file = self.picked.as_ref().and_then(|p| self.files.iter().find(|f| &f.path == p)).cloned();
        egui::Frame::new().fill(theme::BACKGROUND).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(height - 18.0);
            let Some(file) = file else {
                ui.add_space(height * 0.3);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No changes").heading().color(theme::TEXT));
                    ui.label(RichText::new("Everything is committed. Edit something and it shows up here.").color(theme::TEXT_MUTED));
                });
                return;
            };
            if self.preview.is_none() {
                self.preview = Some(look(ui.ctx(), &self.project, &file));
            }
            let rows = match &self.preview {
                Some(Preview::Diff(lines)) => diff_rows(lines),
                _ => vec![],
            };
            ui.horizontal(|ui| {
                let added = rows.iter().filter(|r| r.kind == '+').count();
                let removed = rows.iter().filter(|r| r.kind == '-').count();
                if added + removed > 0 {
                    ui.label(RichText::new(format!("{added} added")).color(theme::SUCCESS));
                    ui.label(RichText::new(format!("{removed} removed")).color(theme::DANGER));
                }
                ui.add(egui::Label::new(RichText::new(&file.path).strong().color(theme::TEXT)).truncate());
            });
            ui.separator();
            let room = height - 70.0;
            match &self.preview {
                Some(Preview::Picture(t, size)) => {
                    let s = t.size_vec2();
                    let k = (ui.available_width() / s.x).min(room / s.y).min(1.0);
                    ui.add(egui::Image::new(t).fit_to_exact_size(vec2(s.x * k, s.y * k)));
                    ui.label(RichText::new(format!("{} × {} px", size[0], size[1])).small().color(theme::TEXT_MUTED));
                }
                Some(Preview::Diff(_)) => {
                    egui::ScrollArea::both().id_salt("commit_diff").max_height(room).auto_shrink([false, false]).show_rows(
                        ui,
                        17.0,
                        rows.len(),
                        |ui, range| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for r in &rows[range] {
                                draw_row(ui, r);
                            }
                        },
                    );
                }
                Some(Preview::Text(text)) => {
                    egui::ScrollArea::both().id_salt("commit_text").max_height(room).auto_shrink([false, false]).show(ui, |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(text).monospace().size(crate::theme::text::BODY).color(theme::TEXT_SECONDARY))
                                .extend(),
                        );
                    });
                }
                Some(Preview::Note(note)) => {
                    ui.label(RichText::new(note).color(theme::TEXT_MUTED));
                }
                None => {}
            }
        });
    }

    pub(super) fn ask(&mut self, danger: Danger) {
        self.ask = Some(danger);
    }

    pub(crate) fn confirm_window(&mut self, ctx: &egui::Context) -> bool {
        let Some(danger) = self.ask.clone() else { return false };
        let (title, warning, button) = match &danger {
            Danger::Discard(file) => ("Discard changes?".to_string(), format!("{file} goes back to how it was in the last commit. New files are deleted. Kiln keeps a copy in .git/kiln-rescue."), "Discard"),
            Danger::ResetAll => ("Discard all changes?".to_string(), "Every changed file goes back to the last commit, and new files are deleted. Kiln keeps a copy of them in .git/kiln-rescue.".to_string(), "Discard everything"),
            Danger::Side(file, side) => (
                format!("Keep {} version?", if *side == "ours" { "your" } else { "their" }),
                format!("Where you both changed the same spot, {file} takes {} version. Everything else from both of you is kept, and both versions are saved in .git/kiln-rescue.", if *side == "ours" { "your" } else { "their" }),
                "Keep this version",
            ),
            Danger::AbortMerge => ("Cancel the merge?".to_string(), "The pull is undone. Anything you fixed during the merge is copied to .git/kiln-rescue.".to_string(), "Cancel the merge"),
            Danger::ResetTo { hash, subject } => (format!("Reset to {hash}?"), format!("The branch moves back to “{subject}” and the files match it (git reset --hard). Later commits leave this branch and uncommitted changes are lost."), "Reset hard"),
            Danger::Revert { hash, subject } => (format!("Revert {hash}?"), format!("A new commit is made that undoes “{subject}”. History is kept."), "Revert"),
        };
        let (mut go, mut close) = (false, false);
        let window = window::Modal::new(egui::Id::unique("commit_confirm")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading(title);
            ui.label(warning);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if crate::theme::btn_any(
                    ui,
                    RichText::new(button).color(if matches!(danger, Danger::Revert { .. }) { theme::TEXT } else { theme::DANGER }),
                )
                .clicked()
                {
                    go = true;
                }
                if crate::theme::btn(ui, "Cancel").clicked() {
                    close = true;
                }
            });
        });
        if go {
            let project = self.project.clone();
            let result = match &danger {
                Danger::Discard(file) => vcs::discard(&project, file).map(|_| "Discarded".to_string()),
                Danger::ResetAll => vcs::discard_all(&project).map(|_| "All changes discarded. Copies are in .git/kiln-rescue".to_string()),
                Danger::Side(file, side) => vcs::resolve(&project, file, side).map(|_| format!("Solved {file}")),
                Danger::AbortMerge => vcs::merge_abort(&project).map(|_| "Merge cancelled".to_string()),
                Danger::ResetTo { hash, .. } => vcs::reset_hard(&project, hash).map(|_| format!("Reset to {hash}")),
                Danger::Revert { hash, .. } => vcs::revert_commit(&project, hash).map(|new| format!("Reverted in {new}")),
            };
            match result {
                Ok(message) => notify(Level::Success, message),
                Err(e) => notify(Level::Error, format!("{e:#}")),
            }
            self.ask = None;
            self.open(&project);
            return true;
        }
        if close || window.should_close() {
            self.ask = None;
        }
        false
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/git/tabs/projects/commit/tests.rs"]
mod tests;
