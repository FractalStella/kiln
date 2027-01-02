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
fn drawing_leaves_the_tool_picture_off() {
    assert_eq!(
        look(Tool::Fill, None, false, false, SelMode::Replace).without_icon(),
        Look::Tool { tool: Tool::Fill, cross: true, icon: false, badge: Badge::None }
    );
    assert_eq!(look(Tool::Text, None, false, false, SelMode::Replace).without_icon(), Look::Text);
}
