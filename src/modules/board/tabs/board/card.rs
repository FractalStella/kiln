//! A card on the board, and its right-click menu. First its picture, title, owner and due date, in the text's own colours;
//! the rest is one quiet line, and Show decides what is on it.
use super::*;
use crate::theme::{look, size, text};
use crate::ui::menu;
use eframe::egui::{Align, CornerRadius, Layout, Margin, RichText, Sense, Vec2};

/// The most a picture takes of a card: about half of one, so that the next card stays in view.
const PICTURE_H: f32 = 120.0;
/// The stripe of a cover colour.
const COVER_H: f32 = 4.0;
/// The dot in front of a label.
const LABEL_DOT: f32 = 3.0;
/// Less room than this and the labels that are left are only counted.
const LABEL_LEAST: f32 = 44.0;
/// The room the counts leave for the priority, the type and one label beside them.
const LEFT_LEAST: f32 = 2.0 * size::ICON + LABEL_LEAST;
/// More room than between an icon and its own number, so that each pair reads as one.
const COUNT_GAP: f32 = size::GAP_M;

/// A row `high`: `right` is laid out first, from the right end, and `left` gets what is left.
pub(super) fn ends(ui: &mut egui::Ui, high: f32, right: impl FnOnce(&mut egui::Ui), left: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), high), Layout::right_to_left(Align::Center), |ui| {
        right(ui);
        ui.with_layout(Layout::left_to_right(Align::Center), left);
    });
}

fn small(words: impl Into<String>, ink: Color32) -> RichText {
    RichText::new(words).size(text::SMALL).color(ink)
}

fn small_width(ui: &egui::Ui, words: &str) -> f32 {
    ui.painter().layout_no_wrap(words.to_owned(), egui::FontId::proportional(text::SMALL), Color32::PLACEHOLDER).size().x
}

fn mark(ui: &mut egui::Ui, icon: &str, ink: Color32) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(size::BADGE), Sense::hover());
    theme::glyph_sized(ui.painter(), icon, r.center(), ink, size::BADGE);
}

/// One count on the quiet line: its icon, the number, and what it counts.
struct Count {
    icon: &'static str,
    number: String,
    tip: String,
    /// Everything it counts is finished.
    done: bool,
}

impl Count {
    fn new(icon: &'static str, number: impl std::fmt::Display, tip: impl Into<String>) -> Count {
        Count { icon, number: number.to_string(), tip: tip.into(), done: false }
    }
    fn of(icon: &'static str, done: usize, all: usize, tip: &str) -> Count {
        Count { done: done == all, ..Count::new(icon, format!("{done}/{all}"), tip) }
    }
    fn ink(&self) -> Color32 {
        if self.done { theme::SUCCESS } else { theme::TEXT_MUTED }
    }
    fn number(&self, ui: &mut egui::Ui) {
        ui.label(small(self.number.as_str(), self.ink())).on_hover_text(self.tip.as_str());
    }
    fn icon(&self, ui: &mut egui::Ui) {
        if !self.icon.is_empty() {
            mark(ui, self.icon, self.ink());
        }
    }
    /// Drawn from the right: the number, then its icon.
    fn end(&self, ui: &mut egui::Ui) {
        self.number(ui);
        self.icon(ui);
        ui.add_space(COUNT_GAP);
    }
    /// Drawn from the left: the icon, then its number.
    fn start(&self, ui: &mut egui::Ui) {
        self.icon(ui);
        self.number(ui);
        ui.add_space(COUNT_GAP);
    }
    /// The room it takes, with the space that keeps it from the next one.
    fn width(&self, ui: &egui::Ui) -> f32 {
        let icon = if self.icon.is_empty() { 0.0 } else { size::BADGE + size::GAP_S };
        icon + small_width(ui, &self.number) + COUNT_GAP + size::GAP_S
    }
}

