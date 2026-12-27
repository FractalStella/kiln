//! The key timeline: rows with names, lanes with keys, and what the pointer does to them.
use super::{Axis, RULER_H, Shape, View, draw};
use crate::theme::{self, look, size};
use eframe::egui::{self, Align2, FontId, Pos2, Rect, Response, Sense, pos2, vec2};

/// The width of the names, in a timeline with room.
pub const NAMES_W: f32 = 200.0;
/// The most of a narrow timeline the names take.
const NAMES_SHARE: f32 = 0.3;
/// Room beside the first and last frame, so their keys are whole.
const END_PAD: f32 = size::GAP_L;
const SCROLL_W: f32 = 10.0;
const INDENT: f32 = size::GAP_L;
/// Half the gap between two lanes.
const LANE_GAP: f32 = 1.0;
/// How far from a key a press still takes it.
const REACH: f32 = 8.0;
/// The longest a clip can be dragged to, in seconds.
const LONGEST: f32 = 600.0;

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub name: String,
    pub indent: usize,
    /// What the module has selected: the row is lit.
    pub selected: bool,
    /// Whether the rows under it are shown; None for a row that has none.
    pub open: Option<bool>,
    /// Leaves room before the name for an icon the module draws itself, at its place in `Out::marks`.
    pub mark: bool,
    /// An eye at the end of the name, open or shut; a click on it comes back in `Out::eye`.
    pub eye: Option<bool>,
}

/// Whether a key is selected; `Some` when it stands for several keys and only some are.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum On {
    #[default]
    No,
    Some,
    All,
}

pub struct Key<K> {
    /// Which of the rows it stands in.
    pub row: usize,
    pub time: f32,
    /// What the module calls it; it comes back in an `Act`.
    pub id: K,
    pub shape: Shape,
    pub on: On,
    /// Text after the key (the picture a switch shows), or empty.
    pub note: String,
}

/// What the timeline shows this frame.
pub struct Setup<'a> {
    pub length: f32,
    pub fps: f32,
    pub time: f32,
    /// How many of the first rows stay in place while the others scroll.
    pub pinned: usize,
    /// Room kept at the bottom for the module's own lane (sounds).
    pub foot: f32,
    /// Why the timeline cannot be used now, shown over it.
    pub locked: Option<&'a str>,
}

/// What the user did. `add` is with Shift or Ctrl held: add to the selection, or take out of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Act<K> {
    /// The playhead goes to this time (on a frame).
    Time(f32),
    /// A key was clicked.
    Click {
        key: K,
        add: bool,
    },
    /// A drag starts on a key: select it, unless it is selected already.
    Grab {
        key: K,
        add: bool,
    },
    /// The selected keys move by this many seconds. Answer with `Timeline::moved`.
    Move(f32),
    /// The moved keys were let go.
    Drop,
    /// A right-click on a key: select it, unless it is selected already.
    Menu(K),
    /// A box was dragged over these keys.
    Box {
        keys: Vec<K>,
        add: bool,
    },
    /// A click beside every key.
    Empty {
        add: bool,
    },
    /// A row's name was clicked.
    Row {
        row: usize,
        add: bool,
    },
    /// The arrow of a row was clicked.
    Fold(usize),
    /// The clip's end was dragged to this time.
    Length(f32),
    LengthDone,
    /// A press on a locked timeline.
    Locked,
}

#[derive(Clone, Copy, Debug)]
enum Held {
    Time,
    /// The time the dragged key is at now.
    Keys {
        at: f32,
    },
    Box {
        from: Pos2,
        add: bool,
    },
    /// The length when the drag began, how far past it the pointer took hold, and whether it has changed since.
    Length {
        from: f32,
        grab: f32,
        changed: bool,
    },
}

pub struct Out<K> {
    /// The whole timeline: for the module's right-click menu.
    pub resp: Response,
    pub axis: Axis,
    pub ruler: Rect,
    /// Where the lanes are, names left out.
    pub lanes: Rect,
    /// The room at the bottom, names included.
    pub foot: Rect,
    /// The rows on screen with a `mark`, and the middle of its place.
    pub marks: Vec<(usize, Pos2)>,
    /// The row whose eye was clicked.
    pub eye: Option<usize>,
    /// The row whose name was right-clicked.
    pub menu_row: Option<usize>,
    pub acts: Vec<Act<K>>,
}

