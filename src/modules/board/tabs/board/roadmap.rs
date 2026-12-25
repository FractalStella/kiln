use super::*;

const DAY_MIN: f32 = 8.0;
const DAY_MAX: f32 = 80.0;
const LABEL: f32 = 280.0;
const ROW: f32 = 28.0;
const HEAD: f32 = 36.0;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Grab {
    Move,
    Start,
    End,
}
#[derive(Clone, Copy)]
pub(super) struct Held {
    pub id: u32,
    pub grab: Grab,
    pub from_x: f32,
    pub start: i64,
    pub due: i64,
    /// Where the bar is now: the card gets these dates when it is let go.
    pub now: (i64, i64),
}

/// How the roadmap of one board stands on one side of the view.
pub(super) struct Roadmap {
    pub day: f32,
    pub held: Option<Held>,
    pub centred: bool,
    /// Overdue cards scrolled out of sight, as counted by the last frame.
    pub late_unseen: usize,
    /// The Today button was pressed.
    pub to_today: bool,
}
impl Default for Roadmap {
    fn default() -> Self {
        Roadmap { day: 24.0, held: None, centred: false, late_unseen: 0, to_today: false }
    }
}
// Where the view opens: on the dated cards, zoomed out if that is what shows them all, else on today.
pub(super) fn opening(dated: Option<(i64, i64)>, today: i64, day: f32, room: f32) -> (i64, f32) {
    let Some((a, z)) = dated else { return (today - 5, day) };
    let fit = room / (z - a + 5) as f32;
    if fit < DAY_MIN { (today - 5, day) } else { (a - 2, day.min(fit)) }
}
pub(super) fn dragged(grab: Grab, start: i64, due: i64, by: i64) -> (i64, i64) {
    match grab {
        Grab::Move => (start + by, due + by),
        Grab::Start => ((start + by).min(due), due),
        Grab::End => (start, (due + by).max(start)),
    }
}

/// Writes the dates of a bar that was moved or stretched. A card with one date keeps the other one empty, unless that end
/// was drawn out.
pub(super) fn set_dates(c: &mut Card, grab: Grab, (start, due): (i64, i64)) {
    let (has_start, has_due) = (days(&c.start).is_some(), days(&c.due).is_some());
    let both = has_start && has_due;
    if both || grab == Grab::Start || grab == Grab::Move && has_start {
        c.start = ymd(start);
    }
    if both || grab == Grab::End || grab == Grab::Move && has_due {
        c.due = ymd(due);
    }
}

