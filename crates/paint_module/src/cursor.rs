//! Paint's own pointer over a canvas. The system has none that looks like a brush or a picker, so it is hidden, and this shows:
//! the edge of the brush, a small cross on the pixel, and the tool beside it.
use crate::cropping::Grip as Grab;
use crate::hand::Does;
use crate::kit::Tool;
use crate::module::{Paint, Sheets};
use crate::place::{Grip, handle, stands};
use crate::selecting::join_of;
use egui::{Align2, Context, CursorIcon, FontId, Id, LayerId, Order, Painter, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use kiln_brushes::hard::Tip;
use kiln_brushes::settings::key;
use kiln_brushes::{Brush, pressed, ring};
use kiln_controls::colour::{SWATCH_ROUND, swatch};
use kiln_look::Icon;
use kiln_look::colours::{BACKGROUND, DOCK, TEXT};
use kiln_look::sizes::{BORDER, ROUND, gap, text};
use kiln_nodes::board::Place;
use kiln_selections::Join;
use kiln_window::Requests;
use kiln_work::Pointer;
use kiln_work::board::Sheet;
use kiln_work::canvas::View;

/// Everything here is drawn dark and wide, and light over that, so that it shows on any picture.
const WIDE: f32 = 3.0;
const THIN: f32 = 1.2;
/// An edge smaller than this on screen is hard to see, so the tool shows beside it.
const SMALL: f32 = 4.0;
/// The arms of the cross: from so far from the pointer to so far.
const CROSS: [f32; 2] = [2.0, 7.0];
/// Where the tool stands from the pointer, beside it what a selection does with the one before, and its name after another one was taken.
const TOOL: Vec2 = vec2(13.0, 13.0);
const BADGE: Vec2 = vec2(30.0, 13.0);
const NAME: Vec2 = vec2(18.0, -16.0);
/// The same beside the tool of the picker, whose colours may stand above or below.
const NAME_OF_PICKER: Vec2 = vec2(24.0, 2.0);
/// How long that name shows, in seconds.
const NAMED: f64 = 1.0;
/// Half the arrow that shows while the brush is sized, and its heads.
const ARROW: f32 = 8.0;
const HEAD: f32 = 3.0;
/// The colour that the picker would take: how far it stands from the pointer, and how wide it is. Round it is the one of now.
const LOUPE: f32 = 28.0;
const LOUPE_RING: f32 = 34.0;
const LOUPE_SIDE: f32 = 16.0;
/// A tip that says nothing of its shape is round, with so many points.
const POINTS: usize = 48;

/// What the pointer looks like over the box of a transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mark {
    /// It is on nothing.
    Nothing,
    Move,
    Turn,
    /// An arrow that goes this way.
    Pull(Vec2),
    /// The brush that pushes the pixels about.
    Ring,
}

