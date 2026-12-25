//! The Board view: a head for each column, then its cards. The heads stand still while the cards scroll.
use super::*;
use crate::theme::size;
use crate::ui::menu;
use eframe::egui::{Align, Layout, Margin, Sense, UiBuilder};

/// The open columns share the width of the view, between these two; the view scrolls only when they need more than
/// the least.
const OPEN_MAX: f32 = 264.0;
const OPEN_MIN: f32 = 220.0;
const FOLDED_W: f32 = 42.0;
/// As low as its text and icons allow, so the cards start high.
pub(super) const HEAD: f32 = 17.0;
/// Above the head, so that it does not stand against the bar, and between it and the first card.
const HEAD_TOP: f32 = size::GAP_M;
const HEAD_GAP: f32 = theme::SPACE_S;
/// The least height of a column in a swimlane, so that an empty one can be dropped on.
const LANE_H: f32 = 54.0;
/// The least height for the turned name of a folded column.
const FOLDED_H: f32 = 120.0;
/// Kept free under the cards for the field of a new card.
const FIELD_ROOM: f32 = 48.0;
/// Room for the caret after the name of a column.
const CARET: f32 = 6.0;
/// The least width of a column's name, so that an empty one can be clicked.
const NAME_MIN: f32 = 40.0;

/// The width of each column in a view `room` wide; `folded` says which are folded.
fn column_widths(room: f32, folded: &[bool]) -> Vec<f32> {
    let shut = folded.iter().filter(|f| **f).count();
    let open = (folded.len() - shut).max(1) as f32;
    let gaps = size::GAP_M * folded.len().saturating_sub(1) as f32;
    let share = ((room - gaps - FOLDED_W * shut as f32) / open).floor().clamp(OPEN_MIN, OPEN_MAX);
    folded.iter().map(|f| if *f { FOLDED_W } else { share }).collect()
}

/// What every cell of the view needs, and the cards in the order they are drawn.
struct Cells<'a> {
    b: usize,
    pane: usize,
    f: &'a Flt,
    blocked: HashSet<u32>,
    /// Sub-tasks of a card: how many, and how many are done.
    kids: HashMap<u32, (usize, usize)>,
    order: Vec<u32>,
}

