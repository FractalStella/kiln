//! What shows round a selection: the line that runs round it, the loops that are drawn, and under it a small bar with what is done
//! with it most.
use crate::actions::{ACTIONS, DESELECT, ERASE_SELECTION, FILL_SELECTION, GROW, INVERT, SHRINK, SOFTEN, TRANSFORM};
use crate::hand::Does;
use crate::module::Paint;
use crate::select_values::amounts;
use crate::selecting::Selects;
use egui::{Align2, Area, CornerRadius, Id, Margin, Order, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2};
use kiln_controls::Button;
use kiln_controls::menu::Item;
use kiln_look::colours::{BACKGROUND, TEXT};
use kiln_look::sizes::{CONTROL, gap};
use kiln_look::{Icon, card};
use kiln_nodes::board::Place;
use kiln_selections::Selection;
use kiln_window::{Module, Requests};
use kiln_work::board::Sheet;
use kiln_work::canvas::View;
use std::time::Duration;

/// The light dashes on the dark line: how long one is, how long it and the gap after it are, and how far they run in a second. In
/// points on screen.
const DASH: f32 = 5.0;
const PERIOD: f32 = 9.0;
const RUNS: f64 = 8.0;
/// How often they move on.
const EVERY: Duration = Duration::from_millis(60);
const DARK: f32 = 2.0;
const LIGHT: f32 = 1.0;
/// A selection with more pieces of line in view than this, such as one of noise, has no dashes: nobody would see them.
const MOST_LINES: usize = 4000;
/// About how wide the bar is, for the first frame.
const WIDE: f32 = 220.0;

impl Paint {
    /// Draws the lines of everything that is selected, or is about to be.
    pub(crate) fn draw_selection(&self, ui: &Ui, canvas: Place, sheet: &Sheet) {
        // The box shows where its piece is.
        let Some(sheets) = self.canvases.get(&canvas).filter(|_| !self.boxed_on(canvas)) else { return };
        let (p, view, ctx) = (ui.painter().with_clip_rect(sheet.view.rect.intersect(ui.clip_rect())), &sheet.view, ui.ctx());
        let drag = self.drag.as_ref().filter(|drag| drag.canvas == canvas).map(|drag| &drag.does);
        let selects = if let Some(Does::Select(selects)) = drag { Some(selects) } else { None };
        let all = [sheets.painting.selection(), selects.and_then(Selects::beside)];
        let has_focus = ctx.input(|i| i.focused);
        let run = if has_focus { (ctx.input(|i| i.time) * RUNS).rem_euclid(f64::from(PERIOD)) as f32 } else { 0.0 };
        for selection in all.iter().flatten() {
            outline(&p, view, selection, run);
        }
        if has_focus && all.iter().any(Option::is_some) {
            ctx.request_repaint_after(EVERY);
        }
        let on_screen = |points: &[[f32; 2]]| points.iter().map(|[x, y]| view.to_screen(pos2(*x, *y))).collect::<Vec<Pos2>>();
        if let Some(selects) = selects {
            open_line(&p, on_screen(selects.open()));
        }
        if let Some(polygon) = self.polygon.as_ref().filter(|polygon| polygon.canvas == canvas) {
            let mut points = on_screen(&polygon.points);
            let first = points[0];
            points.extend(kiln_work::Pointer::of(ctx).pos.filter(|_| sheet.tool.is_some()));
            open_line(&p, points);
            p.circle_filled(first, gap::S, BACKGROUND);
            p.circle_filled(first, gap::XS, TEXT);
        }
    }