impl Paint {
    /// Draws the pointer over this canvas, when it is there.
    pub(crate) fn cursor(&mut self, ctx: &Context, canvas: Place, sheet: &Sheet, kiln: &Requests) {
        let window = ctx.viewport_id();
        let works = self.has_hand_on(canvas, window);
        let is_over = sheet.tool.as_ref().is_some_and(|tool| tool.contains_pointer());
        let Some(at) = Pointer::of(ctx).pos.filter(|_| (is_over || works) && !kiln.closing) else { return };
        ctx.set_cursor_icon(CursorIcon::None);
        // Over what was drawn after this canvas too: a large brush reaches past its edge.
        let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("paint_pointer"))).with_clip_rect(sheet.view.rect);
        let zoom = sheet.view.zoom;
        let (size, opacity) = self.kit.size().unzip();
        let (radius, opacity) = (size.unwrap_or_default() / 2.0 * zoom, opacity.flatten());
        if let Some(hold) = self.held(window) {
            size_ring(&p, hold.centre, radius, &format!("{:.1} px", size.unwrap_or_default()));
            return arrow(&p, at, (at - hold.centre).normalized());
        }
        let drag = self.drag.as_ref().filter(|_| works).map(|drag| &drag.does);
        // Over a guide, a ruler or a handle the tool does nothing.
        let is_on_aid = matches!(drag, Some(Does::Aid(_))) || drag.is_none() && self.is_on_aid(canvas, sheet, at);
        if is_on_aid {
            return icon(&p, at, Icon::Move);
        }
        if let Some(mark) = self.mark(canvas, sheet, at, drag.is_some()) {
            return match mark {
                Mark::Move => icon(&p, at, Icon::Move),
                Mark::Turn => icon(&p, at, Icon::Rotate),
                Mark::Pull(way) => arrow(&p, at, way),
                Mark::Ring => {
                    let tip = Tip { size: self.kit.picks.liquify_size.round() as i32, round: true };
                    tip_edge(&p, &sheet.view, at, tip);
                    cross(&p, at);
                }
                Mark::Nothing => {
                    cross(&p, at);
                    self.name(ctx, &p, at + NAME);
                }
            };
        }
        if self.kit.tool() == Tool::Move && !ctx.input(|i| i.modifiers.alt && !works) {
            self.grip_mark(&p, canvas, sheet, at);
            return self.name(ctx, &p, at + NAME);
        }
        if let Some(Does::Size { from, moved: true, .. }) = drag {
            let percent = opacity.map(|opacity| format!("   {opacity:.0} %")).unwrap_or_default();
            let words = format!("{:.1} px{percent}", size.unwrap_or_default());
            size_ring(&p, *from, radius, &words);
            return arrow(&p, at, Vec2::X);
        }
        let badge = self.join_mark(ctx, drag.is_some());
        let is_stroke = matches!(drag, Some(Does::Stroke { .. } | Does::Shape { .. }));
        let picks = match drag {
            Some(Does::Pick(_)) => true,
            Some(_) => false,
            // With these tools Alt takes away from what is selected.
            None if self.takes_away() => false,
            None => self.kit.tool() == Tool::Picker || ctx.input(|i| i.modifiers.alt),
        };
        if picks {
            self.loupe(&p, canvas, sheet, at);
        } else if let Some(brush) = self.kit.brush() {
            // A pen that only hovers shows the size of a firm press.
            let pressure = self.points.get(&window).filter(|_| is_stroke).map_or(1.0, |points| points.pressure());
            let edge = edge_of(brush, &sheet.view, at, radius * pressed(brush, pressure));
            p.add(Shape::closed_line(edge.clone(), Stroke::new(WIDE - 1.0, BACKGROUND)));
            p.add(Shape::closed_line(edge, Stroke::new(BORDER, TEXT)));
            if let Some(sheets) = self.canvases.get(&canvas).filter(|_| self.kit.copies()) {
                source_mark(&p, sheets, sheet, at, radius, self.kit.copies_along || is_stroke);
            }
        }
        if let Some(tip) = self.kit.tip().filter(|_| !picks) {
            tip_edge(&p, &sheet.view, at, tip);
        }
        cross(&p, at);
        if let Some(badge) = badge {
            icon(&p, at + BADGE, badge);
        }
        let tool = if picks { Tool::Picker } else { self.kit.tool() };
        // Beside a stroke it would lie on what is being drawn.
        if picks || (!is_stroke && 2.0 * radius < SMALL) {
            icon(&p, at + TOOL, tool.icon());
        }
        self.name(ctx, &p, at + if picks { NAME_OF_PICKER } else { NAME });
    }

    /// What the box of a transform or the frame of a crop would do here. None when neither is there.
    fn mark(&self, canvas: Place, sheet: &Sheet, at: Pos2, is_held: bool) -> Option<Mark> {
        if let Some(boxed) = self.boxed.as_ref().filter(|boxed| boxed.canvas == canvas) {
            return Some(boxed.mark(&sheet.view, at));
        }
        let frame = self.frame_on(canvas)?;
        let to = sheet.view.to_picture(at);
        Some(match frame.held().filter(|_| is_held) {
            Some(Grab::Pull(way, _)) => Mark::Pull(frame.way(&sheet.view, way)),
            Some(Grab::Move(..)) => Mark::Move,
            Some(Grab::New(_)) => Mark::Nothing,
            None => match frame.handle_at(&sheet.view, at) {
                Some(way) => Mark::Pull(frame.way(&sheet.view, way)),
                None if frame.area.contains([to.x.floor() as i32, to.y.floor() as i32]) => Mark::Move,
                None => Mark::Nothing,
            },
        })
    }

    /// Whether Alt is for the selection, and not for a colour.
    pub(crate) fn takes_away(&self) -> bool {
        self.kit.tool().selects() && !(self.kit.tool() == Tool::Lasso && self.kit.picks.fills)
    }

    /// What a new selection does with the one that is there, when it does not take its place.
    fn join_mark(&self, ctx: &Context, is_held: bool) -> Option<Icon> {
        if !self.takes_away() || is_held {
            return None;
        }
        match join_of(self.kit.picks.join, ctx.input(|i| i.modifiers)) {
            Join::Replace => None,
            Join::Add => Some(Icon::Plus),
            Join::Take => Some(Icon::Minus),
            Join::Both => Some(Icon::Mask),
        }
    }

    /// What the Move tool would do here: arrows the way a handle pulls, or those of moving and turning.
    fn grip_mark(&self, p: &Painter, canvas: Place, sheet: &Sheet, at: Pos2) {
        let lies = self.canvases.get(&canvas).and_then(Sheets::placed).map(|(_, lies)| lies);
        match (self.grip(canvas, sheet, at), lies) {
            (Some(Grip::Scale(way)), Some(lies)) => {
                let [[x, y], [u, v]] = [handle(&lies, way), stands(&lies).middle];
                arrow(p, at, vec2(x - u, y - v).normalized());
            }
            (Some(Grip::Turn), _) => icon(p, at, Icon::Rotate),
            (Some(Grip::Move), _) => icon(p, at, Icon::Move),
            _ => {
                cross(p, at);
                icon(p, at + TOOL, Icon::Move);
            }
        }
    }

    /// The name of a tool that was just taken.
    fn name(&mut self, ctx: &Context, p: &Painter, at: Pos2) {
        let Some(since) = self.kit.taken.map(|taken| ctx.input(|i| i.time) - taken) else { return };
        if since > NAMED {
            self.kit.taken = None;
            return;
        }
        let left = (1.0 - (since / NAMED) as f32).clamp(0.0, 1.0).sqrt();
        label(p, at, Align2::LEFT_TOP, self.kit.tool().action().name, left);
        ctx.request_repaint();
    }

    /// The colour under the pointer, with the one that it would take the place of around it.
    fn loupe(&mut self, p: &Painter, canvas: Place, sheet: &Sheet, at: Pos2) {
        let (pen, across, all) = (sheet.view.to_picture(at), self.kit.pick_size, self.kit.picks_all);
        let Some(seen) = self.canvases.get_mut(&canvas).and_then(|sheets| sheets.colour_at((pen.x, pen.y), across, all)) else { return };
        let room = p.clip_rect();
        let reach = LOUPE + LOUPE_RING / 2.0;
        let x = if at.x + reach > room.right() { -LOUPE } else { LOUPE };
        let y = if at.y - reach < room.top() { LOUPE } else { -LOUPE };
        let middle = at + vec2(x, y);
        let which = if let Some(Does::Pick(which)) = self.drag.as_ref().map(|drag| &drag.does) { *which } else { 0 };
        for (side, colour) in [(LOUPE_RING, self.kit.colours[which]), (LOUPE_SIDE, seen)] {
            let square = Rect::from_center_size(middle, Vec2::splat(side));
            p.rect_filled(square.expand(2.0 * BORDER), SWATCH_ROUND, BACKGROUND);
            p.rect_filled(square.expand(BORDER), SWATCH_ROUND, TEXT);
            p.rect_filled(square, SWATCH_ROUND, DOCK);
            swatch(p, square, colour.map(|[r, g, b]| [r, g, b, 255]));
        }
    }
}

