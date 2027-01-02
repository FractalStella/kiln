//! Selecting, filling, carrying and transforming with the real Paint in Kiln's window.
mod common;

use common::canvas::*;
use common::*;
use egui::{Event, Key, Modifiers, PointerButton};
use kiln_window::Request;

const WHITE: [u8; 4] = [255; 4];

fn act(kiln: &mut Kiln, action: &'static str) {
    kiln.ask(Request::Run("paint", "paint", action));
}

fn painted(picture: &[[u8; 4]]) -> Vec<[usize; 2]> {
    let wide = SIZE[0] as usize;
    picture.iter().enumerate().filter(|(_, pixel)| **pixel == FIRST).map(|(n, _)| [n % wide, n / wide]).collect()
}

/// The corners of what is painted in the first colour, and how many pixels that is.
fn spot(kiln: &mut Kiln) -> ([usize; 4], usize) {
    let all = painted(&seen(kiln));
    let side = |n: usize| (all.iter().map(|at| at[n]).min().unwrap_or(0), all.iter().map(|at| at[n]).max().unwrap_or(0));
    let ((left, right), (top, bottom)) = (side(0), side(1));
    ([left, top, right, bottom], all.len())
}

/// Selects from one corner to the other.
fn select(kiln: &mut Kiln, from: [f32; 2], to: [f32; 2]) {
    kiln.key(NONE, Key::M);
    drag(kiln, LEFT, NONE, &[from, [(from[0] + to[0]) / 2.0, to[1]], to]);
}

fn click(kiln: &mut Kiln, at: [f32; 2]) {
    drag(kiln, LEFT, NONE, &[at]);
}

/// The only thing painted is this block.
fn with_block() -> Kiln {
    let (mut kiln, _) = in_canvas();
    select(&mut kiln, [40.0, 30.0], [60.0, 50.0]);
    kiln.key(Modifiers::ALT, Key::Backspace);
    assert_eq!(spot(&mut kiln), ([40, 30, 59, 49], 400));
    kiln
}

#[test]
fn a_selection_keeps_paint_in_and_is_undone_like_everything_else() {
    let (mut kiln, _) = in_canvas();
    select(&mut kiln, [40.0, 30.0], [60.0, 50.0]);
    kiln.key(Modifiers::SHIFT, Key::B);
    drag(&mut kiln, LEFT, NONE, &[[20.5, 40.5], [99.5, 40.5]]);
    assert_eq!(spot(&mut kiln), ([40, 40, 59, 40], 20));
    kiln.ctrl(Key::Z);
    kiln.ctrl(Key::Z);
    drag(&mut kiln, LEFT, NONE, &[[20.5, 40.5], [99.5, 40.5]]);
    assert_eq!(spot(&mut kiln).1, 80, "nothing is selected any more");
}

#[test]
fn escape_and_a_click_beside_it_deselect() {
    for by_key in [true, false] {
        let (mut kiln, _) = in_canvas();
        select(&mut kiln, [40.0, 30.0], [60.0, 50.0]);
        if by_key {
            kiln.key(NONE, Key::Escape)
        } else {
            click(&mut kiln, [150.0, 90.0])
        }
        kiln.key(Modifiers::SHIFT, Key::B);
        click(&mut kiln, [10.5, 10.5]);
        assert_eq!(spot(&mut kiln).1, 1);
    }
}

#[test]
fn shift_adds_and_alt_takes_away() {
    let (mut kiln, _) = in_canvas();
    select(&mut kiln, [40.0, 30.0], [60.0, 50.0]);
    drag(&mut kiln, LEFT, Modifiers::SHIFT, &[[80.0, 30.0], [90.0, 50.0]]);
    drag(&mut kiln, LEFT, Modifiers::ALT, &[[30.0, 20.0], [50.0, 60.0]]);
    kiln.key(Modifiers::ALT, Key::Backspace);
    assert_eq!(spot(&mut kiln), ([50, 30, 89, 49], 400));
}