    /// The bar under what is selected, while a tool that selects is in use and nothing goes on.
    pub(crate) fn selection_bar(&mut self, ui: &Ui, canvas: Place, sheet: &Sheet, kiln: &mut Requests) {
        let is_free = self.drag.is_none() && self.boxed.is_none() && self.polygon.is_none() && self.frame.is_none();
        if !sheet.is_open || !is_free || !self.kit.tool().selects() || self.resizing.is_some() {
            return;
        }
        let Some(selection) = self.canvases.get(&canvas).and_then(|sheets| sheets.painting.selection()) else { return };
        let (area, ctx) = (selection.area(), ui.ctx().clone());
        let part = Rect::from_min_size(pos2(area.x as f32, area.y as f32), vec2(area.w as f32, area.h as f32));
        let room = sheet.view.rect.shrink(gap::M);
        let at = sheet.view.part_to_screen(part);
        if !at.intersects(room) {
            return;
        }
        let id = Id::unique(("paint_selection_bar", ctx.viewport_id()));
        let size = ctx.data(|data| data.get_temp::<Vec2>(id)).unwrap_or(vec2(WIDE, CONTROL + gap::M));
        let pill = Area::new(id).order(Order::Middle).pivot(Align2::CENTER_TOP).fixed_pos(bar_at(at, size, room)).constrain_to(room);
        let mut asked = None;
        let shown = pill.show(&ctx, |ui| {
            let round = CornerRadius::same((CONTROL / 2.0 + gap::S) as u8);
            let frame = card().outer_margin(Margin::ZERO).inner_margin(Margin::same(gap::S as i8)).corner_radius(round);
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap::XS;
                    for id in [FILL_SELECTION, ERASE_SELECTION, TRANSFORM, DESELECT, INVERT, GROW, SHRINK] {
                        let (about, off) = (ACTIONS.get(id), self.now(id, Some(canvas)).off);
                        let button = Button::icon(about.icon.unwrap_or(Icon::Dots), about.name).tip(about.tip);
                        if button.keys(ACTIONS.keys(&ctx, id)).on_if(off.is_none()).why_off(off.unwrap_or_default()).show(ui).clicked() {
                            asked = Some(id);
                        }
                    }
                    let more = Button::icon(Icon::Dots, "More").tip("A soft edge, and how many pixels Grow, Shrink and the border take");
                    more.menu_that_stays(ui, |ui| {
                        let about = ACTIONS.get(SOFTEN);
                        let soften = Item::new(about.name).icon(Icon::Liquid).tip(about.tip);
                        if soften.show(ui).clicked() {
                            asked = Some(SOFTEN);
                            ui.close();
                        }
                        ui.separator();
                        amounts(ui, &mut self.kit.picks);
                    });
                });
            });
        });
        let now = shown.response.rect.size();
        if now != size {
            ctx.data_mut(|data| data.insert_temp(id, now));
            ctx.request_repaint();
        }
        if let Some(action) = asked {
            self.run(ACTIONS.get(action), Some(canvas), kiln);
        }
    }
}

/// Where the middle of the upper edge of the bar is: just under what is selected, above it when there is no room, or else inside
/// its lower edge.
fn bar_at(at: Rect, size: Vec2, room: Rect) -> Pos2 {
    let (top, bottom) = (at.top().max(room.top()), at.bottom().min(room.bottom()));
    let (below, above) = (bottom + gap::M, top - size.y - gap::M);
    let y = if below + size.y <= room.bottom() {
        below
    } else if above >= room.top() {
        above
    } else {
        (bottom - size.y - gap::M).clamp(room.top(), (room.bottom() - size.y).max(room.top()))
    };
    let half = size.x / 2.0;
    pos2(at.center().x.clamp(room.left() + half, (room.right() - half).max(room.left() + half)), y)
}

/// The line round a selection, with dashes that came so far.
fn outline(p: &Painter, view: &View, selection: &Selection, run: f32) {
    let (area, clip) = (selection.area(), p.clip_rect());
    let on_screen = |[x, y]: [f32; 2]| view.to_screen(pos2(area.x as f32 + x, area.y as f32 + y));
    let lines = selection.lines().iter().map(|line| line.map(on_screen));
    let lines: Vec<[Pos2; 2]> = lines.filter(|[from, to]| Rect::from_two_pos(*from, *to).intersects(clip)).collect();
    p.extend(lines.iter().map(|line| Shape::line_segment(*line, Stroke::new(DARK, BACKGROUND))));
    let light = Stroke::new(LIGHT, TEXT);
    if lines.len() > MOST_LINES {
        p.extend(lines.iter().map(|line| Shape::line_segment(*line, light)));
        return;
    }
    for [from, to] in lines {
        let long = from.distance(to);
        if long <= 0.0 {
            continue;
        }
        let way = (to - from) / long;
        // Counted from the corner of the screen, so that the dashes go on round a corner.
        let phase = (from.x + from.y) * (way.x + way.y).signum() + run;
        // Only what is in view: a line can be thousands of points long.
        let (first, last) = in_view(from, way, long, clip);
        let mut at = first - (first + phase).rem_euclid(PERIOD);
        while at < last {
            let (start, end) = (at.max(first), (at + DASH).min(last));
            if end > start {
                p.line_segment([from + way * start, from + way * end], light);
            }
            at += PERIOD;
        }
    }
}

/// From where to where a line is at most in view, along it.
fn in_view(from: Pos2, way: Vec2, long: f32, clip: Rect) -> (f32, f32) {
    let middle = (clip.center() - from).dot(way);
    let half = clip.size().length() / 2.0;
    ((middle - half).clamp(0.0, long), (middle + half).clamp(0.0, long))
}

/// A loop that is not closed yet.
fn open_line(p: &Painter, points: Vec<Pos2>) {
    if points.len() > 1 {
        p.add(Shape::line(points.clone(), Stroke::new(DARK, BACKGROUND)));
        p.add(Shape::line(points, Stroke::new(LIGHT, TEXT)));
    }
}
