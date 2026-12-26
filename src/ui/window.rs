//! Kiln's windows. They mirror egui's builder method for method, so a call site reads the same, and add one
//! rule: a window never resizes itself (owner, 2026-12-22). egui's own window grows to the tallest thing it ever held
//! and keeps that height, or follows its content and jumps with every page and message.
//!
//! The rule: a size given with `default_size`, `default_height` or `fixed_size` is the size. A side that is not given
//! is measured while the window opens, then held. After that content that needs more room scrolls inside, and only the
//! user's drag changes the size (and Kiln's window, when it is too small for it). So a window whose pages, lists or
//! messages change while it is open needs a height of its own (`default_height`), a
//! least one (`min_height`) or `room`: what it opens with may be its shortest page. Its main buttons go in `footer`,
//! which stays in view when the content above scrolls.
//!
//! In tests a window that breaks the rule panics, so every test that opens one checks it.
use crate::theme;
use eframe::egui::{
    self, Align2, Context, Frame, Id, InnerResponse, IntoAtoms, LayerId, Margin, Order, Pos2, Rect, Sense, Ui, UiBuilder, Vec2, Vec2b,
    WindowDrag, style::ScrollStyle, vec2,
};
use egui::collapsing_header::CollapsingState;
use egui::containers::scroll_area::ScrollBarVisibility;

/// egui's own sizes for a window that names none.
const DEFAULT_SIZE: Vec2 = vec2(340.0, 420.0);
const MIN_SIZE: Vec2 = vec2(96.0, 32.0);
/// Drawn passes before a measured size is held: grids and wrapped rows know their widths from the pass before.
const SETTLE_PASSES: u8 = 2;
/// Where egui keeps the drag handles of a window: under its layer, by these names (egui's `do_resize_interaction`).
const EDGES: [&str; 8] = ["right", "left", "bottom", "top", "right_bottom", "right_top", "left_bottom", "left_top"];
/// Points a size may differ by from rounding to pixels.
const ROUNDING: f32 = 0.6;

/// What is known of an open window's size. Forgotten when it closes, so the next opening measures again.
#[derive(Clone, Copy, Default)]
struct Held {
    size: Option<Vec2>,
    passes: u8,
    /// The last frame it was drawn in: a gap means it was closed.
    frame: u64,
    /// The size last drawn from `size`, and the screen it was drawn on.
    shown: Option<(Vec2, Vec2)>,
    /// The spacing it was measured with. Another density in Settings measures it again.
    style: [f32; 7],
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

fn style_of(ctx: &Context) -> [f32; 7] {
    let style = ctx.global_style();
    let s = &style.spacing;
    let text = egui::TextStyle::Body.resolve(&style).size;
    [s.item_spacing.x, s.item_spacing.y, s.button_padding.x, s.button_padding.y, s.interact_size.x, s.interact_size.y, text]
}

impl Held {
    fn load(ctx: &Context, key: Id) -> Self {
        let frame = ctx.cumulative_frame_nr();
        let style = style_of(ctx);
        let last = ctx.data(|d| d.get_temp::<Self>(key));
        let mut held = last.filter(|h| frame <= h.frame + 1 && h.style == style).unwrap_or_default();
        held.frame = frame;
        held.style = style;
        held
    }

    /// Takes one measured pass; the size is held once the layout has settled.
    fn measure(&mut self, ctx: &Context, size: Vec2) {
        self.passes += 1;
        // Again in this same frame where egui allows it: an opening window must not wobble, nor slip from under a click.
        ctx.request_discard("measuring a window");
        if self.passes >= SETTLE_PASSES {
            // Whole points: rounded down, content that fits would get a scroll bar.
            self.size = Some(size.ceil());
        }
    }