fn counts(s: &Show, bd: &Bd, c: &Card, done: bool, kids: (usize, usize)) -> Vec<Count> {
    let mut out = vec![];
    if s.points && c.points > 0 {
        out.push(Count::new("", crate::util::text::pl(format!("{} point(s)", c.points)), "Estimate"));
    }
    if s.blocks && !done && !c.blocks.is_empty() {
        let name = |id: &u32| format!("{}  {}", key(bd, *id), card(bd, *id).map_or("", |c| c.name()));
        let names: Vec<String> = c.blocks.iter().map(name).collect();
        out.push(Count::new("lock", c.blocks.len(), format!("Blocks:\n{}", names.join("\n"))));
    }
    if s.checks && !c.checks.is_empty() {
        out.push(Count::of("check", c.checks.iter().filter(|k| k.0).count(), c.checks.len(), "Checklist: steps done"));
    }
    if s.checks && kids.0 > 0 {
        out.push(Count::of("board", kids.1, kids.0, "Sub-tasks done"));
    }
    if s.pics && c.images.len() > 1 {
        out.push(Count::new("paint", c.images.len(), "Pictures"));
    }
    if s.talk && !c.files.is_empty() {
        out.push(Count::new("linked", c.files.len(), "Linked files"));
    }
    if s.talk && !c.comments.is_empty() {
        out.push(Count::new("dialogue", c.comments.len(), "Comments"));
    }
    if c.hidden && !bd.share.id.is_empty() {
        out.push(Count::new("eye_off", "", "Not on the public page"));
    }
    out
}

/// The first picture across the top of a card, its middle when it is higher than its place.
fn picture(ui: &mut egui::Ui, t: &egui::TextureHandle) {
    let full = t.size_vec2();
    let width = ui.available_width();
    let whole = (width * full.y / full.x.max(1.0)).max(1.0);
    let (r, _) = ui.allocate_exact_size(vec2(width, whole.min(PICTURE_H)), Sense::hover());
    let part = r.height() / whole;
    let seen = Rect::from_min_max(pos2(0.0, (1.0 - part) / 2.0), pos2(1.0, (1.0 + part) / 2.0));
    egui::Image::new(t).uv(seen).corner_radius(top_corners()).paint_at(ui, r);
}

fn top_corners() -> CornerRadius {
    let round = look::ROUND as u8;
    CornerRadius { nw: round, ne: round, sw: 0, se: 0 }
}

pub(super) fn card_ui(
    ui: &mut egui::Ui,
    s: &Show,
    imgs: &HashMap<u32, Img>,
    bd: &Bd,
    c: &Card,
    done: bool,
    picked: bool,
    blocked: bool,
    kids: (usize, usize),
    today: &str,
    id: egui::Id,
) -> egui::Response {
    // Its size is only known once it is drawn, so whether it is hovered comes from the frame before.
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let state = look::State::row(picked, hovered);
    let fill = if state == look::State::Rest { theme::BAR } else { state.fill() };
    let top = if s.pics { c.images.first().and_then(|id| imgs.get(id)).and_then(|m| m.tex.as_ref()) } else { None };
    let out = egui::Frame::new().fill(fill).corner_radius(look::ROUND).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(t) = top {
            picture(ui, t);
        }
        egui::Frame::new().inner_margin(Margin::symmetric(size::GAP_L as i8, size::GAP_M as i8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = Vec2::splat(size::GAP_S);
            body(ui, s, bd, c, done, blocked, kids, today);
        });
    });
    let r = out.response.rect;
    if let (Some(colour), None) = (c.cover, top) {
        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width(), COVER_H)), top_corners(), rgb(colour));
    }
    look::tile_edge(ui.painter(), r, state);
    let resp = ui.interact(r, id, Sense::click_and_drag());
    let resp = theme::kit::name_selected(ui, resp, c.name(), picked);
    theme::focus_ring(ui, &resp);
    resp
}