/// The state of one timeline between frames.
pub struct Timeline {
    id: &'static str,
    pub view: View,
    /// The playhead and dragged keys stop anywhere, not only on whole frames.
    pub free: bool,
    top: f32,
    held: Option<Held>,
}

struct Parts {
    names: Rect,
    ruler: Rect,
    lanes: Rect,
    foot: Rect,
    scroll: Rect,
}

fn parts(rect: Rect, foot: f32) -> Parts {
    let x = rect.left() + NAMES_W.min(rect.width() * NAMES_SHARE);
    let foot_y = (rect.bottom() - foot).max(rect.top() + RULER_H);
    let bottom = (foot_y - SCROLL_W).max(rect.top() + RULER_H);
    let right = rect.right() - SCROLL_W;
    Parts {
        names: Rect::from_min_max(pos2(rect.left(), rect.top() + RULER_H), pos2(x, bottom)),
        ruler: Rect::from_min_max(pos2(x, rect.top()), pos2(right, rect.top() + RULER_H)),
        lanes: Rect::from_min_max(pos2(x, rect.top() + RULER_H), pos2(right, bottom)),
        foot: Rect::from_min_max(pos2(rect.left(), foot_y), rect.max),
        scroll: Rect::from_min_max(pos2(x, bottom), pos2(right, foot_y)),
    }
}

/// The rows on screen, `(row, its place from the top)`: the pinned ones, then the scrolled ones that fit whole.
fn visible(rows: usize, pinned: usize, top: usize, fit: usize) -> impl Iterator<Item = (usize, usize)> {
    let pinned = pinned.min(rows).min(fit);
    (0..pinned).map(|r| (r, r)).chain((pinned + top..rows).zip(pinned..fit))
}

/// The key a press at `p` takes: the nearest along the row, of those within reach.
fn hit(places: &[(Pos2, usize)], p: Pos2) -> Option<usize> {
    places
        .iter()
        .filter(|(k, _)| (k.x - p.x).abs() < REACH && (k.y - p.y).abs() < size::ROW / 2.0)
        .min_by(|a, b| (a.0.x - p.x).abs().total_cmp(&(b.0.x - p.x).abs()))
        .map(|(_, i)| *i)
}

impl Timeline {
    /// `id` tells its scrollbars apart from another timeline's.
    pub fn new(id: &'static str) -> Self {
        Timeline { id, view: View::default(), free: false, top: 0.0, held: None }
    }

    /// The module moved the dragged keys by `by` (less than asked at the ends of the clip). Returns where the dragged
    /// key is now.
    pub fn moved(&mut self, by: f32) -> f32 {
        match &mut self.held {
            Some(Held::Keys { at }) => {
                *at += by;
                at.max(0.0)
            }
            _ => 0.0,
        }
    }

    /// Where a press at `x` puts the playhead or a dragged key.
    fn stop(&self, axis: &Axis, x: f32) -> f32 {
        if self.free { axis.time(x) } else { axis.snap(axis.time(x)) }
    }

    /// Fills the room left in `ui`.
    pub fn show<K: Clone>(&mut self, ui: &mut egui::Ui, setup: &Setup, rows: &[Row], keys: &[Key<K>]) -> Out<K> {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let resp = theme::kit::name(ui, resp, "Timeline");
        let parts = parts(rect, setup.foot);
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, theme::DOCK);
        let pointer = ui.input(|i| i.pointer.latest_pos());

        let mut axis = self.view.axis(parts.lanes.left() + END_PAD, parts.lanes.right() - END_PAD, setup.length, setup.fps);
        let fit = (parts.lanes.height() / size::ROW).floor().max(1.0) as usize;
        let most = rows.len().saturating_sub(fit) as f32;
        if resp.hovered()
            && let Some(at) = pointer
        {
            if at.x < parts.lanes.left() {
                self.top -= ui.input(|i| i.smooth_scroll_delta.y) / size::ROW;
            } else {
                self.top -= self.view.wheel(ui, &axis, at.x) / size::ROW;
            }
            axis = self.view.axis(axis.left, axis.right, setup.length, setup.fps);
        }
        self.top = self.top.min(most).max(0.0);
        self.scrollbars(ui, &parts, &axis, (fit, most, rows.len(), setup.pinned));