#[test]
fn a_fill_and_a_wand_find_the_area_that_was_clicked() {
    let mut kiln = with_block();
    kiln.ctrl(Key::D);
    kiln.key(NONE, Key::W);
    click(&mut kiln, [45.5, 35.5]);
    kiln.key(NONE, Key::Delete);
    let now = seen(&mut kiln);
    assert_eq!((pixel(&now, [45, 35]), pixel(&now, [70, 35])), ([0; 4], WHITE));
    kiln.ctrl(Key::D);
    kiln.key(NONE, Key::G);
    click(&mut kiln, [45.5, 35.5]);
    assert_eq!(spot(&mut kiln), ([40, 30, 59, 49], 400));
}

#[test]
fn a_gradient_goes_over_the_selection_only() {
    let (mut kiln, _) = in_canvas();
    select(&mut kiln, [40.0, 30.0], [60.0, 50.0]);
    kiln.key(Modifiers::SHIFT, Key::G);
    drag(&mut kiln, LEFT, NONE, &[[40.5, 40.5], [59.5, 40.5]]);
    let now = seen(&mut kiln);
    let changed = now.iter().filter(|pixel| **pixel != WHITE).count();
    assert_eq!((changed, pixel(&now, [40, 40]), pixel(&now, [59, 40])), (400, FIRST, SECOND));
}

#[test]
fn a_piece_is_moved_and_moved_on_and_a_copy_leaves_the_first() {
    let mut kiln = with_block();
    kiln.key(NONE, Key::V);
    drag(&mut kiln, LEFT, NONE, &[[50.0, 40.0], [70.0, 40.0]]);
    assert_eq!(spot(&mut kiln), ([60, 30, 79, 49], 400));
    drag(&mut kiln, LEFT, NONE, &[[70.0, 40.0], [70.0, 70.0]]);
    assert_eq!(spot(&mut kiln), ([60, 60, 79, 79], 400));
    drag(&mut kiln, LEFT, Modifiers::CTRL | Modifiers::COMMAND, &[[70.0, 70.0], [110.0, 70.0]]);
    assert_eq!(spot(&mut kiln), ([60, 60, 119, 79], 800));
    (0..3).for_each(|_| kiln.ctrl(Key::Z));
    assert_eq!(spot(&mut kiln), ([40, 30, 59, 49], 400));
}

#[test]
fn a_box_is_applied_by_enter_and_dropped_by_escape() {
    for applies in [true, false] {
        let mut kiln = with_block();
        kiln.ctrl(Key::T);
        drag(&mut kiln, LEFT, NONE, &[[45.0, 35.0], [55.0, 35.0], [75.0, 55.0]]);
        kiln.key(NONE, if applies { Key::Enter } else { Key::Escape });
        let wanted = if applies { [70, 50, 89, 69] } else { [40, 30, 59, 49] };
        assert_eq!(spot(&mut kiln), (wanted, 400));
        if applies {
            kiln.ctrl(Key::Z);
            assert_eq!(spot(&mut kiln), ([40, 30, 59, 49], 400), "all of the box is one step");
        }
    }
}

#[test]
fn undo_goes_through_the_box_while_it_is_open() {
    let mut kiln = with_block();
    kiln.ctrl(Key::T);
    drag(&mut kiln, LEFT, NONE, &[[45.0, 35.0], [65.0, 35.0]]);
    drag(&mut kiln, LEFT, NONE, &[[65.0, 35.0], [65.0, 55.0]]);
    kiln.ctrl(Key::Z);
    kiln.key(NONE, Key::Enter);
    assert_eq!(spot(&mut kiln), ([60, 30, 79, 49], 400));
}

#[test]
fn another_tool_applies_the_box() {
    let mut kiln = with_block();
    kiln.ctrl(Key::T);
    drag(&mut kiln, LEFT, NONE, &[[45.0, 35.0], [65.0, 35.0]]);
    kiln.key(NONE, Key::B);
    assert_eq!(spot(&mut kiln), ([60, 30, 79, 49], 400));
}

#[test]
fn a_polygon_is_closed_by_enter_and_loses_its_last_corner_by_undo() {
    let (mut kiln, _) = in_canvas();
    kiln.key(NONE, Key::L);
    kiln.click_button("Polygon");
    for at in [[40.0, 30.0], [60.0, 30.0], [60.0, 50.0], [150.0, 110.0]] {
        click(&mut kiln, at);
    }
    kiln.ctrl(Key::Z);
    click(&mut kiln, [40.0, 50.0]);
    kiln.key(NONE, Key::Enter);
    kiln.key(Modifiers::ALT, Key::Backspace);
    let (corners, much) = spot(&mut kiln);
    assert!(corners == [40, 30, 59, 49] && much >= 350, "{corners:?} {much}");
}

