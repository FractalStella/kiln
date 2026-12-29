//! Kiln's windows. They follow one rule: a window never resizes itself. egui's own window grows to the tallest thing it
//! ever held and keeps that height, or follows its content and jumps with every page and message.
//!
//! A size given with `default_size`, `default_height` or `fixed_size` is the size. A side that is not given is measured
//! while the window opens, then held. After that content that needs more room scrolls inside, and only the user's drag
//! changes the size (and Kiln's window, when it is too small for it). So a window whose pages, lists or messages change
//! while it is open needs a height of its own (`default_height`), a least one (`min_height`) or `room`: what it opens
//! with may be its shortest page. Its main buttons go in [`footer`], which stays in view when the content above scrolls.
//!
//! In a debug build a window that breaks the rule panics, so every test that opens one checks it.
mod held;
mod view;

pub use view::{footer, footer_block};

use crate::keyboard;
use egui::collapsing_header::CollapsingState;
use egui::{Align2, Context, Frame, Id, InnerResponse, LayerId, Margin, Order, Popup, Pos2, Rect, Ui, Vec2, Vec2b, WindowDrag, vec2};
use held::Held;
use kiln_look::sizes::gap;
use view::view;

/// egui's own sizes for a window that names none.
const DEFAULT_SIZE: Vec2 = vec2(340.0, 420.0);
const MIN_SIZE: Vec2 = vec2(96.0, 32.0);
/// Where egui keeps the drag handles of a window: under its layer, by these names (egui's `do_resize_interaction`).
const EDGES: [&str; 8] = ["right", "left", "bottom", "top", "right_bottom", "right_top", "left_bottom", "left_top"];

/// `design` wide, but never wider than Kiln's window less a gap each side: a small window shows it narrower, not cut off.
pub fn fit_width(ctx: &Context, design: f32) -> f32 {
    design.min(ctx.content_rect().width() - 2.0 * gap::L)
}

/// Whether the window wasn't open at `place` in the last frame. Only then it is put there: a window that is moved by its
/// title ignores egui's `current_pos` once it is open, so for that one frame it is not such a window.
fn is_new_place(ctx: &Context, id: Id, place: Pos2) -> bool {
    let frame = ctx.cumulative_frame_nr();
    let key = id.with("kiln_place");
    let last = ctx.data_mut(|d| {
        let last = d.get_temp::<(Pos2, u64)>(key);
        d.insert_temp(key, (place, frame));
        last
    });
    last.is_none_or(|(was, seen)| was != place || frame > seen + 1)
}

/// The size rule for a container that is as large as its content (a modal, a drop-down panel): `add` is measured while
/// the container opens, then keeps that size and scrolls. `room` is extra height for what shows up later.
pub fn still<R>(ui: &mut Ui, id: Id, margin: Margin, room: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let key = id.with("kiln_held_size");
    let ctx = ui.ctx().clone();
    let mut held = Held::load(&ctx, key);
    if let Some(size) = held.size {
        ui.set_max_size(size.min(ctx.content_rect().size()));
    }
    let settled = held.size.is_some();
    let (inner, more) = view(ui, Vec2b::from(settled), settled, margin, add);
    let size = ui.min_rect().size();
    if settled {
        held.drawn(&ctx, size, false);
    } else if !ui.is_sizing_pass() {
        held.measure(&ctx, size + more + vec2(0.0, room));
    }
    ctx.data_mut(|d| d.insert_temp(key, held));
    inner
}

/// A window that keeps its size.
#[must_use = "call `show`"]
pub struct Window<'a> {
    window: egui::Window<'a>,
    id: Id,
    frame: Option<Frame>,
    open: Option<&'a mut bool>,
    esc_closes: bool,
    order: Order,
    width: Option<f32>,
    height: Option<f32>,
    fixed: Option<Vec2>,
    room: f32,
    min: Vec2,
    max: Vec2,
    resizable: bool,
    /// Where `current_pos` puts it.
    place: Option<Pos2>,
}

