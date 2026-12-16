use super::*;

#[test]
fn a_clamped_edge_keeps_its_saved_width_until_its_seam_moves() {
    // Laptop draws a 520 px column clamped to 340: the saved 520 stays for Wide.
    assert_eq!(resized(520.0, 340.0, 0.0, 240.0, 340.0), 520.0);
    // Dragging the seam starts from what is drawn.
    assert_eq!(resized(520.0, 340.0, -20.0, 240.0, 340.0), 320.0);
    assert_eq!(resized(300.0, 300.0, 500.0, 240.0, 340.0), 340.0);
}

#[test]
fn narrow_windows_show_icon_strips_only() {
    use adaptive::Side as S;
    let plan = |fit, left, right| Plan { fit, left, right, hidden: false };
    // Narrow with panels on one side only still shows strips, not a full column.
    assert!(strips_only(&plan(Fit::Narrow, S::Strip, S::Off)));
    assert!(strips_only(&plan(Fit::Laptop, S::Strip, S::Strip)));
    assert!(!strips_only(&plan(Fit::Laptop, S::Strip, S::Dock { width: 300.0, tabbed: true })));
    assert!(!strips_only(&plan(Fit::Wide, S::Strip, S::Dock { width: 300.0, tabbed: false })));
    assert!(strips_only(&plan(Fit::Wide, S::Strip, S::Strip)));
}