    /// Notes the size just drawn. In tests, a size that changed when nobody dragged it or asked for it is a failure.
    fn drawn(&mut self, ctx: &Context, _key: Id, size: Vec2, _wanted: bool) {
        let screen = ctx.content_rect().size();
        if self.shown.is_none() && self.passes == SETTLE_PASSES {
            // A centred window learns its place from the pass before.
            ctx.request_discard("placing a measured window");
        }
        #[cfg(test)]
        if let Some((before, on)) = self.shown
            && on == screen
            && !_wanted
        {
            let moved = (size - before).abs();
            assert!(moved.max_elem() < ROUNDING, "a window resized itself from {before:?} to {size:?} ({_key:?}): see src/ui/window.rs");
        }
        self.shown = Some((size, screen));
    }
}

/// The view of a window that is being drawn, for `footer`.
#[derive(Clone, Copy)]
struct Seen {
    /// What of the content is in view, margins included.
    rect: Rect,
    margin: Margin,
    held: bool,
}

fn seen_key() -> Id {
    Id::unique("kiln_window_seen")
}

/// A window's content in its own scrolling view. `fill` says which sides take all the room there is; on the others the
/// view is as large as the content. `held` is false while the size is measured: a side that is measured has all the
/// room of the screen then, or a list inside would show, and count, only its first rows. Answers with how much more room the
/// content wants.
fn view<R>(ui: &mut Ui, fill: Vec2b, held: bool, margin: Margin, add: impl FnOnce(&mut Ui) -> R) -> (R, Vec2) {
    // The bars lie in the margin and take no room: a bar that showed up would make the content too wide, and bring the
    // other bar with it.
    let scroll = ui.spacing().scroll;
    ui.spacing_mut().scroll = ScrollStyle {
        floating: true,
        floating_width: scroll.bar_width,
        floating_allocated_width: 0.0,
        dormant_handle_opacity: 1.0,
        ..scroll
    };
    let room = ui.available_size() - margin.sum();
    crate::theme::short_scroll(ui.spacing_mut(), room.min_elem());
    let out = egui::ScrollArea::both()
        .id_salt("kiln_window_view")
        .auto_shrink(!fill)
        // egui's least view of 64 points would push a small question wider than its size.
        .min_scrolled_width(0.0)
        .min_scrolled_height(0.0)
        .content_margin(margin)
        // No bars while measuring.
        .scroll_bar_visibility(if held { ScrollBarVisibility::VisibleWhenNeeded } else { ScrollBarVisibility::AlwaysHidden })
        .show_viewport(ui, |ui, viewport| {
            ui.spacing_mut().scroll = scroll;
            let rect = viewport.translate(ui.max_rect().min.to_vec2() - margin.left_top());
            let ctx = ui.ctx().clone();
            let outer = ctx.data_mut(|d| {
                let outer = d.get_temp::<Option<Seen>>(seen_key()).flatten();
                d.insert_temp(seen_key(), Some(Seen { rect, margin, held }));
                outer
            });
            if !held && !fill.y {
                ui.set_max_height(ctx.content_rect().height());
            }
            let inner = add(ui);
            ctx.data_mut(|d| d.insert_temp(seen_key(), outer));
            inner
        });
    ui.spacing_mut().scroll = scroll;
    (out.inner, (out.content_size - out.inner_rect.size()).max(Vec2::ZERO))
}

/// The row of main buttons at the end of a window: always in view at its bottom edge, also when the content above it
/// grew and scrolls. Nothing may follow it. A message about what the buttons did goes in it, so it is always seen.
/// Outside a window it is an ordinary row.
pub fn footer<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    footer_block(ui, |ui| ui.horizontal(add).inner)
}

/// `footer` for more than one row.
pub fn footer_block<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let ctx = ui.ctx().clone();
    let key = ui.scope_id().with("kiln_footer_height");
    let seen = ctx.data(|d| d.get_temp::<Option<Seen>>(seen_key())).flatten().filter(|s| s.held);
    // One taller than half the window would leave no room for the content: it scrolls along instead.
    let seen = seen.filter(|s| ctx.data(|d| d.get_temp::<f32>(key)).is_none_or(|h| h <= s.rect.height() / 2.0));
    let (Some(seen), Some(height)) = (seen, ctx.data(|d| d.get_temp::<f32>(key))) else {
        let out = ui.scope(add);
        ctx.data_mut(|d| d.insert_temp(key, out.response.rect.height()));
        return out.inner;
    };
    let inside = seen.rect - seen.margin;
    let place = Rect::from_min_max(Pos2::new(inside.left(), inside.bottom() - height), inside.max);
    if ui.cursor().top() > place.top() + ROUNDING {
        // Content runs on below: cover it, and take the clicks that would reach it.
        let cover = Rect::from_min_max(Pos2::new(seen.rect.left(), place.top() - theme::SPACE_S), seen.rect.max);
        ui.painter().rect_filled(cover, 0.0, ui.visuals().window_fill);
        ui.painter().hline(cover.x_range(), cover.top(), (theme::BORDER_WIDTH, theme::SEPARATOR));
        ui.interact(cover, key.with("cover"), Sense::CLICK | Sense::DRAG);
    }
    let mut row = ui.new_child(UiBuilder::new().id_salt("kiln_footer").max_rect(place));
    let inner = add(&mut row);
    let size = row.min_rect().size();
    if (size.y - height).abs() > ROUNDING {
        ctx.data_mut(|d| d.insert_temp(key, size.y));
        ctx.request_discard("a window's footer changed height");
    }
    // Its place at the end of the content, so the last row can be scrolled clear of it.
    ui.allocate_space(size);
    inner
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
        held.drawn(&ctx, key, size, false);
    } else if !ui.is_sizing_pass() {
        held.measure(&ctx, size + more + vec2(0.0, room));
    }
    ctx.data_mut(|d| d.insert_temp(key, held));
    inner
}