/// The edge of what one stamp of a brush shows, as it lies on the canvas.
fn edge_of(brush: &Brush, view: &View, at: Pos2, radius: f32) -> Vec<Pos2> {
    let mut edge = ring(brush);
    if edge.iter().all(|(x, y)| *x == 0.0 && *y == 0.0) {
        edge = (0..POINTS).map(|n| (n as f32 / POINTS as f32 * std::f32::consts::TAU).sin_cos()).map(|(y, x)| (x, y)).collect();
    }
    // A flat brush still has an edge.
    let flat = (brush.num(key::ROUNDNESS) / 100.0).clamp(0.01, 1.0);
    let (sin, cos) = brush.num(key::ANGLE).to_radians().sin_cos();
    let turned = |(x, y): (f32, f32)| {
        let (x, y) = (x * radius, y * radius * flat);
        at + view.way_to_screen(vec2(x * cos - y * sin, x * sin + y * cos)) / view.zoom
    };
    edge.into_iter().map(turned).collect()
}

/// The edge of a tip of whole pixels, on the pixels that it would paint.
fn tip_edge(p: &Painter, view: &View, at: Pos2, tip: Tip) {
    let pixel = view.to_picture(at).floor();
    let square = tip.area([pixel.x as i32, pixel.y as i32]);
    let square = Rect::from_min_size(pos2(square.x as f32, square.y as f32), vec2(square.w as f32, square.h as f32));
    let edge: Vec<Pos2> = if tip.round {
        let of = |n: usize| square.center() + Vec2::angled(n as f32 / POINTS as f32 * std::f32::consts::TAU) * square.width() / 2.0;
        (0..POINTS).map(|n| view.to_screen(of(n))).collect()
    } else {
        view.corners(square).into()
    };
    p.add(Shape::closed_line(edge.clone(), Stroke::new(WIDE - 1.0, BACKGROUND)));
    p.add(Shape::closed_line(edge, Stroke::new(BORDER, TEXT)));
}