impl Board {
    pub(super) fn board_view(&mut self, ui: &mut egui::Ui, b: usize, pane: usize, f: &Flt, acts: &mut Vec<Act>, zones: &mut Vec<Zone>) {
        let g = self.group;
        let bd = &self.doc.boards[b];
        let mut cells = Cells { b, pane, f, blocked: blocked_set(bd), kids: HashMap::new(), order: vec![] };
        for col in &bd.columns {
            for c in col.cards.iter().filter(|c| c.parent > 0 && !c.archived) {
                let e = cells.kids.entry(c.parent).or_default();
                e.0 += 1;
                e.1 += (col.state >= 3) as usize;
            }
        }
        let lanes = lanes(bd, g, f, &cells.blocked);
        let folded: Vec<bool> = bd.columns.iter().map(|c| c.folded).collect();
        let widths = column_widths(ui.available_width(), &folded);
        let total = widths.iter().sum::<f32>() + size::GAP_M * widths.len().saturating_sub(1) as f32;
        // Where each column stands in a row that starts at `row`'s corner and has its height.
        let places = |row: Rect| {
            let mut x = row.left();
            let mut out = vec![];
            for w in &widths {
                out.push(Rect::from_min_size(pos2(x, row.top()), vec2(*w, row.height())));
                x += w + size::GAP_M;
            }
            out
        };
        crate::theme::bars_beside(ui);
        egui::ScrollArea::horizontal().id_salt(("board_scroll", pane, b)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(HEAD_TOP);
            let (row, _) = ui.allocate_exact_size(vec2(total, HEAD), Sense::hover());
            for (ci, r) in places(row).into_iter().enumerate() {
                self.column_head(ui, r, b, ci, &lanes, acts);
            }
            ui.add_space(HEAD_GAP);
            if g == 0 {
                let (row, _) = ui.allocate_exact_size(vec2(total, ui.available_height().max(FOLDED_H)), Sense::hover());
                for (ci, r) in places(row).into_iter().enumerate() {
                    let mut cell = cell_ui(ui, r, (pane, b, ci, ""));
                    let cards = self.cell(&mut cell, &mut cells, ci, None, acts);
                    zones.push(Zone { b, col: ci, lane: None, day: None, rect: r.intersect(ui.clip_rect()), cards });
                }
                return;
            }
            egui::ScrollArea::vertical().id_salt("lanes").max_width(total).auto_shrink([false, false]).show(ui, |ui| {
                for (value, name) in &lanes {
                    if !self.lane_head(ui, b, value, name, &cells) {
                        continue;
                    }
                    let start = Rect::from_min_size(ui.cursor().min, vec2(total, LANE_H));
                    let mut bottom = start.bottom();
                    let mut drawn = vec![];
                    for (ci, r) in places(start).into_iter().enumerate() {
                        // As high as its cards: the lane takes the height of its longest column.
                        let mut cell =
                            cell_ui(ui, Rect::from_min_max(r.min, pos2(r.right(), f32::INFINITY)), (pane, b, ci, value.as_str()));
                        let cards = self.cell(&mut cell, &mut cells, ci, Some(value.as_str()), acts);
                        bottom = bottom.max(cell.min_rect().bottom());
                        drawn.push((ci, r, cards));
                    }
                    for (ci, r, cards) in drawn {
                        let rect = Rect::from_min_max(r.min, pos2(r.right(), bottom)).intersect(ui.clip_rect());
                        zones.push(Zone { b, col: ci, lane: Some(value.clone()), day: None, rect, cards });
                    }
                    ui.advance_cursor_after_rect(Rect::from_min_max(start.min, pos2(start.right(), bottom + size::GAP_M)));
                }
            });
        });
        for a in acts.iter_mut() {
            if let Act::Pick(_, _, _, o) = a
                && o.is_empty()
            {
                *o = cells.order.clone();
            }
        }
    }

    /// The colour, name and count of a column at the left; its one add button and its menu at the right.
    fn column_head(&mut self, ui: &mut egui::Ui, r: Rect, b: usize, ci: usize, lanes: &[(String, String)], acts: &mut Vec<Act>) {
        let n = self.doc.boards[b].columns.len();
        let col = &mut self.doc.boards[b].columns[ci];
        let mut end = ui.new_child(UiBuilder::new().id_salt(("column_head", ci)).max_rect(r).layout(Layout::right_to_left(Align::Center)));
        end.spacing_mut().interact_size.y = HEAD;
        end.spacing_mut().item_spacing.x = 0.0;
        if col.folded {
            if theme::icon_btn(&mut end, "expand", "Unfold the column").clicked() {
                acts.push(Act::ColOp(b, ci, ColOp::Fold));
            }
            return;
        }
        let (count, points) = tally(col);
        menu::icon(&mut end, "dots", "Column menu", |ui| column_menu(ui, b, ci, n, count, acts));
        let add = theme::icon_btn(&mut end, "plus", "Add a card to this column");
        if lanes.is_empty() {
            if add.clicked() {
                self.quick_add = Some((b, ci, None, String::new()));
            }
        } else {
            menu::of(&add).show(|ui| {
                for (value, name) in lanes {
                    if menu::item(ui, "plus", name).clicked() {
                        self.folded_lanes.remove(&lane_key(b, self.group, value));
                        self.quick_add = Some((b, ci, Some(value.clone()), String::new()));
                        ui.close();
                    }
                }
            });
        }
        let over = col.wip > 0 && count > col.wip;
        let shown = if col.wip > 0 { format!("{count}/{}", col.wip) } else { count.to_string() };
        let ink = if over { theme::DANGER } else { theme::TEXT_MUTED };
        let shown = ui.painter().layout_no_wrap(shown, egui::FontId::proportional(theme::text::BODY), ink);
        let mark = Rect::from_min_size(r.min, vec2(size::ICON, HEAD));
        bars::dot(ui.painter(), mark, col.color);
        let font = egui::FontId::new(theme::text::BODY, theme::semibold());
        let wanted = ui.painter().layout_no_wrap(col.name.clone(), font.clone(), theme::TEXT).size().x + CARET;
        let room = end.min_rect().left() - mark.right() - shown.size().x - 2.0 * size::GAP_S;
        let name = Rect::from_min_size(mark.right_top(), vec2(wanted.max(NAME_MIN).min(room.max(0.0)), HEAD));
        let mut field = ui.new_child(UiBuilder::new().id_salt(("column_name", ci)).max_rect(name));
        // A field is at least this high; higher than the head, its text would stand lower than the count.
        field.spacing_mut().interact_size.y = HEAD;
        field.put(
            name,
            theme::kit::TextEdit::singleline(&mut col.name)
                .id(egui::Id::unique(("board_column_name", b, ci)))
                .margin(Margin::ZERO)
                .frame(egui::Frame::NONE)
                .desired_width(name.width())
                .font(font),
        );
        let at = Rect::from_min_size(name.right_top() + vec2(size::GAP_S, 0.0), vec2(shown.size().x, HEAD));
        ui.painter().galley(pos2(at.left(), at.center().y - shown.size().y / 2.0), shown, ink);
        ui.interact(at, ui.scope_id().with(("column_count", ci)), Sense::hover()).on_hover_text(count_tip(col, count, points));
    }

    /// The heading of a swimlane; says whether the lane is open.
    fn lane_head(&mut self, ui: &mut egui::Ui, b: usize, value: &str, name: &str, cells: &Cells) -> bool {
        let g = self.group;
        let bd = &self.doc.boards[b];
        let n = bd
            .columns
            .iter()
            .flat_map(|col| col.cards.iter().map(move |c| (col, c)))
            .filter(|(col, c)| shows(cells.f, bd, col, c, &cells.blocked) && lane_val(c, g) == value)
            .count();
        let lane = lane_key(b, g, value);
        let folded = self.folded_lanes.contains(&lane);
        let clicked = ui
            .horizontal(|ui| {
                match g {
                    1 if !value.is_empty() => {
                        avatar(ui, value);
                    }
                    2 => {
                        prio_icon(ui, value.parse().unwrap_or(0));
                    }
                    3 => {
                        let (r, _) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::hover());
                        paint_kind(ui.painter(), r, value.parse().unwrap_or(0));
                    }
                    _ => {}
                }
                let font = egui::FontId::new(theme::text::BODY, theme::semibold());
                let title = theme::disclosure(ui, !folded, egui::RichText::new(name).font(font).color(theme::TEXT_SECONDARY));
                ui.label(egui::RichText::new(n.to_string()).small().color(theme::TEXT_MUTED));
                title.clicked()
            })
            .inner;
        if clicked {
            if folded {
                self.folded_lanes.remove(&lane);
            } else {
                self.folded_lanes.insert(lane);
            }
        }
        !folded
    }

    /// The cards of one column, or of one column in one lane, and the field for a new one. Gives where each card stands.
    fn cell(&mut self, ui: &mut egui::Ui, cells: &mut Cells, ci: usize, lane: Option<&str>, acts: &mut Vec<Act>) -> Vec<(f32, u32)> {
        let (b, pane, f, g) = (cells.b, cells.pane, cells.f, self.group);
        let bd = &self.doc.boards[b];
        let col = &bd.columns[ci];
        if col.folded {
            folded_column(ui, col, lane.is_none());
            return vec![];
        }
        ui.spacing_mut().item_spacing.y = size::GAP_M;
        if let Some(note) = hidden_note(f, bd, col, lane.map(|l| (g, l)), &cells.blocked) {
            ui.label(egui::RichText::new(note).small().color(theme::TEXT_MUTED));
        }
        let mut ys = vec![];
        let mut cards = |ui: &mut egui::Ui| {
            for c in col.cards.iter().filter(|c| shows(f, bd, col, c, &cells.blocked) && lane.is_none_or(|l| lane_val(c, g) == l)) {
                let picked = self.pb == b && self.picked.contains(&c.id);
                let hid = egui::Id::unique(("bcard_h", pane, b, c.id));
                if let Some(h) = ui.data(|d| d.get_temp::<f32>(hid)) {
                    let guess = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h));
                    if !ui.clip_rect().expand(240.0).intersects(guess) {
                        if self.pb == b && self.reveal == Some(c.id) {
                            ui.scroll_to_rect(guess, None);
                            self.reveal = None;
                        }
                        let (r, _) = ui.allocate_exact_size(guess.size(), Sense::hover());
                        ys.push((r.center().y, c.id));
                        cells.order.push(c.id);
                        continue;
                    }
                }
                let r = card_ui(
                    ui,
                    &self.show,
                    &self.imgs,
                    bd,
                    c,
                    col.state >= 3,
                    picked,
                    cells.blocked.contains(&c.id),
                    cells.kids.get(&c.id).copied().unwrap_or_default(),
                    &f.today,
                    egui::Id::unique(("bcard", pane, b, c.id)),
                );
                ui.data_mut(|d| d.insert_temp(hid, r.rect.height()));
                if self.pb == b && self.reveal == Some(c.id) {
                    r.scroll_to_me(None);
                    self.reveal = None;
                }
                ys.push((r.rect.center().y, c.id));
                cells.order.push(c.id);
                if r.clicked() {
                    acts.push(Act::Pick(b, c.id, ui.input(|i| i.modifiers), vec![]));
                }
                if r.drag_started() {
                    acts.push(Act::Drag(b, c.id, None));
                }
                if r.secondary_clicked() {
                    acts.push(Act::PickIfNot(b, c.id));
                }
                let one = card::alone(self.pb == b, &self.picked, c.id);
                menu::right_click(&r, |ui| card_menu(ui, &self.doc.boards, b, one, acts));
            }
        };
        let adding = matches!(&self.quick_add, Some((qb, qc, ql, _)) if *qb == b && *qc == ci && ql.as_deref() == lane);
        if lane.is_some() {
            cards(ui);
        } else {
            let room = ui.available_height() - if adding { FIELD_ROOM } else { 0.0 };
            egui::ScrollArea::vertical().id_salt("cards").max_height(room.max(FOLDED_H)).auto_shrink([false, true]).show(ui, cards);
        }
        if adding {
            new_card_field(ui, &mut self.quick_add, egui::Id::unique(("bquick", pane, b, ci, lane)), acts);
        }
        ys
    }
}

