//! What changed in the selected file: a picture, or its lines before and after.
use super::Commit;
use super::ask::Danger;
use crate::project::repo::vcs::{self, FileState};
use crate::theme::{self, size};
use crate::ui::background::{self, Pending, SLOW};
use eframe::egui::{self, Color32, RichText, vec2};
use std::{path::Path, time::Instant};

/// One line of a diff.
const LINE_H: f32 = 17.0;
/// Where a line number ends, and where the text starts in the side by side view.
const NUMBER_END: f32 = 36.0;
const PAIR_GUTTER: f32 = 46.0;
/// The most lines of a diff that are shown.
const MOST_LINES: usize = 20_000;
/// Longer files are not read for the diff.
const MOST_BYTES: u64 = 1_500_000;

/// The selected file as the work area shows it, read in the background.
#[derive(Default)]
pub(super) struct Shown {
    /// The selected file, and when that was.
    of: Option<(String, Instant)>,
    preview: Option<Preview>,
    /// `preview` is still the one of the file before, so that nothing flickers while this one is read.
    last: bool,
    pub reading: Option<Pending<Preview>>,
    /// The file may have changed since it was read.
    old: bool,
}

impl Shown {
    /// Reads the file again; what is on screen stays until then.
    pub fn again(&mut self) {
        self.old = true;
    }

    pub fn arrived(&mut self, preview: Option<Preview>) {
        self.last = false;
        self.preview = Some(preview.unwrap_or_else(|| Preview::Note("This file could not be shown".into())));
    }

    fn follow(&mut self, ctx: &egui::Context, project: &Path, file: &FileState, merging: bool) {
        if self.of.as_ref().is_none_or(|(of, _)| *of != file.path) {
            let preview = self.preview.take();
            *self =
                Shown { of: Some((file.path.clone(), Instant::now())), last: preview.is_some(), preview, old: true, ..Default::default() };
        }
        if let Some(preview) = background::done(&mut self.reading) {
            self.arrived(preview);
        }
        if self.old && self.reading.is_none() {
            self.old = false;
            let (ctx, project, file) = (ctx.clone(), project.to_path_buf(), file.clone());
            self.reading = Some(background::start(move || look(&ctx, &project, &file, merging)));
        }
    }

    /// Whether the file is taking long, with nothing of it on screen yet.
    fn slow(&mut self, ctx: &egui::Context) -> bool {
        let Some((_, since)) = self.of.as_ref().filter(|_| self.last || self.preview.is_none()) else { return false };
        ctx.request_repaint_after(SLOW);
        let slow = since.elapsed() >= SLOW;
        if slow && std::mem::take(&mut self.last) {
            self.preview = None;
        }
        slow
    }
}

pub(super) enum Preview {
    Picture(egui::TextureHandle, [usize; 2]),
    Diff(Diff),
    Text(String),
    Note(String),
}

/// The changes of a file, ready to draw.
pub(super) struct Diff {
    rows: Vec<DiffRow>,
    /// The rows side by side, by their place in `rows`.
    pairs: Vec<(Option<usize>, Option<usize>)>,
    /// Lines added and removed, also those past the cut.
    added: usize,
    removed: usize,
    cut: bool,
}

