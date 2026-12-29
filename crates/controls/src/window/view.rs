//! What a window shows of its content, and the row of buttons at its foot.
use super::held::ROUNDING;
use egui::containers::scroll_area::ScrollBarVisibility;
use egui::{Align, Id, Layout, Margin, Pos2, Rect, ScrollArea, Sense, Ui, UiBuilder, Vec2, Vec2b, style::ScrollStyle};
use kiln_look::colours::SEPARATOR;
use kiln_look::sizes::{BORDER, gap};

/// The view of a window that is being drawn, for `footer`.
#[derive(Clone, Copy)]
struct Seen {
    /// What of the content is in view, margins included.
    rect: Rect,
    margin: Margin,
    held: bool,
}

/// Where the view being drawn is kept.
fn seen_key() -> Id {
    Id::unique("kiln_window_seen")
}

/// A window's content in its own scrolling view. `fill` says which sides take all the room there is; on the others the
/// view is as large as the content. `held` is false while the size is measured: a side that is measured has all the
/// room of the screen then, or a list inside would show, and count, only its first rows. Answers with how much more room the
/// content wants.
pub(super) fn view<R>(ui: &mut Ui, fill: Vec2b, held: bool, margin: Margin, add: impl FnOnce(&mut Ui) -> R) -> (R, Vec2) {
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
    let out = ScrollArea::both()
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
/// The first button added stands at the right end, as the main button of a dialog does.
pub fn footer<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    footer_block(ui, |ui| ui.horizontal(|ui| ui.with_layout(Layout::right_to_left(Align::Center), add).inner).inner)
}

/// [`footer`] with a layout of its own, such as more than one row.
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
        let cover = Rect::from_min_max(Pos2::new(seen.rect.left(), place.top() - gap::S), seen.rect.max);
        ui.painter().rect_filled(cover, 0.0, ui.visuals().window_fill);
        ui.painter().hline(cover.x_range(), cover.top(), (BORDER, SEPARATOR));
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