/// The swimlanes the board shows, as (value, name); none without swimlanes.
fn lanes(bd: &Bd, g: u8, f: &Flt, blocked: &HashSet<u32>) -> Vec<(String, String)> {
    if g == 0 {
        return vec![];
    }
    let mut values: Vec<String> = bd
        .columns
        .iter()
        .flat_map(|col| col.cards.iter().filter(|c| shows(f, bd, col, c, blocked)).map(|c| lane_val(c, g)))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    values.sort_by_key(|v| lane_sort(g, v));
    if g == 4 {
        values.retain(|v| v == "0" || bd.columns.iter().any(|c| c.cards.iter().any(|x| x.id.to_string() == *v)));
    }
    // After the filter, so there is always a lane to add a card to.
    if values.is_empty() {
        values.push(lane_val(&Card::default(), g));
    }
    values.into_iter().map(|v| (v.clone(), lane_name(bd, g, &v))).collect()
}

pub(super) fn lane_key(b: usize, g: u8, value: &str) -> String {
    format!("{b}:{g}:{value}")
}

fn cell_ui(ui: &mut egui::Ui, r: Rect, id: (usize, usize, usize, &str)) -> egui::Ui {
    ui.new_child(UiBuilder::new().id_salt(("column", id)).max_rect(r).layout(Layout::top_down(Align::Min)))
}