/// It copies, so it does nothing on a computer with a screen, to keep what its user copied.
#[test]
fn what_was_copied_is_pasted_on_a_new_layer() {
    if cfg!(windows) || ["DISPLAY", "WAYLAND_DISPLAY"].iter().any(|name| std::env::var_os(name).is_some()) {
        return;
    }
    let mut kiln = with_block();
    let layers = |kiln: &Kiln| now(kiln.harness.state().as_ref().unwrap(), "hero").unwrap().list().len();
    let before = layers(&kiln);
    for event in [Event::Copy, Event::Paste(String::new())] {
        kiln.harness.event(event);
        kiln.step();
    }
    kiln.key(NONE, Key::Enter);
    assert_eq!(layers(&kiln), before + 1);
    assert_eq!(spot(&mut kiln), ([40, 30, 59, 49], 400), "right above where it was");
}

#[test]
fn a_canvas_is_cropped_turned_and_mirrored() {
    let mut kiln = with_block();
    act(&mut kiln, "crop_to_selection");
    let size = |kiln: &Kiln| now(kiln.harness.state().as_ref().unwrap(), "hero").unwrap().size();
    assert_eq!(size(&kiln), [20, 20]);
    kiln.ctrl(Key::Z);
    act(&mut kiln, "turn_canvas");
    assert_eq!(size(&kiln), [SIZE[1], SIZE[0]]);
    act(&mut kiln, "turn_canvas_back");
    act(&mut kiln, "mirror_canvas");
    assert_eq!(size(&kiln), SIZE);
    assert_eq!(spot(&mut kiln), ([140, 30, 159, 49], 400));
}

#[test]
fn a_crop_frame_cuts_only_when_it_is_applied() {
    let (mut kiln, _) = in_canvas();
    let size = |kiln: &Kiln| now(kiln.harness.state().as_ref().unwrap(), "hero").unwrap().size();
    for (key, wanted) in [(Key::Escape, SIZE), (Key::Enter, [60, 40])] {
        kiln.key(Modifiers::SHIFT, Key::C);
        drag(&mut kiln, PointerButton::Primary, NONE, &[[20.0, 20.0], [50.0, 50.0], [80.0, 60.0]]);
        assert_eq!(size(&kiln), SIZE);
        kiln.key(NONE, key);
        assert_eq!(size(&kiln), wanted, "{key:?}");
    }
}

#[test]
fn undo_drops_a_crop_frame_and_nothing_before_it() {
    let mut kiln = with_block();
    kiln.key(Modifiers::SHIFT, Key::C);
    drag(&mut kiln, LEFT, NONE, &[[20.0, 20.0], [50.0, 50.0], [80.0, 60.0]]);
    kiln.ctrl(Key::Z);
    kiln.key(NONE, Key::Enter);
    assert_eq!(spot(&mut kiln), ([40, 30, 59, 49], 400));
}

#[test]
fn a_gradient_that_was_dragged_in_one_frame_is_there() {
    let (mut kiln, _) = in_canvas();
    kiln.key(Modifiers::SHIFT, Key::G);
    go(&mut kiln, [40.5, 40.5]);
    button(&mut kiln, [40.5, 40.5], LEFT, true, NONE);
    let pos = at(&mut kiln, [159.5, 40.5]);
    kiln.harness.event(Event::PointerMoved(pos));
    kiln.harness.event(Event::PointerButton { pos, button: LEFT, pressed: false, modifiers: NONE });
    kiln.step();
    assert_eq!(pixel(&seen(&mut kiln), [20, 40]), FIRST);
}

#[test]
fn cutting_without_a_selection_changes_nothing() {
    let mut kiln = with_block();
    kiln.ctrl(Key::D);
    kiln.harness.event(Event::Cut);
    kiln.step();
    assert_eq!(spot(&mut kiln), ([40, 30, 59, 49], 400));
}
