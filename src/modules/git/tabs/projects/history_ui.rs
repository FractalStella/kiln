//! The History panel: the commits of every branch as a graph. A right click on one undoes it or goes back to it.
use super::*;

/// The columns at the end of a row: who, the hash and when.
const WHO_W: f32 = 130.0;
const HASH_W: f32 = 64.0;
const WHEN_W: f32 = 84.0;
/// Narrower rows say only when, so the subject stays readable.
const ROOM_FOR_COLUMNS: f32 = 560.0;
/// The disc of somebody who is not in the team.
const OUTSIDER: [u8; 3] = [theme::TEXT_MUTED.r(), theme::TEXT_MUTED.g(), theme::TEXT_MUTED.b()];
/// The disc of a person in a row.
const AVATAR: f32 = size::ICON;

impl Projects {
    pub(super) fn history_panel(&mut self, ui: &mut egui::Ui) {
        let part = self.open_project().is_some_and(|p| p.larger.is_some());
        if self.repo.rows.is_empty() {
            if self.reading.is_some() {
                ui.label(egui::RichText::new("Loading…").color(theme::TEXT_MUTED));
            } else {
                let title = if part { "No commits for this project yet" } else { "No commits yet" };
                theme::empty_note(ui, "empty", title, "Tick files in Changes and commit them.");
            }
            return;
        }
        if part {
            let say = "Only the commits that changed this project's folder";
            ui.label(egui::RichText::new(say).size(theme::text::SMALL).color(theme::TEXT_MUTED));
        }
        let (mut undo, mut copy) = (None, None);
        let mut older = false;
        let too_wide = self.open_project().and_then(Project::too_wide);
        let off = too_wide.as_deref().or(self.commit.busy().then_some(commit::BUSY));
        let (on, off) = (off.is_none(), off.unwrap_or_default());
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let lw = 14.0;
            let rh = 24.0;
            let gw = self
                .repo
                .rows
                .iter()
                .map(|r| r.below.iter().chain(&r.above).chain(&r.parents).copied().max().unwrap_or(0).max(r.col))
                .max()
                .unwrap_or(0) as f32
                * lw
                + 26.0;
            let team = crate::team::load();
            for r in &self.repo.rows {
                let (rect, hit) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), rh), egui::Sense::click(), &r.subject);
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                theme::look::row(ui.painter(), rect, theme::look::State::row(false, hit.hovered()));
                let hit = hit
                    .on_hover_text(format!("{}\n{}, {}, {}\nRight-click to undo or copy this commit", r.subject, r.author, r.when, r.hash));
                crate::ui::menu::right_click(&hit, |ui| {
                    if crate::ui::menu::item_if(ui, on, "undo", "Revert this commit…")
                        .on_hover_text("A new commit that undoes it (git revert)")
                        .on_disabled_hover_text(off)
                        .clicked()
                    {
                        undo = Some(commit::Danger::Revert { hash: r.hash.clone(), subject: r.subject.clone() });
                        ui.close();
                    }
                    if crate::ui::menu::item_if(ui, on, "reset", "Reset hard to here…")
                        .on_hover_text("Move the branch back to this commit (git reset --hard)")
                        .on_disabled_hover_text(off)
                        .clicked()
                    {
                        undo = Some(commit::Danger::ResetTo { hash: r.hash.clone(), subject: r.subject.clone() });
                        ui.close();
                    }
                    if crate::ui::menu::item_if(ui, on, "copy", "Copy this commit to the branch you are on")
                        .on_hover_text("For a commit of another branch (git cherry-pick)")
                        .on_disabled_hover_text(off)
                        .clicked()
                    {
                        copy = Some(r.hash.clone());
                        ui.close();
                    }
                    ui.separator();
                    if crate::ui::menu::item(ui, "copy", "Copy hash").clicked() {
                        ui.ctx().copy_text(r.hash.clone());
                        ui.close();
                    }
                });
                let pa = ui.painter();
                let x = |c: usize| rect.left() + 10.0 + c as f32 * lw;
                let (top, mid, bot) = (rect.top(), rect.center().y, rect.bottom());
                for &c in &r.above {
                    if c != r.col && !r.merges.contains(&c) && r.below.contains(&c) {
                        pa.line_segment([pos2(x(c), top), pos2(x(c), bot)], Stroke::new(1.5, lane_col(c)));
                    }
                }
                if r.above.contains(&r.col) {
                    pa.line_segment([pos2(x(r.col), top), pos2(x(r.col), mid)], Stroke::new(1.5, lane_col(r.col)));
                }
                for &m in &r.merges {
                    pa.line_segment([pos2(x(m), top), pos2(x(r.col), mid)], Stroke::new(1.5, lane_col(m)));
                }
                for &c in &r.parents {
                    pa.line_segment([pos2(x(r.col), mid), pos2(x(c), bot)], Stroke::new(1.5, lane_col(c)));
                }
                pa.circle_filled(pos2(x(r.col), mid), 4.0, lane_col(r.col));
                let mut tx = rect.left() + gw;
                for n in &r.refs {
                    let g = pa.layout_no_wrap(n.clone(), egui::FontId::proportional(crate::theme::text::SMALL), theme::TEXT);
                    let br = Rect::from_min_size(pos2(tx, mid - 9.0), g.size() + vec2(10.0, 4.0));
                    pa.rect_filled(br, 3.0, theme::CONTROL);
                    pa.galley(br.min + vec2(5.0, 2.0), g, theme::TEXT);
                    tx = br.right() + 5.0;
                }
                let person = team.who(&r.email).or_else(|| team.who(&r.author));
                let name = match person {
                    Some(m) if m.name == team.me => "You",
                    Some(m) => m.name.as_str(),
                    None => r.author.as_str(),
                };
                let small = egui::FontId::proportional(theme::text::SMALL);
                let wide = rect.width() >= ROOM_FOR_COLUMNS;
                let when_x = rect.right() - WHEN_W;
                pa.text(pos2(when_x, mid), egui::Align2::LEFT_CENTER, &r.when, small.clone(), theme::TEXT_MUTED);
                let mut end = when_x;
                if wide {
                    let mono = egui::FontId::monospace(theme::text::SMALL);
                    pa.text(pos2(when_x - HASH_W, mid), egui::Align2::LEFT_CENTER, &r.hash, mono, theme::TEXT_MUTED);
                    end = when_x - HASH_W - WHO_W;
                    let colour = person.map_or(OUTSIDER, |m| m.colour);
                    crate::ui::avatar::paint(pa, pos2(end + AVATAR / 2.0, mid), AVATAR, person.map_or(&r.author, |m| &m.name), colour);
                    let name_x = end + AVATAR + size::GAP_S;
                    let shown = theme::elide(pa, name, &small, when_x - HASH_W - size::GAP_M - name_x, false);
                    pa.text(pos2(name_x, mid), egui::Align2::LEFT_CENTER, shown, small, theme::TEXT_SECONDARY);
                }
                let font = egui::FontId::proportional(theme::text::BODY);
                let subject = theme::elide(pa, &r.subject, &font, (end - size::GAP_M - tx).max(0.0), false);
                pa.text(pos2(tx, mid), egui::Align2::LEFT_CENTER, subject, font, theme::TEXT);
            }

            // Fewer than asked for means that this is all of them.
            if self.repo.rows.len() >= self.commits_shown {
                older = theme::btn(ui, "Show older commits").clicked();
            }
        });
        if older {
            self.commits_shown += COMMITS_SHOWN;
            self.read_repo();
        }
        if let Some(danger) = undo {
            self.commit.ask(danger);
        }
        if let Some(hash) = copy {
            self.acts.push(Act::CopyCommit(hash));
        }
    }
}
