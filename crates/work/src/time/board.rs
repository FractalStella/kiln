//! The timeline of keys: rows with names, lanes with keys, and what the pointer does to them.
use super::bar::LONGEST;
use super::{Act, Axis, Key, RULER, TimeView, adds, draw};
use crate::canvas::{Dragged, SelectBox, draw_box};
use crate::hand::shows_grab;
use egui::{Align2, CursorIcon, FontId, Id, Painter, PointerButton, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use kiln_controls::button::fold_icon;
use kiln_controls::text::one_line;
use kiln_controls::{by_hand, scroll};
use kiln_look::colours::{BAR, DOCK, SELECTED, SEPARATOR, TEXT, TEXT_MUTED, TEXT_SECONDARY};
use kiln_look::fonts::medium;
use kiln_look::sizes::{BORDER, ICON, ROUND, ROW, gap, text};
use kiln_look::{Icon, State, states};

/// The width of the names, in a timeline with room.
pub const NAMES: f32 = 200.0;
/// The most of a narrow timeline the names take.
const NAMES_SHARE: f32 = 0.3;
/// Room beside the first and last frame, so their keys are whole.
const END_PAD: f32 = gap::L;
const BAR_WIDE: f32 = 10.0;
const INDENT: f32 = gap::L;
/// Half the gap between two lanes.
const LANE_GAP: f32 = 1.0;
/// How far from a key a press still takes it.
const REACH: f32 = 8.0;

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

/// What the timeline shows this frame.
pub struct Setup<'a> {
    pub length: f32,
    pub fps: f32,
    pub time: f32,
    /// How many of the first rows stay in place while the others scroll.
    pub pinned: usize,
    /// Room kept at the bottom for a [`super::Graph`] or the module's own lane (sounds). `f32::INFINITY` leaves only the
    /// ruler.
    pub foot: f32,
    /// Why the timeline cannot be used now, shown over it.
    pub locked: Option<&'a str>,
}

