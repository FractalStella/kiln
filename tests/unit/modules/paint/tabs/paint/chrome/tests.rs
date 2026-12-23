use super::*;

/// Buttons in rows of two, 10 points apart, as the rail flows them: a group of three, then one of two.
fn two_columns() -> (super::super::tool_column::Column, Vec<Vec<ERect>>) {
    let at = |n: usize| ERect::from_min_size(pos2((n % 2) as f32 * 10.0, (n / 2) as f32 * 10.0), vec2(8.0, 8.0));
    let order = vec![vec![Tool::Brush, Tool::Pencil, Tool::Eraser], vec![Tool::Fill, Tool::Gradient]];
    (order, vec![vec![at(0), at(1), at(2)], vec![at(3), at(4)]])
}

#[test]
fn a_group_dragged_over_several_columns_lands_before_or_after_the_whole_group() {
    let (order, rects) = two_columns();
    let drag = ToolDrag { tool: Tool::Fill, whole: true };
    let land = |target: Tool, at: Pos2| tool_landing(&order, &rects, drag, target, at, 2);
    let before = Some((crate::theme::DropEdge::Left, rects[0][0], false));
    let after = Some((crate::theme::DropEdge::Right, rects[0][2], true));
    assert_eq!(land(Tool::Brush, pos2(1.0, 4.0)), before);
    assert_eq!(land(Tool::Pencil, pos2(11.0, 4.0)), before);
    assert_eq!(land(Tool::Pencil, pos2(17.0, 4.0)), after);
    assert_eq!(land(Tool::Eraser, pos2(1.0, 14.0)), after);
    assert_eq!(land(Tool::Gradient, pos2(1.0, 24.0)), None, "over its own group nothing moves");
}