impl Board {
    pub(super) fn roadmap_view(&mut self, ui: &mut egui::Ui, b: usize, pane: usize, f: &Flt, acts: &mut Vec<Act>) {
        let mut road = self.roadmap.remove(&(pane, b)).unwrap_or_default();
        let bd = &self.doc.boards[b];
        let blocked = blocked_set(bd);
        let mut dated: Vec<(u32, i64, i64)> = vec![];
        let mut undated: Vec<u32> = vec![];
        for col in &bd.columns {
            for c in col.cards.iter().filter(|c| shows(f, bd, col, c, &blocked)) {
                match crate::ui::date::span(&c.start, &c.due) {
                    Some((a, z)) => dated.push((c.id, a, z)),
                    None => undated.push(c.id),
                }
            }
        }
        dated.sort_by_key(|x| (x.1, x.2, x.0));
        let today = days(&f.today).unwrap_or(0);
        let first = dated.iter().map(|x| x.1).min().unwrap_or(today).min(today) - 14;
        let last = dated.iter().map(|x| x.2).max().unwrap_or(today).max(today) + 60;
        let last = last.min(first + 1500);
        let mut open_on = None;
        if !road.centred {
            let span = dated.iter().map(|x| x.1).min().zip(dated.iter().map(|x| x.2).max());
            let (from, day) = opening(span, today, road.day, ui.available_width() - LABEL);
            road.day = day;
            open_on = Some(from);
        }
        if std::mem::take(&mut road.to_today) {
            open_on = Some(today - 5);
        }
        let late_unseen = road.late_unseen;
        ui.horizontal(|ui| {
            if late_unseen > 0 {
                let words = crate::util::text::pl(format!("{late_unseen} overdue card(s) out of view"));
                ui.label(egui::RichText::new(words).color(theme::DANGER));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::theme::btn(ui, "Today").clicked() {
                    road.to_today = true;
                    ui.ctx().request_repaint();
                }
                ui.spacing_mut().slider_width = 110.0;
                ui.add(crate::theme::kit::Slider::new(&mut road.day, DAY_MIN..=DAY_MAX).show_value(false)).on_hover_text("Zoom");
                ui.label(egui::RichText::new("Zoom").small().color(theme::TEXT_MUTED));
            });
        });
        let day = road.day;
        let width = LABEL + (last - first + 1) as f32 * day;
        let mut change: Option<(u32, Grab, (i64, i64))> = None;
        let mut schedule: Option<(u32, i64)> = None;
        let held = road.held;
        crate::theme::bars_beside(ui);
        let mut area = egui::ScrollArea::both()
            .id_salt(("board_roadmap", pane, b))
            .auto_shrink([false, false])
            .scroll_source(egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Never, ..Default::default() });
        if let Some(from) = open_on {
            road.centred = true;
            area = area.horizontal_scroll_offset(((from - first) as f32 * day).max(0.0));
        }
        let mut unseen = 0;
        let order: Vec<u32> = dated.iter().map(|x| x.0).chain(undated.iter().copied()).collect();
        area.show_viewport(ui, |ui, seen| {
            let rows = dated.len() + if undated.is_empty() { 0 } else { undated.len() + 1 };
            let (all, _) = ui.allocate_exact_size(vec2(width, HEAD + rows as f32 * ROW + 20.0), egui::Sense::hover());
            let p = ui.painter_at(ui.clip_rect());
            // Everything on the day grid is clipped to the right of the names.
            let mut grid = ui.clip_rect();
            grid.min.x = all.min.x + seen.min.x + LABEL;
            let g = ui.painter_at(grid);
            let x_of = |d: i64| all.min.x + LABEL + (d - first) as f32 * day;
            let y_of = |row: usize| all.min.y + HEAD + row as f32 * ROW;
            for d in first..=last {
                let x = x_of(d);
                if x + day < ui.clip_rect().left() || x > ui.clip_rect().right() {
                    continue;
                }
                if (d + 3).rem_euclid(7) >= 5 {
                    g.rect_filled(
                        Rect::from_min_size(pos2(x, all.min.y + HEAD), vec2(day, all.height() - HEAD)),
                        0.0,
                        theme::BAR.gamma_multiply(0.7),
                    );
                }
                if (d + 3).rem_euclid(7) == 0 {
                    g.line_segment([pos2(x, all.min.y + HEAD), pos2(x, all.max.y)], Stroke::new(1.0, theme::SEPARATOR.gamma_multiply(0.6)));
                }
            }
            let mut bars: HashMap<u32, Rect> = HashMap::new();
            for (row, (id, a, z)) in dated.iter().enumerate() {
                let (a, z) = held.filter(|h| h.id == *id).map_or((*a, *z), |h| h.now);
                bars.insert(*id, Rect::from_min_max(pos2(x_of(a), y_of(row) + 5.0), pos2(x_of(z + 1) - 1.0, y_of(row) + ROW - 5.0)));
            }
            for col in &bd.columns {
                for c in col.cards.iter() {
                    for waiting in &c.blocks {
                        let (Some(from), Some(to)) = (bars.get(&c.id), bars.get(waiting)) else { continue };
                        let late = to.left() < from.right() && col.state < 3;
                        let colour = if late { theme::DANGER } else { theme::TEXT_MUTED };
                        let (s, e) = (from.right_center(), to.left_center());
                        let mid = pos2((s.x + 8.0).max(e.x - 12.0).min(s.x + 8.0), s.y);
                        g.add(egui::Shape::line(
                            vec![
                                s,
                                mid,
                                pos2(mid.x, e.y - ROW * 0.5 * (e.y - s.y).signum()),
                                pos2(e.x - 10.0, e.y - ROW * 0.5 * (e.y - s.y).signum()),
                                pos2(e.x - 10.0, e.y),
                                e,
                            ],
                            Stroke::new(if late { 2.0 } else { 1.2 }, colour),
                        ));
                        g.add(egui::Shape::convex_polygon(vec![e, e + vec2(-6.0, -4.0), e + vec2(-6.0, 4.0)], colour, Stroke::NONE));
                    }
                }
            }
            for (row, (id, a, z)) in dated.iter().enumerate() {
                let Some(c) = card(bd, *id) else { continue };
                let Some(bar) = bars.get(id).copied() else { continue };
                let Some(col) = find(bd, *id).map(|(ci, _)| &bd.columns[ci]) else { continue };
                let resp = ui.interact(
                    bar.expand2(vec2(3.0, 0.0)),
                    egui::Id::unique(("roadmap_bar", pane, b, *id)),
                    egui::Sense::click_and_drag(),
                );
                let near = |x: f32| resp.hover_pos().is_some_and(|q| (q.x - x).abs() < 7.0);
                let grab = if near(bar.left()) && bar.width() > 16.0 {
                    Grab::Start
                } else if near(bar.right()) {
                    Grab::End
                } else {
                    Grab::Move
                };
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(if grab == Grab::Move { egui::CursorIcon::Grab } else { egui::CursorIcon::ResizeHorizontal });
                }
                if resp.drag_started()
                    && let Some(q) = ui.input(|i| i.pointer.press_origin())
                {
                    let grab = if (q.x - bar.left()).abs() < 7.0 && bar.width() > 16.0 {
                        Grab::Start
                    } else if (q.x - bar.right()).abs() < 7.0 {
                        Grab::End
                    } else {
                        Grab::Move
                    };
                    road.held = Some(Held { id: *id, grab, from_x: q.x, start: *a, due: *z, now: (*a, *z) });
                }
                if let Some(h) = held.filter(|h| h.id == *id)
                    && resp.dragged()
                    && let Some(q) = resp.interact_pointer_pos()
                {
                    let now = dragged(h.grab, h.start, h.due, ((q.x - h.from_x) / day).round() as i64);
                    if now != h.now {
                        road.held = Some(Held { now, ..h });
                        ui.ctx().request_repaint();
                    }
                }
                if resp.drag_stopped()
                    && let Some(h) = road.held.take()
                    && h.now != (h.start, h.due)
                {
                    change = Some((*id, h.grab, h.now));
                }
                let done = col.state >= 3;
                let late = !done && *z < today;
                let picked = self.pb == b && self.picked.contains(id);
                let fill = rgb(col.color).gamma_multiply(if done { 0.35 } else { 0.8 });
                let below_head = grid.with_min_y(grid.top() + HEAD);
                if late && !below_head.intersects(bar) {
                    unseen += 1;
                }
                g.rect_filled(bar, 5.0, fill);
                if c.checks.iter().any(|k| k.0) {
                    let share = c.checks.iter().filter(|k| k.0).count() as f32 / c.checks.len() as f32;
                    g.rect_filled(
                        Rect::from_min_size(pos2(bar.left(), bar.bottom() - 3.0), vec2(bar.width() * share, 3.0)),
                        1.0,
                        theme::SUCCESS,
                    );
                }
                if picked || late || blocked.contains(id) {
                    g.rect_stroke(
                        bar,
                        5.0,
                        Stroke::new(if picked { 2.0 } else { 1.5 }, if picked { theme::ACCENT } else { theme::DANGER }),
                        egui::StrokeKind::Outside,
                    );
                }
                let label_x = all.min.x + seen.min.x;
                let label = Rect::from_min_size(pos2(label_x, y_of(row)), vec2(LABEL - 4.0, ROW));
                let title = crate::theme::kit::name(
                    ui,
                    ui.interact(label, egui::Id::unique(("roadmap_label", pane, b, *id)), egui::Sense::click()),
                    "Card",
                );
                if resp.clicked() || title.clicked() {
                    acts.push(Act::Pick(b, *id, ui.input(|i| i.modifiers), order.clone()));
                }
                let text = format!("{}  {}", key(bd, *id), c.title);
                let tip = format!(
                    "{}\n{} → {}  ({}){}{}",
                    c.title,
                    ymd(*a),
                    ymd(*z),
                    crate::util::text::pl(format!("{} day(s)", z - a + 1)),
                    waits_for(bd, *id).map_or(String::new(), |w| format!("\nWaits for {w}")),
                    if c.blocks.is_empty() {
                        String::new()
                    } else {
                        format!("\nBlocks {}", c.blocks.iter().map(|x| key(bd, *x)).collect::<Vec<_>>().join(", "))
                    }
                );
                if resp.secondary_clicked() || title.secondary_clicked() {
                    acts.push(Act::PickIfNot(b, *id));
                }
                let one = card::alone(self.pb == b, &self.picked, *id);
                let resp = resp.on_hover_text(&tip);
                for r in [&resp, &title] {
                    crate::ui::menu::right_click(r, |ui| card_menu(ui, &self.doc.boards, b, one, acts));
                }
                p.rect_filled(label, 0.0, theme::BACKGROUND);
                if picked || title.hovered() {
                    p.rect_filled(label, 4.0, if picked { theme::SELECTED } else { theme::DOCK });
                }
                let mut left = label.left() + theme::size::GAP_M;
                if blocked.contains(id) {
                    let mark = pos2(left + theme::size::BADGE / 2.0, label.center().y);
                    theme::glyph_sized(&p, "warning", mark, theme::DANGER, theme::size::BADGE);
                    left += theme::size::BADGE + theme::size::GAP_S;
                }
                theme::text_fit(
                    &p,
                    pos2(left, label.center().y),
                    egui::Align2::LEFT_CENTER,
                    &text,
                    egui::FontId::proportional(crate::theme::text::BODY),
                    if done { theme::TEXT_MUTED } else { theme::TEXT },
                    label.right() - left - theme::size::GAP_M,
                    false,
                );
                title.on_hover_text(tip);
            }
            if !undated.is_empty() {
                let top = dated.len();
                let label_x = all.min.x + seen.min.x;
                p.text(
                    pos2(label_x + 8.0, y_of(top) + ROW * 0.5),
                    egui::Align2::LEFT_CENTER,
                    "No dates yet: click a day on its row to schedule it",
                    egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                    theme::TEXT_MUTED,
                );
                for (k, id) in undated.iter().enumerate() {
                    let Some(c) = card(bd, *id) else { continue };
                    let y = y_of(top + 1 + k);
                    let lane = ui.interact(
                        Rect::from_min_max(pos2(label_x + LABEL, y), pos2(all.max.x, y + ROW)),
                        egui::Id::unique(("roadmap_lane", pane, b, *id)),
                        egui::Sense::click(),
                    );
                    if let Some(q) = lane.hover_pos() {
                        let d = first + ((q.x - x_of(first)) / day).floor() as i64;
                        g.rect_filled(
                            Rect::from_min_size(pos2(x_of(d), y + 5.0), vec2(day - 1.0, ROW - 10.0)),
                            4.0,
                            theme::ACCENT.gamma_multiply(0.4),
                        );
                        if lane.clicked() {
                            schedule = Some((*id, d));
                        }
                    }
                    let label = Rect::from_min_size(pos2(label_x, y), vec2(LABEL - 4.0, ROW));
                    let title = crate::theme::kit::name(
                        ui,
                        ui.interact(label, egui::Id::unique(("roadmap_undated", pane, b, *id)), egui::Sense::click()),
                        "Card",
                    );
                    if title.clicked() {
                        acts.push(Act::Pick(b, *id, ui.input(|i| i.modifiers), order.clone()));
                    }
                    if title.secondary_clicked() {
                        acts.push(Act::PickIfNot(b, *id));
                    }
                    let one = card::alone(self.pb == b, &self.picked, *id);
                    crate::ui::menu::right_click(&title, |ui| card_menu(ui, &self.doc.boards, b, one, acts));
                    p.rect_filled(label, 0.0, theme::BACKGROUND);
                    theme::text_fit(
                        &p,
                        pos2(label.left() + 8.0, label.center().y),
                        egui::Align2::LEFT_CENTER,
                        &format!("{}  {}", key(bd, *id), c.title),
                        egui::FontId::proportional(crate::theme::text::BODY),
                        theme::TEXT_SECONDARY,
                        LABEL - 20.0,
                        false,
                    );
                }
            }
            let tx = x_of(today) + day * 0.5;
            g.line_segment([pos2(tx, all.min.y + HEAD), pos2(tx, all.max.y)], Stroke::new(2.0, theme::ACCENT));
            let head_y = all.min.y + seen.min.y.max(0.0);
            p.rect_filled(
                Rect::from_min_size(pos2(ui.clip_rect().left(), head_y), vec2(ui.clip_rect().width(), HEAD - 2.0)),
                0.0,
                theme::BACKGROUND,
            );
            let every = if day >= 22.0 { 1 } else { 7 };
            for d in first..=last {
                let x = x_of(d);
                if x + day < ui.clip_rect().left() || x > ui.clip_rect().right() {
                    continue;
                }
                let (_, m, dd) = crate::util::time::civil(d);
                if dd == 1 || d == first {
                    g.text(
                        pos2(x + 2.0, head_y + 2.0),
                        egui::Align2::LEFT_TOP,
                        MONTHS[(m as usize).clamp(1, 12) - 1],
                        egui::FontId::new(crate::theme::text::BODY, theme::semibold()),
                        theme::TEXT_SECONDARY,
                    );
                }
                if every == 1 || (d + 3).rem_euclid(7) == 0 {
                    g.text(
                        pos2(x + day * 0.5, head_y + 18.0),
                        egui::Align2::CENTER_TOP,
                        dd.to_string(),
                        egui::FontId::proportional(crate::theme::text::SMALL),
                        if d == today { theme::ACCENT } else { theme::TEXT_MUTED },
                    );
                }
            }
        });
        if unseen != road.late_unseen {
            road.late_unseen = unseen;
            ui.ctx().request_repaint();
        }
        if !ui.input(|i| i.pointer.any_down()) {
            road.held = None;
        }
        self.roadmap.insert((pane, b), road);
        if let Some((id, grab, dates)) = change
            && let Some(c) = card_mut(&mut self.doc.boards[b], id)
        {
            set_dates(c, grab, dates);
        }
        if let Some((id, day)) = schedule
            && let Some(c) = card_mut(&mut self.doc.boards[b], id)
        {
            c.start = ymd(day);
            c.due = ymd(day);
            acts.push(Act::Pick(b, id, Default::default(), vec![]));
        }
    }
}
pub(super) fn waits_for(bd: &Bd, id: u32) -> Option<String> {
    let list: Vec<String> = bd
        .columns
        .iter()
        .filter(|c| c.state < 3)
        .flat_map(|c| c.cards.iter())
        .filter(|c| !c.archived && c.blocks.contains(&id))
        .map(|c| key(bd, c.id))
        .collect();
    (!list.is_empty()).then(|| list.join(", "))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/roadmap/tests.rs"]
mod tests;