        let shown: Vec<(usize, f32)> = visible(rows.len(), setup.pinned, self.top.round() as usize, fit)
            .map(|(row, place)| (row, parts.lanes.top() + place as f32 * size::ROW))
            .collect();
        let mut marks = vec![];
        for (row, y) in &shown {
            let mark = draw_row(&p, &rows[*row], &parts, *y, &axis, pointer.filter(|_| resp.hovered()));
            marks.extend(mark.map(|at| (*row, at)));
        }
        draw::ruler(&p, parts.ruler, &axis, &|t| axis.frame(t).to_string());
        draw::playhead_line(&p, &axis, parts.ruler.bottom(), parts.foot.bottom(), setup.time);
        let places = draw_keys(&p, &parts, &axis, rows, keys, &shown);

        let mut out =
            Out { resp, axis, ruler: parts.ruler, lanes: parts.lanes, foot: parts.foot, marks, eye: None, menu_row: None, acts: vec![] };
        if let Some(why) = setup.locked {
            self.held = None;
            self.view.hold(None);
            theme::note_plate(&p, rect, rect.center(), "lock", why, theme::TEXT_MUTED);
            if out.resp.clicked() || out.resp.drag_started() {
                out.acts.push(Act::Locked);
            }
            return out;
        }
        self.end_grip(ui, &p, &mut out, setup, pointer);
        self.press(ui, &mut out, &parts, setup, &places, keys);
        self.drag(ui, &p, &mut out, setup, &places, keys, pointer);
        self.click(ui, &mut out, &parts, rows, &shown, &places, keys);
        draw::playhead(&p, parts.ruler, &axis, setup.time, &axis.frame(setup.time).to_string());
        out
    }

    fn scrollbars(&mut self, ui: &mut egui::Ui, parts: &Parts, axis: &Axis, (fit, most, rows, pinned): (usize, f32, usize, usize)) {
        if self.view.zoom() > 1.0 {
            let mut start = axis.start;
            if theme::scrollbar(ui, self.id, parts.scroll, false, &mut start, (axis.right - axis.left) / axis.scale, axis.length) {
                self.view.scroll_to(start);
            }
        }
        if most > 0.0 {
            let top = parts.lanes.top() + pinned as f32 * size::ROW;
            let bar = Rect::from_min_max(pos2(parts.lanes.right(), top), parts.lanes.max + vec2(SCROLL_W, 0.0));
            theme::scrollbar(
                ui,
                &format!("{}_rows", self.id),
                bar,
                true,
                &mut self.top,
                (fit - pinned.min(fit)) as f32,
                (rows - pinned) as f32,
            );
        }
    }

    /// The bar at the clip's end on the ruler, which drags the length.
    fn end_grip<K>(&mut self, ui: &egui::Ui, p: &egui::Painter, out: &mut Out<K>, setup: &Setup, pointer: Option<Pos2>) {
        const GRIP: egui::Vec2 = vec2(4.0, 14.0);
        let x = out.axis.x(setup.length) + END_PAD - GRIP.x;
        if x > out.ruler.right() || x < out.ruler.left() {
            return;
        }
        let grip = Rect::from_center_size(pos2(x, out.ruler.center().y), GRIP);
        let held = matches!(self.held, Some(Held::Length { .. }));
        let over = out.resp.hovered() && pointer.is_some_and(|q| grip.expand(size::GAP_S).contains(q));
        p.rect_filled(grip, theme::SPACE_XS, if held || over { theme::TEXT } else { theme::SEPARATOR });
        if held || (over && self.held.is_none()) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            p.text(
                grip.left_center() - vec2(size::GAP_S, 0.0),
                Align2::RIGHT_CENTER,
                format!("Ends at {:.2} s", setup.length),
                FontId::proportional(theme::text::SMALL),
                theme::TEXT,
            );
        }
        if over
            && self.held.is_none()
            && out.resp.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_pressed())
            && let Some(at) = pointer
        {
            self.held = Some(Held::Length { from: setup.length, grab: out.axis.at(at.x) - setup.length, changed: false });
            self.view.hold(Some(out.axis.scale));
        }
    }

    fn press<K: Clone>(
        &mut self,
        ui: &egui::Ui,
        out: &mut Out<K>,
        parts: &Parts,
        setup: &Setup,
        places: &[(Pos2, usize)],
        keys: &[Key<K>],
    ) {
        if self.held.is_some() {
            return;
        }
        let (pressed, origin) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.press_origin()));
        let Some(at) = origin else { return };
        // The ruler answers at once; a key waits for a real drag, so a click does not nudge it.
        if pressed && out.resp.is_pointer_button_down_on() && parts.ruler.contains(at) {
            self.held = Some(Held::Time);
            if self.stop(&out.axis, at.x) == setup.time {
                // Taking hold of the playhead stops the playing too.
                out.acts.push(Act::Time(setup.time));
            }
        } else if out.resp.drag_started_by(egui::PointerButton::Primary) && parts.lanes.contains(at) {
            let add = adding(ui);
            match hit(places, at) {
                Some(i) => {
                    self.held = Some(Held::Keys { at: keys[i].time });
                    out.acts.push(Act::Grab { key: keys[i].id.clone(), add });
                }
                None => self.held = Some(Held::Box { from: at, add }),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn drag<K: Clone>(
        &mut self,
        ui: &egui::Ui,
        p: &egui::Painter,
        out: &mut Out<K>,
        setup: &Setup,
        places: &[(Pos2, usize)],
        keys: &[Key<K>],
        pointer: Option<Pos2>,
    ) {
        let (Some(held), Some(at)) = (self.held, pointer) else { return };
        let down = ui.input(|i| i.pointer.primary_down());
        let here = self.stop(&out.axis, at.x);
        match held {
            Held::Time => {
                if here != setup.time {
                    out.acts.push(Act::Time(here));
                }
            }
            Held::Keys { at: now } => {
                let by = here - now;
                if by.abs() > 1e-5 {
                    out.acts.push(Act::Move(by));
                }
                if !down {
                    out.acts.push(Act::Drop);
                }
            }
            Held::Box { from, add } => {
                if down {
                    draw::box_select(p, from, at);
                } else {
                    let area = Rect::from_two_pos(from, at);
                    let keys = places.iter().filter(|(k, _)| area.contains(*k)).map(|(_, i)| keys[*i].id.clone()).collect();
                    out.acts.push(Act::Box { keys, add });
                }
            }
            Held::Length { from, grab, changed } => {
                let frame = 1.0 / out.axis.fps;
                let want = ((out.axis.at(at.x) - grab) * out.axis.fps).round() * frame;
                let want = want.min(LONGEST).max(frame);
                // A click on the grip must not round a length that is not on a frame.
                let moved = changed || (want - from).abs() > 0.6 * frame;
                if moved && (want - setup.length).abs() > 1e-5 {
                    out.acts.push(Act::Length(want));
                }
                self.held = Some(Held::Length { from, grab, changed: moved });
                if !down && moved {
                    out.acts.push(Act::LengthDone);
                }
            }
        }
        if !down {
            self.held = None;
            self.view.hold(None);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn click<K: Clone>(
        &mut self,
        ui: &egui::Ui,
        out: &mut Out<K>,
        parts: &Parts,
        rows: &[Row],
        shown: &[(usize, f32)],
        places: &[(Pos2, usize)],
        keys: &[Key<K>],
    ) {
        let Some(at) = out.resp.interact_pointer_pos() else { return };
        if out.resp.double_clicked() && parts.ruler.contains(at) {
            self.view.fit();
        }
        let named = shown.iter().find(|(_, y)| parts.names.contains(at) && at.y >= *y && at.y < y + size::ROW).map(|(row, _)| *row);
        if out.resp.secondary_clicked() {
            out.menu_row = named;
            if let Some(i) = hit(places, at) {
                out.acts.push(Act::Menu(keys[i].id.clone()));
            }
        }
        if !out.resp.clicked() {
            return;
        }
        let add = adding(ui);
        if parts.names.contains(at) {
            let Some(row) = named else { return };
            if rows[row].eye.is_some() && at.x > eye_x(parts) - size::ICON / 2.0 {
                out.eye = Some(row);
            } else if rows[row].open.is_some() && at.x < arrow_x(parts, &rows[row]) + size::ICON {
                out.acts.push(Act::Fold(row));
            } else {
                out.acts.push(Act::Row { row, add });
            }
        } else if parts.lanes.contains(at) {
            match hit(places, at) {
                Some(i) => out.acts.push(Act::Click { key: keys[i].id.clone(), add }),
                None => {
                    out.acts.push(Act::Empty { add });
                    out.acts.push(Act::Time(self.stop(&out.axis, at.x)));
                }
            }
        }
    }
}

fn adding(ui: &egui::Ui) -> bool {
    ui.input(|i| i.modifiers.shift || i.modifiers.command)
}

/// Where a row's arrow starts, or its name when it has none.
fn arrow_x(parts: &Parts, row: &Row) -> f32 {
    parts.names.left() + size::INSET + row.indent as f32 * INDENT
}

/// The middle of a row's eye.
fn eye_x(parts: &Parts) -> f32 {
    parts.names.right() - size::GAP_M - size::ICON / 2.0
}

/// Returns the middle of the place for the row's `mark`.
fn draw_row(p: &egui::Painter, row: &Row, parts: &Parts, y: f32, axis: &Axis, pointer: Option<Pos2>) -> Option<Pos2> {
    let name = Rect::from_min_max(pos2(parts.names.left(), y), pos2(parts.names.right(), y + size::ROW));
    let state = look::State::row(row.selected, pointer.is_some_and(|q| name.contains(q)));
    look::row(p, name, state);
    let mut x = arrow_x(parts, row);
    if let Some(open) = row.open {
        theme::glyph(p, if open { "down" } else { "right" }, pos2(x + size::ICON / 2.0, name.center().y), state.ink());
    }
    // A row with an icon and nothing to open keeps the arrow's room, so the icons stay in line.
    if row.open.is_some() || row.mark {
        x += size::ICON + size::GAP_S;
    }
    let mark = row.mark.then(|| pos2(x + size::ICON / 2.0, name.center().y));
    if row.mark {
        x += size::ICON + size::GAP_S;
    }
    let mut end = name.right() - size::GAP_S;
    if let Some(open) = row.eye {
        theme::glyph(p, if open { "eye" } else { "eye_off" }, pos2(eye_x(parts), name.center().y), state.ink());
        end = eye_x(parts) - size::ICON / 2.0 - size::GAP_S;
    }
    let ink = match (row.eye, row.selected) {
        (Some(false), _) => theme::TEXT_MUTED,
        (_, true) => theme::TEXT,
        _ => theme::TEXT_SECONDARY,
    };
    let font = FontId::proportional(theme::text::BODY);
    let text = theme::elide(p, &row.name, &font, (end - x).max(0.0), false);
    p.text(pos2(x, name.center().y), Align2::LEFT_CENTER, text, font, ink);
    let lane = Rect::from_min_max(
        pos2((axis.x(0.0) - END_PAD).max(parts.lanes.left()), y + LANE_GAP),
        pos2((axis.x(axis.length) + END_PAD).min(parts.lanes.right()), y + size::ROW - LANE_GAP),
    );
    p.rect_filled(lane, look::ROUND, if row.selected { theme::SELECTED } else { theme::BAR });
    mark
}

/// Draws the keys of the rows on screen; returns where each is, with its place in `keys`.
fn draw_keys<K>(
    p: &egui::Painter,
    parts: &Parts,
    axis: &Axis,
    rows: &[Row],
    keys: &[Key<K>],
    shown: &[(usize, f32)],
) -> Vec<(Pos2, usize)> {
    let p = p.with_clip_rect(parts.lanes.intersect(p.clip_rect()));
    let mut places = vec![];
    for (i, key) in keys.iter().enumerate() {
        let Some((_, y)) = shown.iter().find(|(row, _)| *row == key.row) else { continue };
        let at = pos2(axis.x(key.time), y + size::ROW / 2.0);
        if !axis.shows(at.x, END_PAD) {
            continue;
        }
        draw::key(&p, at, key.shape, rows[key.row].selected, key.on == On::All, key.on == On::Some);
        if !key.note.is_empty() {
            let font = FontId::proportional(theme::text::SMALL);
            p.text(at + vec2(REACH, 0.0), Align2::LEFT_CENTER, &key.note, font, theme::TEXT_SECONDARY);
        }
        places.push((at, i));
    }
    places
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/timeline/board_tests.rs"]
mod tests;