fn body(ui: &mut egui::Ui, s: &Show, bd: &Bd, c: &Card, done: bool, blocked: bool, kids: (usize, usize), today: &str) {
    let title = RichText::new(c.name());
    let title = if done { title.strikethrough().color(theme::TEXT_MUTED) } else { title.color(theme::TEXT) };
    if c.icon.is_empty() {
        ui.label(title);
    } else {
        ui.horizontal(|ui| {
            marks::icon(ui, &c.icon, theme::TEXT_SECONDARY);
            ui.add(egui::Label::new(title).wrap());
        });
    }
    if blocked && let Some(waits) = roadmap::waits_for(bd, c.id) {
        ui.label(small(format!("Waits for {waits}"), theme::DANGER));
    }
    let (who, due) = (s.who && !c.who.is_empty(), s.dates && !c.due.is_empty());
    if who || due {
        let right = |ui: &mut egui::Ui| {
            if due {
                let ink = due_ink(&c.due, today, done);
                let late = !done && is_late(&c.due, today);
                ui.label(RichText::new(short_date(&c.due, today)).color(ink)).on_hover_text(if late { "Late" } else { "Due" });
                mark(ui, "calendar", ink);
            }
        };
        ends(ui, AVATAR, right, |ui| {
            if who {
                avatar(ui, &c.who);
                let first = c.who.split_whitespace().next().unwrap_or(&c.who);
                ui.add(egui::Label::new(RichText::new(first).color(theme::TEXT_SECONDARY)).truncate());
            }
        });
    }
    let counts = counts(s, bd, c, done, kids);
    let labels: Vec<&(String, [u8; 3])> = if s.labels { c.labels.iter().filter_map(|l| bd.labels.get(*l)).collect() } else { vec![] };
    let prio = s.prio && c.priority > 0;
    if !(s.key || s.kind || prio || !labels.is_empty() || !counts.is_empty()) {
        return;
    }
    let left = prio || s.kind || !labels.is_empty();
    // Too many counts to stand beside the rest: they get lines of their own under it.
    let beside = counts_width(ui, &counts) + key_width(ui, s, bd, c) + if left { LEFT_LEAST } else { 0.0 } <= ui.available_width();
    let right = |ui: &mut egui::Ui| {
        if s.key {
            ui.label(small(key(bd, c.id), theme::TEXT_MUTED));
        }
        for count in counts.iter().rev().filter(|_| beside) {
            count.end(ui);
        }
    };
    ends(ui, size::ICON, right, |ui| {
        if prio {
            prio_icon(ui, c.priority);
        }
        if s.kind {
            kind_badge(ui, bd, c);
        }
        for (k, (name, colour)) in labels.iter().enumerate() {
            if ui.available_width() < LABEL_LEAST {
                let rest: Vec<&str> = labels[k..].iter().map(|l| l.0.as_str()).collect();
                ui.label(small(format!("+{}", rest.len()), theme::TEXT_MUTED)).on_hover_text(rest.join(", "));
                break;
            }
            let (r, _) = ui.allocate_exact_size(Vec2::splat(size::GAP_M), Sense::hover());
            ui.painter().circle_filled(r.center(), LABEL_DOT, rgb(*colour));
            ui.add(egui::Label::new(small(name.as_str(), theme::TEXT_SECONDARY)).truncate());
        }
    });
    if !beside {
        for line in lines(&counts.iter().map(|c| c.width(ui)).collect::<Vec<_>>(), ui.available_width()) {
            ui.horizontal(|ui| counts[line].iter().for_each(|c| c.start(ui)));
        }
    }
}

fn key_width(ui: &egui::Ui, s: &Show, bd: &Bd, c: &Card) -> f32 {
    if s.key { small_width(ui, &key(bd, c.id)) } else { 0.0 }
}

fn counts_width(ui: &egui::Ui, counts: &[Count]) -> f32 {
    counts.iter().map(|c| c.width(ui)).sum()
}

/// Which counts stand on which line, each line as full as `room` allows.
fn lines(widths: &[f32], room: f32) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = vec![];
    let mut used = 0.0;
    for (k, w) in widths.iter().enumerate() {
        match out.last_mut() {
            Some(line) if used + w <= room => line.end = k + 1,
            _ => {
                out.push(k..k + 1);
                used = 0.0;
            }
        }
        used += w;
    }
    out
}

/// The cards a right click on card `id` is about: the picked ones when it is one of them. `here`: they are of its board.
pub(super) fn about(here: bool, picked: &[u32], id: u32) -> Vec<u32> {
    if here && picked.contains(&id) { picked.to_vec() } else { vec![id] }
}