/// Where a copying brush copies from: where the next stroke would when it goes along, else where the user clicked.
fn source_mark(p: &Painter, sheets: &Sheets, sheet: &Sheet, at: Pos2, radius: f32, goes_along: bool) {
    let Some([x, y]) = sheets.source else { return };
    let from = match sheets.far.filter(|_| goes_along) {
        Some((x, y)) => at + sheet.view.way_to_screen(vec2(x as f32, y as f32)),
        None => sheet.view.to_screen(pos2(x as f32 + 0.5, y as f32 + 0.5)),
    };
    p.circle_stroke(from, radius, Stroke::new(WIDE, BACKGROUND));
    p.circle_stroke(from, radius, Stroke::new(THIN, TEXT));
    for way in [Vec2::X, Vec2::Y] {
        line(p, from - way * CROSS[1], from + way * CROSS[1]);
    }
}

/// The ring of a brush that is being sized, with what it is now under it.
fn size_ring(p: &Painter, centre: Pos2, radius: f32, words: &str) {
    p.circle_stroke(centre, radius + BORDER, Stroke::new(BORDER, BACKGROUND));
    p.circle_stroke(centre, radius, Stroke::new(BORDER, TEXT));
    label(p, centre + vec2(0.0, radius + gap::M), Align2::CENTER_TOP, words, 1.0);
}

/// Words on a dark ground beside the pointer, as strong as `strength` (0 to 1). They stay in sight.
fn label(p: &Painter, at: Pos2, align: Align2, words: &str, strength: f32) {
    let words = p.layout_no_wrap(words.into(), FontId::proportional(text::SMALL), TEXT.gamma_multiply(strength));
    let margin = vec2(gap::M, gap::S);
    let room = p.clip_rect().shrink(gap::M);
    let corner = align.anchor_size(at, words.size() + 2.0 * margin).min;
    let corner = corner.min(room.max - words.size() - 2.0 * margin).max(room.min);
    p.rect_filled(Rect::from_min_size(corner, words.size() + 2.0 * margin), ROUND, DOCK.gamma_multiply(strength));
    p.galley(corner + margin, words, TEXT);
}

/// The small cross on the pixel.
fn cross(p: &Painter, at: Pos2) {
    for way in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        line(p, at + way * CROSS[0], at + way * CROSS[1]);
    }
}

fn line(p: &Painter, from: Pos2, to: Pos2) {
    for (width, ink) in [(WIDE, BACKGROUND), (THIN, TEXT)] {
        p.line_segment([from, to], Stroke::new(width, ink));
    }
}

/// An arrow with two heads through `at`.
fn arrow(p: &Painter, at: Pos2, way: Vec2) {
    line(p, at - way * (ARROW - HEAD), at + way * (ARROW - HEAD));
    for way in [way, -way] {
        let (tip, side) = (at + way * ARROW, way.rot90() * HEAD);
        let head = vec![tip, tip - way * HEAD * 1.3 + side, tip - way * HEAD * 1.3 - side];
        p.add(Shape::convex_polygon(head, TEXT, Stroke::new(BORDER, BACKGROUND)));
    }
}

fn icon(p: &Painter, at: Pos2, icon: Icon) {
    for way in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        icon.draw(p, at + way, BACKGROUND);
    }
    icon.draw(p, at, TEXT);
}