#[derive(Clone, Copy, Debug)]
enum Held {
    Time,
    /// The time the dragged key is at now.
    Keys {
        at: f32,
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
    /// Why it cannot be used now ([`Setup::locked`]).
    pub locked: Option<String>,
    /// The rows on screen with a `mark`, and the middle of its place.
    pub marks: Vec<(usize, Pos2)>,
    /// The row whose eye was clicked.
    pub eye: Option<usize>,
    /// The row whose name was right-clicked.
    pub menu_row: Option<usize>,
    pub acts: Vec<Act<K>>,
}

/// The state of one timeline between frames.
#[derive(Default)]
pub struct Timeline {
    pub view: TimeView,
    /// The playhead and dragged keys stop anywhere, not only on whole frames.
    pub free: bool,
    top: f32,
    held: Option<Held>,
    select: SelectBox,
}

/// Where the parts of a timeline are.
struct Parts {
    names: Rect,
    ruler: Rect,
    lanes: Rect,
    foot: Rect,
    scroll: Rect,
}

fn parts(rect: Rect, foot: f32) -> Parts {
    let x = rect.left() + NAMES.min(rect.width() * NAMES_SHARE);
    let foot_y = (rect.bottom() - foot).max(rect.top() + RULER + BAR_WIDE);
    let bottom = (foot_y - BAR_WIDE).max(rect.top() + RULER);
    let right = rect.right() - BAR_WIDE;
    Parts {
        names: Rect::from_min_max(pos2(rect.left(), rect.top() + RULER), pos2(x, bottom)),
        ruler: Rect::from_min_max(pos2(x, rect.top()), pos2(right, rect.top() + RULER)),
        lanes: Rect::from_min_max(pos2(x, rect.top() + RULER), pos2(right, bottom)),
        foot: Rect::from_min_max(pos2(rect.left(), foot_y), rect.max),
        scroll: Rect::from_min_max(pos2(x, bottom), pos2(right, foot_y)),
    }
}

/// The rows on screen, `(row, its place from the top)`: the pinned ones, then the scrolled ones that fit whole.
fn visible(rows: usize, pinned: usize, top: usize, fit: usize) -> impl Iterator<Item = (usize, usize)> {
    let pinned = pinned_in(rows, pinned, fit);
    (0..pinned).map(|r| (r, r)).chain((pinned + top..rows).zip(pinned..fit))
}

/// How many rows stay in place: when not all rows fit, one line at least is left for the others to scroll through.
fn pinned_in(rows: usize, pinned: usize, fit: usize) -> usize {
    if rows > fit { pinned.min(fit.saturating_sub(1)) } else { pinned.min(rows) }
}

/// The key a press at `p` takes: the nearest along the row, of those within reach.
fn hit(places: &[(Pos2, usize)], p: Pos2) -> Option<usize> {
    places
        .iter()
        .filter(|(k, _)| (k.x - p.x).abs() < REACH && (k.y - p.y).abs() < ROW / 2.0)
        .min_by(|a, b| (a.0.x - p.x).abs().total_cmp(&(b.0.x - p.x).abs()))
        .map(|(_, i)| *i)
}

impl Timeline {
    /// It shows the whole clip.
    pub fn new() -> Self {
        Self::default()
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
    pub(super) fn stop(&self, axis: &Axis, x: f32) -> f32 {
        if self.free { axis.time(x) } else { axis.snap(axis.time(x)) }
    }

    /// Fills the room left in `ui`. `name` is what screen readers call it.
    pub fn show<K: Clone>(&mut self, ui: &mut Ui, name: &str, setup: &Setup, rows: &[Row], keys: &[Key<K>]) -> Out<K> {
        let resp = by_hand::area(ui, ui.available_size(), Sense::click_and_drag(), name);
        let rect = resp.rect;
        let parts = parts(rect, setup.foot);
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, DOCK);
        let pointer = ui.input(|i| i.pointer.latest_pos());

        let mut axis = self.view.axis(parts.lanes.left() + END_PAD, parts.lanes.right() - END_PAD, setup.length, setup.fps);
        let fit = (parts.lanes.height() / ROW).floor().max(1.0) as usize;
        let most = rows.len().saturating_sub(fit) as f32;
        let on_names = pointer.is_some_and(|at| at.x < parts.lanes.left()) && resp.hovered();
        if on_names {
            // The names are a list, and scroll as any list does.
            self.top -= ui.input(|i| i.smooth_scroll_delta.y) / ROW;
        }
        // Not over what the module put on the foot: a graph there reads the hand itself.
        let hand = self.view.hand(ui, resp.id, rect, resp.hovered() && !on_names && setup.locked.is_none(), &axis);
        self.top -= hand.slide.y / ROW;
        axis = self.view.axis(axis.left, axis.right, setup.length, setup.fps);
        self.top = self.top.min(most).max(0.0);
        self.scroll_bars(ui, resp.id, &parts, &axis, (fit, most, rows.len(), pinned_in(rows.len(), setup.pinned, fit)));

        let shown: Vec<(usize, f32)> = visible(rows.len(), setup.pinned, self.top.round() as usize, fit)
            .map(|(row, place)| (row, parts.lanes.top() + place as f32 * ROW))
            .collect();
        let mut marks = vec![];
        for (row, y) in &shown {
            let mark = draw_row(&p, &rows[*row], &parts, *y, &axis, pointer.filter(|_| resp.hovered()));
            marks.extend(mark.map(|at| (*row, at)));
        }
        draw::ruler(&p, parts.ruler, &axis, &|t| axis.frame(t).to_string());
        draw::playhead_line(&p, &axis, parts.ruler.bottom(), parts.foot.bottom(), setup.time);
        let places = draw_keys(&p, &parts, &axis, rows, keys, &shown);

        states::focus_ring(ui, &resp);
        let mut out = Out {
            resp,
            axis,
            ruler: parts.ruler,
            lanes: parts.lanes,
            foot: parts.foot,
            locked: setup.locked.map(str::to_string),
            marks,
            eye: None,
            menu_row: None,
            acts: vec![],
        };
        if let Some(why) = setup.locked {
            self.held = None;
            self.select = SelectBox::default();
            self.view.hold(None);
            draw_locked(&p, rect.with_max_y(parts.foot.top()), why);
            if out.resp.clicked() || out.resp.drag_started() {
                out.acts.push(Act::Locked);
            }
            return out;
        }
        if hand.moves_view {
            draw::playhead(&p, parts.ruler, &axis, setup.time, &axis.frame(setup.time).to_string());
            return out;
        }
        let over = out.resp.hovered() && pointer.is_some_and(|at| parts.lanes.contains(at) && hit(&places, at).is_some());
        shows_grab(ui, over, matches!(self.held, Some(Held::Keys { .. })));
        self.end_grip(ui, &p, &mut out, setup, pointer);
        self.press(ui, &mut out, &parts, setup, &places, keys);
        self.drag(ui, &p, &mut out, setup, &places, keys, pointer);
        self.click(ui, &mut out, &parts, rows, &shown, &places, keys);
        draw::playhead(&p, parts.ruler, &axis, setup.time, &axis.frame(setup.time).to_string());
        out
    }