/// The words of label `name` for `all` cards of which `have` have it: how many, where only some do.
pub(super) fn labelled(name: &str, have: usize, all: usize) -> String {
    if have > 0 && have < all { format!("{name} (on {have})") } else { name.to_string() }
}
/// The right-click menu of the cards `ids` (`about`).
pub(super) fn card_menu(ui: &mut egui::Ui, boards: &[Bd], b: usize, ids: &[u32], acts: &mut Vec<Act>) {
    let bd = &boards[b];
    if let [id] = *ids
        && menu::item(ui, "open", "Open").clicked()
    {
        acts.push(Act::Open(b, id));
        ui.close();
    }
    menu::sub(ui, "columns", "Status", |ui| {
        for (k, col) in bd.columns.iter().enumerate() {
            if menu::badge(ui, &col.name, |p, r| bars::dot(p, r, col.color)).clicked() {
                acts.push(Act::Status(k));
                ui.close();
            }
        }
    });
    menu::sub(ui, "bolt", "Priority", |ui| {
        for k in (0..PRIORITY.len()).rev() {
            if menu::badge(ui, &bd.prio_name(k as u8), |p, r| paint_prio(p, r, k as u8)).clicked() {
                acts.push(Act::Each(Edit::Prio(k as u8)));
                ui.close();
            }
        }
    });
    menu::sub(ui, "entity", "Type", |ui| {
        for k in 0..KINDS.len() {
            if menu::badge(ui, &bd.kind_name(k as u8), |p, r| paint_kind(p, r, k as u8)).clicked() {
                acts.push(Act::Each(Edit::Kind(k as u8)));
                ui.close();
            }
        }
    });
    if !bd.labels.is_empty() {
        menu::sub(ui, "tag", "Label", |ui| {
            let cards: Vec<&Card> = ids.iter().filter_map(|id| model::card(bd, *id)).collect();
            for (k, (name, colour)) in bd.labels.iter().enumerate() {
                // Ticked when every card the menu is about has it; a click then takes it off (QA-0275).
                let have = cards.iter().filter(|c| c.labels.contains(&k)).count();
                let on = have == cards.len();
                let words = labelled(name, have, cards.len());
                if fields::label_row(ui, &words, *colour, on).clicked() {
                    acts.push(Act::Each(Edit::Label(k, !on)));
                    ui.close();
                }
            }
        });
    }
    if boards.len() > 1 {
        menu::sub(ui, "move", "Move to board", |ui| {
            for (k, o) in boards.iter().enumerate() {
                if k != b && menu::badge(ui, &o.name, |p, r| bars::dot(p, r, o.color)).clicked() {
                    acts.push(Act::Move { b, ids: vec![], to: k, col: 0, before: None, lane: None });
                    ui.close();
                }
            }
        });
    }
    let hidden = ids.iter().filter_map(|id| model::card(bd, *id)).all(|c| c.hidden);
    if menu::tick(ui, hidden, "Hide from the public page").on_hover_text("For a board that is shared with Share publicly").clicked() {
        acts.push(Act::Each(Edit::Hide(!hidden)));
        ui.close();
    }
    ui.separator();
    keep_or_drop(ui, acts);
}

/// The last rows of a card's menu, also in the menu of its panel.
pub(super) fn keep_or_drop(ui: &mut egui::Ui, acts: &mut Vec<Act>) {
    if actions::row(ui, "duplicate", &actions::DUPLICATE).clicked() {
        acts.push(Act::Cmd(actions::DUPLICATE.id));
        ui.close();
    }
    if actions::row(ui, "copy", &actions::COPY_KEY).clicked() {
        acts.push(Act::Cmd(actions::COPY_KEY.id));
        ui.close();
    }
    if menu::item(ui, "archive", "Archive").clicked() {
        acts.push(Act::Each(Edit::Archive(true)));
        ui.close();
    }
    if actions::row(ui, "delete", &actions::DELETE).clicked() {
        acts.push(Act::Cmd(actions::DELETE.id));
        ui.close();
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/board/tabs/board/card/tests.rs"]
mod tests;