/// The cards of a column that are not archived, and their estimates added up.
pub(super) fn tally(col: &Column) -> (u32, u32) {
    col.cards.iter().filter(|c| !c.archived).fold((0, 0), |a, c| (a.0 + 1, a.1 + c.points))
}

pub(super) fn count_tip(col: &Column, count: u32, points: u32) -> String {
    let mut out = crate::util::text::pl(format!("{count} card(s)"));
    if points > 0 {
        out += &crate::util::text::pl(format!(", {points} point(s) in all"));
    }
    if col.wip > 0 {
        out += &format!(". The limit is {}", col.wip);
    }
    if col.state >= 3 {
        out += &format!(". {}: its cards count as finished", STATES[(col.state as usize).min(STATES.len() - 1)]);
    }
    out
}

/// What is done to a column at once. Its state, colour and limit are in Board settings.
fn column_menu(ui: &mut egui::Ui, b: usize, ci: usize, n: usize, count: u32, acts: &mut Vec<Act>) {
    let mut row = |ui: &mut egui::Ui, applies: bool, icon: &str, text: &str, op: ColOp| {
        let r = menu::item_if(ui, applies, icon, text);
        if r.clicked() {
            acts.push(Act::ColOp(b, ci, op));
            ui.close();
        }
        r
    };
    row(ui, count > 1, "sort", "Sort by priority", ColOp::SortPrio);
    row(ui, count > 1, "calendar", "Sort by due date", ColOp::SortDue);
    ui.separator();
    row(ui, true, "collapse", "Fold", ColOp::Fold);
    row(ui, ci > 0, "left", "Move left", ColOp::Left).on_disabled_hover_text("It is the first column");
    row(ui, ci + 1 < n, "right", "Move right", ColOp::Right).on_disabled_hover_text("It is the last column");
    ui.separator();
    row(ui, n > 1, "delete", "Delete column", ColOp::Delete)
        .on_hover_text("Its cards go to the column beside it")
        .on_disabled_hover_text("A board has at least one column");
}