impl Diff {
    fn of(patch: &str) -> Diff {
        let changed = |mark: char| patch.lines().skip_while(|l| !l.starts_with("@@")).filter(|l| l.starts_with(mark)).count();
        let shown: Vec<String> = patch.lines().take(MOST_LINES).map(String::from).collect();
        let rows = diff_rows(&shown);
        Diff { pairs: side_by_side(&rows), rows, added: changed('+'), removed: changed('-'), cut: patch.lines().nth(MOST_LINES).is_some() }
    }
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

/// The rows as pairs of an old and a new line, by their place in `rows`: what was removed stands beside what came instead.
pub(super) fn side_by_side(rows: &[DiffRow]) -> Vec<(Option<usize>, Option<usize>)> {
    let mut pairs = vec![];
    let mut i = 0;
    while i < rows.len() {
        let run = |from: usize, kind: char| from + rows[from..].iter().take_while(|r| r.kind == kind).count();
        let gone = run(i, '-');
        let came = run(gone, '+');
        if came == i {
            pairs.push((Some(i), Some(i)));
            i += 1;
            continue;
        }
        let at = |k: usize, end: usize| (k < end).then_some(k);
        pairs.extend((0..(gone - i).max(came - gone)).map(|k| (at(i + k, gone), at(gone + k, came))));
        i = came;
    }
    pairs
}

fn text_of(ui: &egui::Ui, row: &DiffRow) -> std::sync::Arc<egui::Galley> {
    let ink = match row.kind {
        '+' | '-' => theme::TEXT,
        '@' => theme::TEXT_MUTED,
        _ => theme::TEXT_SECONDARY,
    };
    ui.painter().layout_no_wrap(row.text.clone(), egui::FontId::monospace(crate::theme::text::BODY), ink)
}

/// One line in `rect`: `numbers` with the place of each, then the text behind `gutter`.
fn draw_line(
    paint: &egui::Painter,
    rect: egui::Rect,
    row: &DiffRow,
    text: std::sync::Arc<egui::Galley>,
    numbers: &[(Option<u32>, f32)],
    gutter: f32,
) {
    let fill = match row.kind {
        '+' => theme::a(theme::SUCCESS, 30),
        '-' => theme::a(theme::DANGER, 30),
        '@' => theme::DOCK,
        _ => Color32::TRANSPARENT,
    };
    paint.rect_filled(rect, 0.0, fill);
    let at = rect.left_top() + vec2(gutter, (LINE_H - text.size().y) / 2.0);
    if let Some((from, to)) = row.changed.filter(|(a, b)| b > a) {
        let a = text.pos_from_cursor(egui::text::CCursor::new(from));
        let b = text.pos_from_cursor(egui::text::CCursor::new(to));
        let strong = if row.kind == '+' { theme::SUCCESS } else { theme::DANGER };
        paint.rect_filled(
            egui::Rect::from_min_max(at + vec2(a.min.x, 1.0), at + vec2(b.min.x.max(a.min.x + 3.0), 16.0)),
            2.0,
            theme::a(strong, 90),
        );
    }
    for (n, x) in numbers {
        if let Some(n) = n {
            paint.text(
                rect.left_center() + vec2(*x, 0.0),
                egui::Align2::RIGHT_CENTER,
                n,
                egui::FontId::monospace(crate::theme::text::SMALL),
                theme::TEXT_MUTED,
            );
        }
    }
    paint.galley(at, text, theme::TEXT);
}

fn draw_row(ui: &mut egui::Ui, row: &DiffRow) {
    let text = text_of(ui, row);
    let gutter = 84.0;
    let width = (gutter + text.size().x + 12.0).max(ui.available_width());
    let (rect, _) = ui.allocate_exact_size(vec2(width, LINE_H), egui::Sense::hover());
    draw_line(ui.painter(), rect, row, text, &[(row.old, NUMBER_END), (row.new, 74.0)], gutter);
}

fn look(ctx: &egui::Context, project: &Path, file: &FileState, merging: bool) -> Preview {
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
    if length > MOST_BYTES {
        return Preview::Note(format!("A large file ({:.1} MB), not shown", length as f64 / 1_048_576.0));
    }
    if file.conflicted {
        let [ours, theirs] = vcs::versions(merging).map(|v| v.button);
        return match std::fs::read(&full) {
            Ok(bytes) if !bytes.contains(&0) => Preview::Text(format!(
                "Both versions are below, between the <<<<<<< and >>>>>>> lines.\nPick one with “{ours}” or “{theirs}”.\n\n{}",
                String::from_utf8_lossy(&bytes)
            )),
            _ => Preview::Note(format!("Pick “{ours}” or “{theirs}” for this file")),
        };
    }
    // git calls a file binary when it has a NUL, too.
    let bytes = std::fs::read(&full).ok();
    if bytes.as_ref().is_some_and(|b| b.contains(&0)) {
        return Preview::Note(format!("Not a text file ({length} bytes)"));
    }
    let patch = match vcs::diff(project, &file.path, file.from.as_deref()) {
        Ok(patch) => patch,
        Err(e) => return Preview::Note(format!("git could not compare this file: {e:#}")),
    };
    if patch.lines().any(|l| l.starts_with("@@")) {
        return Preview::Diff(Diff::of(&patch));
    }
    if let Some(from) = &file.from {
        return Preview::Note(format!("Renamed from {from}. The text is the same"));
    }
    match bytes {
        Some(bytes) if bytes.is_empty() => Preview::Note("This file is empty".into()),
        Some(_) => Preview::Note("The text is the same. Its line endings or permissions changed".into()),
        None => Preview::Note("This file was deleted".into()),
    }
}

/// One line of the diff side by side: the old text at the left, the new at the right, each cut at its half.
fn draw_pair(ui: &mut egui::Ui, old: Option<&DiffRow>, new: Option<&DiffRow>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_H), egui::Sense::hover());
    let left = egui::Rect::from_min_max(rect.min, rect.center_bottom());
    let right = egui::Rect::from_min_max(rect.center_top(), rect.max);
    for (at, row, number) in [(left, old, old.and_then(|r| r.old)), (right, new, new.and_then(|r| r.new))] {
        let Some(row) = row else { continue };
        let paint = ui.painter().with_clip_rect(at.intersect(ui.clip_rect()));
        draw_line(&paint, at, row, text_of(ui, row), &[(number, NUMBER_END)], PAIR_GUTTER);
    }
}

