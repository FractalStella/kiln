use super::*;

#[test]
fn the_mode_menu_offers_every_blend_mode_once() {
    let mut all: Vec<usize> = MODE_GROUPS.iter().flat_map(|g| g.iter()).map(|m| *m as usize).collect();
    all.sort_unstable();
    assert_eq!(all, (0..layers::MODES.len()).collect::<Vec<_>>());
}

#[test]
fn a_changing_preview_is_remade_at_most_every_quarter_second() {
    assert_eq!(thumb_wait(3, Duration::from_millis(10), 3), ThumbWait::Ready);
    assert_eq!(thumb_wait(3, Duration::from_millis(100), 4), ThumbWait::Later(THUMB_EVERY - Duration::from_millis(100)));
    assert_eq!(thumb_wait(3, THUMB_EVERY, 4), ThumbWait::Remake);
}
