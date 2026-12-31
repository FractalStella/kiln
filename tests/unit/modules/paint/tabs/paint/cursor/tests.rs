use super::*;

#[test]
fn a_fill_shows_the_cross_and_its_own_icon() {
    assert_eq!(
        look(Tool::Fill, None, false, false, SelMode::Replace),
        Look::Tool { tool: Tool::Fill, cross: true, icon: true, badge: Badge::None }
    );
}

#[test]
fn a_brush_shows_its_icon_only_when_the_tip_is_tiny() {
    assert_eq!(
        look(Tool::Brush, Some(40.0), false, false, SelMode::Replace),
        Look::Tool { tool: Tool::Brush, cross: true, icon: false, badge: Badge::None }
    );
    assert_eq!(
        look(Tool::Brush, Some(2.0), false, false, SelMode::Replace),
        Look::Tool { tool: Tool::Brush, cross: true, icon: true, badge: Badge::None }
    );
}

#[test]
fn the_pixel_pencil_keeps_its_square_alone() {
    assert_eq!(
        look(Tool::Pencil, Some(24.0), false, false, SelMode::Replace),
        Look::Tool { tool: Tool::Pencil, cross: false, icon: false, badge: Badge::None }
    );
}

#[test]
fn alt_borrows_the_picker_except_on_selection_tools() {
    assert!(matches!(look(Tool::Brush, Some(20.0), false, true, SelMode::Replace), Look::Tool { tool: Tool::Pick, .. }));
    assert!(matches!(look(Tool::Select, None, false, true, SelMode::Replace), Look::Tool { tool: Tool::Select, badge: Badge::Take, .. }));
}

#[test]
fn selection_badges_follow_the_keys_then_the_chosen_mode() {
    let badge = |shift, alt, mode| match look(Tool::Lasso, None, shift, alt, mode) {
        Look::Tool { badge, .. } => badge,
        _ => panic!("a lasso shows a tool pointer"),
    };
    assert_eq!(badge(false, false, SelMode::Replace), Badge::None);
    assert_eq!(badge(true, false, SelMode::Replace), Badge::Add);
    assert_eq!(badge(true, true, SelMode::Replace), Badge::Meet);
    assert_eq!(badge(false, false, SelMode::Subtract), Badge::Take);
    assert_eq!(badge(true, false, SelMode::Subtract), Badge::Add);
}

#[test]
fn text_and_move_have_their_own_pointers() {
    assert_eq!(look(Tool::Text, None, false, false, SelMode::Replace), Look::Text);
    assert_eq!(look(Tool::Move, None, false, true, SelMode::Replace), Look::Move);
}

#[test]
fn alt_right_drag_sizes_sideways_and_sets_opacity_up_and_down() {
    let (size, opacity) = size_drag(20.0, 50.0, vec2(30.0, -40.0), 500.0);
    assert_eq!((size, opacity), (50.0, 70.0));
    let (size, opacity) = size_drag(20.0, 50.0, vec2(-100.0, 400.0), 500.0);
    assert_eq!((size, opacity), (1.0, 1.0));
    assert_eq!(size_drag(400.0, 99.0, vec2(300.0, -10.0), 500.0), (500.0, 100.0));
}

#[test]
fn the_held_key_starts_at_the_same_size_and_follows_the_distance() {
    let at = egui::pos2(300.0, 200.0);
    let centre = hold_centre(at, 40.0 * 2.0 * 0.5);
    assert_eq!(hold_size(centre, at, 2.0, 500.0), 40.0);
    assert_eq!(hold_size(centre, at + vec2(20.0, 0.0), 2.0, 500.0), 60.0);
    assert_eq!(hold_size(centre, centre, 2.0, 500.0), 1.0);
    assert_eq!(hold_size(centre, centre - vec2(0.0, 900.0), 2.0, 500.0), 500.0);
}

#[test]
fn drawing_leaves_the_tool_picture_off() {
    assert_eq!(
        look(Tool::Fill, None, false, false, SelMode::Replace).without_icon(),
        Look::Tool { tool: Tool::Fill, cross: true, icon: false, badge: Badge::None }
    );
    assert_eq!(look(Tool::Text, None, false, false, SelMode::Replace).without_icon(), Look::Text);
}