impl Commit {
    /// The selected file, filling `ui`: its counts, name and Discard on one row, then what changed in it.
    pub(in crate::modules::git::tabs::projects) fn look_at(&mut self, ui: &mut egui::Ui) {
        let file = self.picked.as_ref().and_then(|p| self.files.iter().find(|f| &f.path == p)).cloned();
        egui::Frame::new().fill(theme::BACKGROUND).inner_margin(egui::Margin::same(size::INSET as i8)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            let Some(file) = file else {
                ui.add_space(ui.available_height() * 0.3);
                if let Some(why) = &self.look.trouble {
                    let next = "Kiln tries again by itself. Run “git status” in the project's folder to see more.";
                    theme::empty_note(ui, "warning", "git could not read this project", &format!("{why}\n{next}"));
                    return;
                }
                if !self.known {
                    ui.vertical_centered(|ui| ui.label(RichText::new("Loading…").color(theme::TEXT_MUTED)));
                    return;
                }
                theme::empty_note(ui, "check", "No changes", "Everything is committed. Edit something and it shows up here.");
                return;
            };
            if self.drafts.contains_key(&file.path) {
                self.fix_editor(ui, &file.path);
                return;
            }
            self.shown.follow(ui.ctx(), &self.project, &file, self.look.merging);
            let slow = self.shown.slow(ui.ctx());
            self.look_head(ui, &file);
            ui.separator();
            match &self.shown.preview {
                Some(Preview::Picture(picture, pixels)) => {
                    let s = picture.size_vec2();
                    // One line under the picture says how large it is.
                    let room = ui.available_height() - size::ROW;
                    let k = (ui.available_width() / s.x).min(room / s.y).clamp(0.0, 1.0);
                    ui.add(egui::Image::new(picture).fit_to_exact_size(s * k));
                    ui.label(RichText::new(format!("{} × {} px", pixels[0], pixels[1])).small().color(theme::TEXT_MUTED));
                }
                Some(Preview::Diff(diff)) => {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let count = if self.side_by_side { diff.pairs.len() } else { diff.rows.len() };
                    crate::theme::bars_beside(ui);
                    let scroll = egui::ScrollArea::both().id_salt("commit_diff").auto_shrink([false, false]);
                    scroll.show_rows(ui, LINE_H, count, |ui, range| {
                        for i in range {
                            if self.side_by_side {
                                let (old, new) = diff.pairs[i];
                                draw_pair(ui, old.map(|k| &diff.rows[k]), new.map(|k| &diff.rows[k]));
                            } else {
                                draw_row(ui, &diff.rows[i]);
                            }
                        }
                    });
                }
                Some(Preview::Text(text)) => {
                    crate::theme::bars_beside(ui);
                    egui::ScrollArea::both().id_salt("commit_text").auto_shrink([false, false]).show(ui, |ui| {
                        let text = RichText::new(text).monospace().size(theme::text::BODY).color(theme::TEXT_SECONDARY);
                        ui.add(egui::Label::new(text).extend());
                    });
                }
                Some(Preview::Note(note)) => {
                    ui.label(RichText::new(note).color(theme::TEXT_MUTED));
                }
                None if slow => drop(ui.label(RichText::new("Loading…").color(theme::TEXT_MUTED))),
                None => {}
            }
        });
    }

    fn look_head(&mut self, ui: &mut egui::Ui, file: &FileState) {
        let line = vec2(ui.available_width(), size::CONTROL);
        ui.allocate_ui_with_layout(line, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // During a merge the file is settled in the list of conflicts instead.
            let discard =
                |ui: &mut egui::Ui| theme::quiet_button(ui, "Discard…", "Put this file back to the last commit. You are asked first");
            if !self.look.merging && theme::enabled_group(ui, !self.busy(), super::BUSY, discard).inner.clicked() {
                self.ask = Some(Danger::Discard(file.path.clone()));
            }
            if matches!(self.shown.preview, Some(Preview::Diff(_))) {
                theme::icon_toggle(ui, &mut self.side_by_side, "columns", "Side by side: the old text at the left, the new at the right");
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if let Some(Preview::Diff(diff)) = &self.shown.preview {
                    ui.label(RichText::new(format!("{} added", diff.added)).color(theme::SUCCESS));
                    ui.label(RichText::new(format!("{} removed", diff.removed)).color(theme::DANGER));
                    if diff.cut {
                        ui.label(RichText::new(format!("The first {MOST_LINES} lines")).color(theme::WARNING));
                    }
                }
                ui.add(egui::Label::new(RichText::new(&file.path).strong().color(theme::TEXT)).truncate());
            });
        });
    }
}