/// egui's `Window` with the size rule.
#[must_use = "You should call .show()"]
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
    pub fn new(title: impl IntoAtoms<'a>) -> Self {
        let title = title.into_atoms();
        let id = Id::unique(title.text());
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

    fn with(mut self, change: impl FnOnce(egui::Window<'a>) -> egui::Window<'a>) -> Self {
        self.window = change(self.window);
        self
    }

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

    pub fn order(mut self, order: Order) -> Self {
        self.order = order;
        self.with(|w| w.order(order))
    }

    pub fn collapsible(self, collapsible: bool) -> Self {
        self.with(|w| w.collapsible(collapsible))
    }

    pub fn title_bar(self, title_bar: bool) -> Self {
        self.with(|w| w.title_bar(title_bar))
    }

    pub fn anchor(self, align: Align2, offset: impl Into<Vec2>) -> Self {
        self.with(|w| w.anchor(align, offset))
    }

    pub fn pivot(self, pivot: Align2) -> Self {
        self.with(|w| w.pivot(pivot))
    }

    pub fn constrain_to(self, room: Rect) -> Self {
        self.with(|w| w.constrain_to(room))
    }

    pub fn default_pos(self, pos: impl Into<Pos2>) -> Self {
        self.with(|w| w.default_pos(pos))
    }

    /// Puts it there when it opens and whenever `pos` becomes another one. In between the user can move it.
    pub fn current_pos(mut self, pos: impl Into<Pos2>) -> Self {
        self.place = Some(pos.into());
        self
    }

    pub fn frame(mut self, frame: Frame) -> Self {
        self.frame = Some(frame);
        self
    }

    /// Whether the user can drag its edges.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn default_width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    pub fn default_height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    pub fn default_size(self, size: impl Into<Vec2>) -> Self {
        let size = size.into();
        self.default_width(size.x).default_height(size.y)
    }

    /// The size, never measured and never dragged. It may follow Kiln's window.
    pub fn fixed_size(mut self, size: impl Into<Vec2>) -> Self {
        self.fixed = Some(size.into());
        self.resizable(false)
    }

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

    pub fn max_width(mut self, width: f32) -> Self {
        self.max.x = width;
        self
    }

    pub fn max_height(mut self, height: f32) -> Self {
        self.max.y = height;
        self
    }

    pub fn show<R>(self, ctx: &Context, add: impl FnOnce(&mut Ui) -> R) -> Option<InnerResponse<Option<R>>> {
        let Self { window, id, frame, open, esc_closes, order, width, height, fixed, room, min, max, resizable, place } = self;
        let mut stays = open.as_deref().copied().unwrap_or(true);
        let menu_was_open = egui::Popup::is_any_open(ctx);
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
            if stays && out.is_some() && esc_closes && crate::ui::dialog::keys::esc_closes(ctx, LayerId::new(order, id), menu_was_open) {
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
                    held.drawn(ctx, key, outer, by_hand || asked);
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

/// The size rule for docked panels: content never pushes the panel's edge, only the user's drag moves it. Every panel
/// with a size of its own is shown this way (or through `theme::fixed_panel`, which it is built on).
pub trait StillPanel {
    fn show_still<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R>;
}

impl StillPanel for egui::Panel {
    fn show_still<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        self.show(ui, |ui| theme::fixed_panel(ui, add))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui/window.rs"]
mod tests;