impl<'a> Window<'a> {
    /// The title is the window's id too: one that changes needs `id`.
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        let id = Id::unique(&title);
        Self {
            window: egui::Window::new(title).id(id),
            id,
            frame: None,
            open: None,
            esc_closes: true,
            order: Order::Middle,
            width: None,
            height: None,
            fixed: None,
            room: 0.0,
            min: MIN_SIZE,
            max: Vec2::INFINITY,
            resizable: true,
            place: None,
        }
    }

    /// Changes egui's own window.
    fn with(mut self, change: impl FnOnce(egui::Window<'a>) -> egui::Window<'a>) -> Self {
        self.window = change(self.window);
        self
    }

    /// Its own id.
    pub fn id(mut self, id: Id) -> Self {
        self.id = id;
        self.with(|w| w.id(id))
    }

    /// Gives it a cross. Esc closes it too, the top one first when several are open.
    pub fn open(mut self, open: &'a mut bool) -> Self {
        self.open = Some(open);
        self
    }

    /// `false` for a tool panel that floats beside the work, where Esc means something else, or while a key is recorded.
    pub fn esc_closes(mut self, closes: bool) -> Self {
        self.esc_closes = closes;
        self
    }

    /// In front of or behind other windows.
    pub fn order(mut self, order: Order) -> Self {
        self.order = order;
        self.with(|w| w.order(order))
    }

    /// Whether it can be folded to its title.
    pub fn collapsible(self, collapsible: bool) -> Self {
        self.with(|w| w.collapsible(collapsible))
    }

    /// Whether it has a title.
    pub fn title_bar(self, title_bar: bool) -> Self {
        self.with(|w| w.title_bar(title_bar))
    }

    /// Keeps it at a corner or an edge of Kiln's window.
    pub fn anchor(self, align: Align2, offset: impl Into<Vec2>) -> Self {
        self.with(|w| w.anchor(align, offset))
    }

    /// Which point of it stands at its position.
    pub fn pivot(self, pivot: Align2) -> Self {
        self.with(|w| w.pivot(pivot))
    }

    /// Keeps it inside `room`.
    pub fn constrain_to(self, room: Rect) -> Self {
        self.with(|w| w.constrain_to(room))
    }

    /// Where it opens the first time.
    pub fn default_pos(self, pos: impl Into<Pos2>) -> Self {
        self.with(|w| w.default_pos(pos))
    }

    /// Puts it there when it opens and whenever `pos` becomes another one. In between the user can move it.
    pub fn current_pos(mut self, pos: impl Into<Pos2>) -> Self {
        self.place = Some(pos.into());
        self
    }

    /// Another ground and edge than a window has.
    pub fn frame(mut self, frame: Frame) -> Self {
        self.frame = Some(frame);
        self
    }

    /// Whether the user can drag its edges.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// The width it opens with.
    pub fn default_width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The height it opens with.
    pub fn default_height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// The size it opens with.
    pub fn default_size(self, size: impl Into<Vec2>) -> Self {
        let size = size.into();
        self.default_width(size.x).default_height(size.y)
    }

    /// The size, never measured and never dragged. It may follow Kiln's window.
    pub fn fixed_size(mut self, size: impl Into<Vec2>) -> Self {
        self.fixed = Some(size.into());
        self.resizable(false)
    }

    /// The least width.
    pub fn min_width(mut self, width: f32) -> Self {
        self.min.x = width;
        self
    }

    /// For a window that opens on its shortest page: the least height it opens with.
    pub fn min_height(mut self, height: f32) -> Self {
        self.min.y = height;
        self
    }

    /// Extra height, over what it opens with, for a message or a list that shows up later.
    pub fn room(mut self, height: f32) -> Self {
        self.room = height;
        self
    }

    /// The most width.
    pub fn max_width(mut self, width: f32) -> Self {
        self.max.x = width;
        self
    }

    /// The most height.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max.y = height;
        self
    }

    /// Draws it while it is open.
    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> Option<InnerResponse<Option<R>>> {
        let Self { window, id, frame, open, esc_closes, order, width, height, fixed, room, min, max, resizable, place } = self;
        let mut stays = open.as_deref().copied().unwrap_or(true);
        let menu_was_open = Popup::is_any_open(ctx);
        let window = if open.is_some() { window.open(&mut stays) } else { window };
        let window = match place {
            Some(place) if is_new_place(ctx, id, place) => window.current_pos(place).drag_area(WindowDrag::Off),
            _ => window,
        };
        let key = id.with("kiln_held_size");
        // A size the user dragged is kept between runs, as egui does.
        let by_hand_key = id.with("kiln_size_by_hand");
        let mut held = Held::load(ctx, key);
        if held.size.is_none() && resizable {
            held.size = ctx.data_mut(|d| d.get_persisted::<[f32; 2]>(by_hand_key)).map(Vec2::from);
        }
        let asked = fixed.is_some() && fixed != held.size;
        held.size = fixed.or(held.size);
        let settled = held.size.is_some();
        let edge = Id::unique(LayerId::new(order, id)).with("edge_drag");
        // Not in the frame it opens in: a drag then began on the window before it closed, and must not change the size it had.
        let by_hand =
            settled && resizable && held.shown.is_some() && ctx.dragged_id().is_some_and(|d| EDGES.iter().any(|e| d == edge.with(e)));
        let given = vec2(width.unwrap_or(DEFAULT_SIZE.x), height.unwrap_or(DEFAULT_SIZE.y)).max(min).min(max);
        // Held to one size except under a drag. Not egui's `fixed_size`, which would take the drag handles away.
        let (least, most) = if by_hand { (min, max) } else { (held.size.unwrap_or(given), held.size.unwrap_or(given)) };
        let frame = frame.unwrap_or_else(|| Frame::window(&ctx.global_style()));
        let fill = Vec2b::new(settled || width.is_some(), settled || height.is_some());
        let out = window
            .resizable(resizable)
            .min_size(least)
            .max_size(most)
            // The margin goes inside the view, so its scroll bars sit at the window's edge.
            .frame(frame.inner_margin(Margin::ZERO))
            .title_frame(frame)
            .show(ctx, |ui| {
                let sizing = ui.is_sizing_pass();
                let (inner, more) = view(ui, fill, settled, frame.inner_margin, add);
                if sizing && by_hand {
                    // egui asks for the least width at the start of a drag; without it the drag could cut the content.
                    ui.set_min_width(ui.min_rect().width() + more.x);
                }
                (inner, more, sizing)
            });
        if let Some(open) = open {
            // A closed window is still drawn while it fades out.
            if stays && out.is_some() && esc_closes && keyboard::esc_closes(ctx, LayerId::new(order, id), menu_was_open) {
                stays = false;
            }
            *open = stays;
        }
        let out = out?;
        let outer = out.response.rect.size();
        // Folded to its title, or on its way: the size is kept for when it is open again.
        let folded = CollapsingState::load(ctx, id.with("collapsing")).is_some_and(|c| c.openness(ctx) < 1.0);
        let inner = match out.inner {
            None => None,
            Some((inner, ..)) if folded => Some(inner),
            Some((inner, more, sizing)) => {
                if !sizing && !settled {
                    let natural = outer + more;
                    // Wider than `max` when the content is: a cut row is worse than a wide window.
                    let width = natural.x.max(min.x);
                    held.measure(ctx, vec2(width, height.unwrap_or(natural.y + room).max(min.y).min(max.y)));
                } else if !sizing {
                    if by_hand && held.shown.is_some_and(|(before, _)| before != outer) {
                        held.size = Some(outer);
                        ctx.data_mut(|d| d.insert_persisted(by_hand_key, [outer.x, outer.y]));
                    }
                    held.drawn(ctx, outer, by_hand || asked);
                }
                Some(inner)
            }
        };
        if folded {
            held.shown = None;
        }
        ctx.data_mut(|d| d.insert_temp(key, held));
        Some(InnerResponse::new(inner, out.response))
    }
}
