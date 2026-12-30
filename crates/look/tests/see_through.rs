//! Panels over a wallpaper.
mod common;

use common::{frame, kiln};
use egui::{Rect, Shape, pos2, vec2};
use kiln_look::colours::{BACKGROUND, CHROME_ALPHA, DOCK};
use kiln_look::see_through::{cover, fill, is_on, set};

#[test]
fn panels_let_it_through_and_work_areas_do_not() {
    let ctx = kiln();
    let area = Rect::from_min_size(pos2(10.0, 10.0), vec2(80.0, 40.0));
    let covered = || {
        let drawn = frame(&ctx, |ui| cover(ui, area));
        drawn.into_iter().filter(|shape| matches!(shape, Shape::Rect(r) if r.rect == area && r.fill == BACKGROUND)).count()
    };
    assert_eq!((is_on(&ctx), fill(&ctx, DOCK), covered()), (false, DOCK, 0));
    set(&ctx, true);
    assert_eq!((is_on(&ctx), fill(&ctx, DOCK).a(), covered()), (true, CHROME_ALPHA, 1));
    assert_eq!(ctx.global_style().visuals.panel_fill, fill(&ctx, DOCK));
    set(&ctx, false);
    assert_eq!((fill(&ctx, DOCK), ctx.global_style().visuals.panel_fill), (DOCK, DOCK));
}
