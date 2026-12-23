//! The History panel: the commits of every branch as a graph. A right click on one undoes it or goes back to it.
use super::*;

impl Projects {
    pub(super) fn history_panel(&mut self, ui: &mut egui::Ui) {
        if self.repo.rows.is_empty() {
            if self.reading.is_some() {
                ui.label(egui::RichText::new("Loading…").color(theme::TEXT_MUTED));
            } else {
                theme::empty_note(ui, "star", "No commits yet", "Tick files in Changes and commit them.");
            }
            return;
        }
        let (mut undo, mut copy) = (None, None);
        let mut older = false;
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
                let (rect, hit) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), rh), egui::Sense::click(), "Commit");
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                theme::look::row(ui.painter(), rect, theme::look::State::row(false, hit.hovered()));
                let hit = hit.on_hover_text(format!("{}\nRight-click to undo or copy this commit", r.subject));
                crate::ui::menu::right_click(&hit, |ui| {
                    if crate::ui::menu::item(ui, "undo", "Revert this commit…")
                        .on_hover_text("A new commit that undoes it (git revert)")
                        .clicked()
                    {
                        undo = Some(commit::Danger::Revert { hash: r.hash.clone(), subject: r.subject.clone() });
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "undo", "Reset hard to here…")
                        .on_hover_text("Move the branch back to this commit (git reset --hard)")
                        .clicked()
                    {
                        undo = Some(commit::Danger::ResetTo { hash: r.hash.clone(), subject: r.subject.clone() });
                        ui.close();
                    }
                    if crate::ui::menu::item(ui, "duplicate", "Copy this commit to the branch you are on")
                        .on_hover_text("For a commit of another branch (git cherry-pick)")
                        .clicked()
                    {
                        copy = Some(r.hash.clone());
                        ui.close();
                    }
                    ui.separator();
                    if crate::ui::menu::item(ui, "text", "Copy hash").clicked() {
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
                let who = pa.layout_no_wrap(
                    format!("{name} · {} · {}", r.when, r.hash),
                    egui::FontId::monospace(crate::theme::text::SMALL),
                    theme::TEXT_MUTED,
                );
                let left = rect.right() - 6.0 - who.size().x;
                let room = (left - 20.0 - tx).max(30.0);
                let subject = theme::elide(pa, &r.subject, &egui::FontId::proportional(crate::theme::text::BODY), room, false);
                pa.text(
                    pos2(tx, mid),
                    egui::Align2::LEFT_CENTER,
                    subject,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    theme::TEXT,
                );
                pa.galley(pos2(left, mid - who.size().y / 2.0), who, theme::TEXT_MUTED);
                if let Some(m) = person {
                    pa.circle_filled(pos2(left - 9.0, mid), 4.5, Color32::from_rgb(m.colour[0], m.colour[1], m.colour[2]));
                }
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