    /// The bars at the bottom and at the right, where there is more than shows.
    fn scroll_bars(&mut self, ui: &Ui, id: Id, parts: &Parts, axis: &Axis, (fit, most, rows, pinned): (usize, f32, usize, usize)) {
        if self.view.zoom() > 1.0 {
            let mut start = axis.start;
            let seen = (axis.right - axis.left) / axis.scale;
            if scroll::bar(ui, id.with("time bar"), parts.scroll, "Scroll through the time", &mut start, seen, axis.length) {
                self.view.scroll_to(start);
            }
        }
        if most > 0.0 {
            let top = parts.lanes.top() + pinned as f32 * ROW;
            let bar = Rect::from_min_max(pos2(parts.lanes.right(), top), parts.lanes.max + vec2(BAR_WIDE, 0.0));
            let (seen, all) = ((fit - pinned) as f32, (rows - pinned) as f32);
            scroll::bar(ui, id.with("rows bar"), bar, "Scroll through the rows", &mut self.top, seen, all);
        }
    }

    /// The bar at the clip's end on the ruler, which drags the length.
    fn end_grip<K>(&mut self, ui: &Ui, p: &Painter, out: &mut Out<K>, setup: &Setup, pointer: Option<Pos2>) {
        const GRIP: Vec2 = vec2(4.0, 14.0);
        let x = out.axis.x(setup.length) + END_PAD - GRIP.x;
        if x > out.ruler.right() || x < out.ruler.left() {
            return;
        }
        let grip = Rect::from_center_size(pos2(x, out.ruler.center().y), GRIP);
        let held = matches!(self.held, Some(Held::Length { .. }));
        let over = out.resp.hovered() && pointer.is_some_and(|q| grip.expand(gap::S).contains(q));
        p.rect_filled(grip, gap::XS, if held || over { TEXT } else { SEPARATOR });
        if held || (over && self.held.is_none()) {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            p.text(
                grip.left_center() - vec2(gap::S, 0.0),
                Align2::RIGHT_CENTER,
                format!("Ends at {:.2} s", setup.length),
                FontId::proportional(text::SMALL),
                TEXT,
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

    fn press<K: Clone>(&mut self, ui: &Ui, out: &mut Out<K>, parts: &Parts, setup: &Setup, places: &[(Pos2, usize)], keys: &[Key<K>]) {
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
        } else if out.resp.drag_started_by(PointerButton::Primary) && parts.lanes.contains(at) {
            let add = adds(ui);
            match hit(places, at) {
                Some(i) => {
                    self.held = Some(Held::Keys { at: keys[i].time });
                    out.acts.push(Act::Grab { key: keys[i].id.clone(), add });
                }
                None => {
                    self.select.start(at, add);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn drag<K: Clone>(
        &mut self,
        ui: &Ui,
        p: &Painter,
        out: &mut Out<K>,
        setup: &Setup,
        places: &[(Pos2, usize)],
        keys: &[Key<K>],
        pointer: Option<Pos2>,
    ) {
        let Some(at) = pointer else { return };
        match self.select.step(ui, at) {
            Some(Dragged::Open(area)) => draw_box(p, area, BORDER),
            Some(Dragged::Done(area, add)) => {
                let keys = places.iter().filter(|(k, _)| area.contains(*k)).map(|(_, i)| keys[*i].id.clone()).collect();
                out.acts.push(Act::Box { keys, add });
            }
            None => {}
        }
        let Some(held) = self.held else { return };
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
                    out.acts.push(Act::Move { time: by, value: 0.0 });
                }
                if !down {
                    out.acts.push(Act::Drop);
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
        ui: &Ui,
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
        let named = shown.iter().find(|(_, y)| parts.names.contains(at) && at.y >= *y && at.y < y + ROW).map(|(row, _)| *row);
        if out.resp.secondary_clicked() {
            out.menu_row = named;
            if let Some(i) = hit(places, at) {
                out.acts.push(Act::Menu(keys[i].id.clone()));
            }
        }
        if !out.resp.clicked() {
            return;
        }
        let add = adds(ui);
        if parts.names.contains(at) {
            let Some(row) = named else { return };
            if rows[row].eye.is_some() && at.x > eye_x(parts) - ICON / 2.0 {
                out.eye = Some(row);
            } else if rows[row].open.is_some() && at.x < arrow_x(parts, &rows[row]) + ICON {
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

/// Where a row's arrow starts, or its name when it has none.
fn arrow_x(parts: &Parts, row: &Row) -> f32 {
    parts.names.left() + gap::M + row.indent as f32 * INDENT
}

/// The middle of a row's eye.
fn eye_x(parts: &Parts) -> f32 {
    parts.names.right() - gap::M - ICON / 2.0
}

/// Returns the middle of the place for the row's `mark`.
fn draw_row(p: &Painter, row: &Row, parts: &Parts, y: f32, axis: &Axis, pointer: Option<Pos2>) -> Option<Pos2> {
    let name = Rect::from_min_max(pos2(parts.names.left(), y), pos2(parts.names.right(), y + ROW));
    let state = State::row(row.selected, pointer.is_some_and(|q| name.contains(q)));
    states::row(p, name, state);
    let mut x = arrow_x(parts, row);
    if let Some(open) = row.open {
        fold_icon(open).draw(p, pos2(x + ICON / 2.0, name.center().y), state.ink());
    }
    // A row with an icon and nothing to open keeps the arrow's room, so the icons stay in line.
    if row.open.is_some() || row.mark {
        x += ICON + gap::S;
    }
    let mark = row.mark.then(|| pos2(x + ICON / 2.0, name.center().y));
    if row.mark {
        x += ICON + gap::S;
    }
    let mut end = name.right() - gap::S;
    if let Some(open) = row.eye {
        let eye = if open { Icon::Eye } else { Icon::EyeOff };
        eye.draw(p, pos2(eye_x(parts), name.center().y), state.ink());
        end = eye_x(parts) - ICON / 2.0 - gap::S;
    }
    let ink = match (row.eye, row.selected) {
        (Some(false), _) => TEXT_MUTED,
        (_, true) => TEXT,
        _ => TEXT_SECONDARY,
    };
    let words = one_line(p, &row.name, FontId::proportional(text::BODY), ink, (end - x).max(0.0));
    p.galley(Align2::LEFT_CENTER.anchor_size(pos2(x, name.center().y), words.size()).min, words, ink);
    let lane = Rect::from_min_max(
        pos2((axis.x(0.0) - END_PAD).max(parts.lanes.left()), y + LANE_GAP),
        pos2((axis.x(axis.length) + END_PAD).min(parts.lanes.right()), y + ROW - LANE_GAP),
    );
    p.rect_filled(lane, ROUND, if row.selected { SELECTED } else { BAR });
    mark
}

/// Draws the keys of the rows on screen; returns where each is, with its place in `keys`.
fn draw_keys<K>(p: &Painter, parts: &Parts, axis: &Axis, rows: &[Row], keys: &[Key<K>], shown: &[(usize, f32)]) -> Vec<(Pos2, usize)> {
    let p = p.with_clip_rect(parts.lanes.intersect(p.clip_rect()));
    let mut places = vec![];
    for (i, key) in keys.iter().enumerate() {
        let Some((_, y)) = shown.iter().find(|(row, _)| *row == key.row) else { continue };
        let at = pos2(axis.x(key.time), y + ROW / 2.0);
        if !axis.in_view(at.x, END_PAD) {
            continue;
        }
        draw::key(&p, at, key.shape, rows[key.row].selected, key.on);
        if !key.note.is_empty() {
            let font = FontId::proportional(text::SMALL);
            p.text(at + vec2(REACH, 0.0), Align2::LEFT_CENTER, &key.note, font, TEXT_SECONDARY);
        }
        places.push((at, i));
    }
    places
}

/// Says over `rect` why it cannot be used now, where there is room.
pub(super) fn draw_locked(p: &Painter, rect: Rect, why: &str) {
    if rect.height() < 2.0 * ROW {
        return;
    }
    let room = (rect.width() - 2.0 * gap::L - ICON - gap::S).max(0.0);
    let words = p.layout(why.to_string(), FontId::new(text::BODY, medium()), TEXT_MUTED, room);
    let size = vec2(words.size().x + ICON + gap::S, words.size().y.max(ICON)) + vec2(2.0 * gap::L, 2.0 * gap::S);
    let plate = Rect::from_center_size(rect.center(), size);
    p.rect(plate, ROUND, DOCK, Stroke::new(BORDER, SEPARATOR), StrokeKind::Inside);
    Icon::Lock.draw(p, pos2(plate.left() + gap::L + ICON / 2.0, plate.center().y), TEXT_MUTED);
    let left = pos2(plate.left() + gap::L + ICON + gap::S, plate.center().y);
    p.galley(Align2::LEFT_CENTER.anchor_size(left, words.size()).min, words, TEXT_MUTED);
}
