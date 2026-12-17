use super::*;

#[test]
fn a_clamped_edge_keeps_its_saved_width_until_its_seam_moves() {
    // A narrow window draws a 520 px column narrowed to 340: the saved 520 stays for when room comes back.
    assert_eq!(resized(520.0, 340.0, 0.0, 240.0, 340.0), 520.0);
    // Dragging the seam starts from what is drawn.
    assert_eq!(resized(520.0, 340.0, -20.0, 240.0, 340.0), 320.0);
    assert_eq!(resized(300.0, 300.0, 500.0, 240.0, 340.0), 340.0);
}

#[test]
fn icon_strips_only_when_picked_or_when_room_folded_the_right_side() {
    use adaptive::Side as S;
    let plan = |fit, left, right| Plan { fit, left, right, hidden: false };
    // Icon strips with panels on one side only still shows strips, not a full column.
    assert!(strips_only(&plan(Fit::Strips, S::Strip, S::Off)));
    assert!(strips_only(&plan(Fit::Docks, S::Strip, S::Strip)));
    assert!(strips_only(&plan(Fit::Docks, S::Off, S::Strip)));
    assert!(!strips_only(&plan(Fit::Docks, S::Strip, S::Dock { width: 300.0 })));
    assert!(!strips_only(&plan(Fit::Docks, S::Dock { width: 260.0 }, S::Dock { width: 300.0 })));
}