/// A folded column: a strip with its name and count, turned.
fn folded_column(ui: &mut egui::Ui, col: &Column, whole: bool) {
    let high = if whole { ui.available_height().max(FOLDED_H) } else { FOLDED_H };
    let (r, _) = ui.allocate_exact_size(vec2(FOLDED_W, high), Sense::hover());
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, theme::look::ROUND, theme::BAR);
    let (count, _) = tally(col);
    let ink = if col.wip > 0 && count > col.wip { theme::DANGER } else { theme::TEXT_SECONDARY };
    let font = egui::FontId::new(theme::text::BODY, theme::semibold());
    let name = p.layout_no_wrap(format!("{}  {count}", col.name), font, ink);
    let at = pos2(r.center().x + name.size().y / 2.0, r.top() + size::GAP_M);
    p.add(egui::epaint::TextShape::new(at, name, ink).with_angle(std::f32::consts::FRAC_PI_2));
}

/// The field for the title of a new card, where that card will stand. It stays for the next one until Esc; a click
/// elsewhere adds the card too, so that what was typed is not lost.
fn new_card_field(ui: &mut egui::Ui, adding: &mut Option<(usize, usize, Option<String>, String)>, id: egui::Id, acts: &mut Vec<Act>) {
    let Some((b, col, lane, text)) = adding else { return };
    let fresh = !ui.memory(|m| m.has_focus(id)) && !ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
    if fresh {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let field = theme::kit::TextEdit::multiline(text)
        .id(id)
        .hint_text("Title, then Enter. Esc when done")
        .desired_rows(2)
        .desired_width(f32::INFINITY);
    let e = ui.add(field);
    if fresh {
        e.scroll_to_me(None);
    }
    // Shift+Enter is a new line.
    let enter = theme::enter_pressed(ui) && !ui.input(|i| i.modifiers.shift);
    let esc = theme::esc_pressed(ui.ctx());
    let left = e.lost_focus() && !enter;
    if enter || left && !esc {
        let title = std::mem::take(text).trim().to_string();
        if !title.is_empty() {
            acts.push(Act::New { b: *b, col: *col, title, parent: 0, lane: lane.clone(), pick: enter });
        }
    }
    if esc || left {
        *adding = None;
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/columns/tests.rs"]
mod tests;
