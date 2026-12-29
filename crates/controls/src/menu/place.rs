//! Where a menu goes, how high it may be, and how what is in it is spaced.
use egui::containers::menu::menu_style;
use egui::{Context, Frame, Id, Margin, Rect, ScrollArea, Style, Ui, ViewportId, vec2};
use kiln_look::sizes::{MENU_ROW, TOP_BAR, gap};

/// The least width of a menu.
const LEAST_W: f32 = 160.0;
/// A menu is never lower than this, however little room there is.
const LEAST_H: f32 = 80.0;
/// Room kept between a menu and the window's edge.
const EDGE: f32 = 4.0;

/// How everything in a menu is spaced, plain controls (a slider, a field) included.
pub(super) fn style(style: &mut Style) {
    // egui takes the ground away from everything in a menu: its rows are buttons. Ours are drawn by `Item`, and a number or
    // a button in a card has to look like one.
    let widgets = style.visuals.widgets.clone();
    menu_style(style);
    style.visuals.widgets = widgets;
    style.spacing.button_padding = vec2(gap::M, 0.0);
    style.spacing.interact_size.y = MENU_ROW;
    style.spacing.item_spacing.y = gap::XS;
    // Over the rows: a bar with a column of its own slides in, and the menu widens while it opens.
    style.spacing.scroll.floating = true;
    style.spacing.scroll.floating_allocated_width = 0.0;
    style.spacing.scroll.content_margin = Margin::ZERO;
}

/// Draws the rows, scrolling when they are taller than `height`. Remembers their full height for [`under`].
pub(super) fn body<R>(ui: &mut Ui, id: Id, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let around = Frame::popup(ui.style()).total_margin().sum().y;
    let height = (height - around).max(LEAST_H);
    // egui gives a new popup 400 points at most, whatever room there is.
    ui.set_max_height(height);
    let out = ScrollArea::vertical().id_salt("menu").max_height(height).show(ui, |ui| {
        ui.set_min_width(LEAST_W);
        add(ui)
    });
    ui.data_mut(|d| d.insert_temp(id.with("full_height"), out.content_size.y + around));
    out.inner
}

/// How high the rows of a menu were when it was last drawn.
pub(super) fn full_height(ctx: &Context, id: Id) -> f32 {
    ctx.data(|d| d.get_temp(id.with("full_height"))).unwrap_or(0.0)
}

/// Where menus may be: the window, without the top bar in Kiln's main window.
pub fn area(ctx: &Context) -> Rect {
    let mut area = ctx.content_rect().shrink(EDGE);
    if ctx.viewport_id() == ViewportId::ROOT {
        area.min.y = ctx.content_rect().top() + TOP_BAR;
    }
    area
}

/// Whether a menu `wanted` high opens below `anchor` or above it, and the height it may take there.
pub(super) fn under(area: Rect, anchor: Rect, wanted: f32) -> (bool, f32) {
    let (below, above) = (area.bottom() - anchor.bottom(), anchor.top() - area.top());
    if wanted <= below || below >= above { (true, below) } else { (false, above) }
}

/// The height a menu beside `anchor` may take: down from its top or up from its bottom, whichever is more.
pub(super) fn beside(area: Rect, anchor: Rect) -> f32 {
    (area.bottom() - anchor.top()).max(anchor.bottom() - area.top()).min(area.height())
}
