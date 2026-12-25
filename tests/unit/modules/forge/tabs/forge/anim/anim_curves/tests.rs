use super::*;
use crate::modules::forge::tabs::forge::dope_sheet::Key;

fn track(kind: i64, interp: i64) -> Track {
    let key = |time, handles| Key { time, ease: 1.0, handles, ..Default::default() };
    let keys = vec![key(0.0, [0.0, 0.0, 0.5, 0.0]), key(1.0, [-0.5, 0.0, 0.0, 0.0])];
    Track { kind, interp, on: true, keys, ..Default::default() }
}

#[test]
fn a_curve_follows_the_kind_of_its_track() {
    let line = |track: &Track| between(track, 0, (0.0, 10.0), (track.keys[0].handles, track.keys[1].handles));
    let eased = line(&track(kind::VALUE, 1));
    assert_eq!((eased[0], eased[PIECES / 2], eased[PIECES]), ((0.0, 0.0), (0.5, 5.0), (1.0, 10.0)));
    assert_eq!(line(&track(kind::VALUE, 0)), vec![(0.0, 0.0), (1.0, 0.0), (1.0, 10.0)], "it holds, then jumps");
    // Flat handles: slow at both ends, in the middle halfway.
    let bezier = line(&track(kind::BEZIER, 1));
    assert!(bezier[2].1 < bezier[2].0 * 10.0 && (bezier[PIECES / 2].1 - 5.0).abs() < 1e-4, "{bezier:?}");
}

#[test]
fn the_range_leaves_room_and_is_never_empty() {
    assert_eq!(range([3.0, 3.0].into_iter()), (2.0 - 2.0 * MARGIN, 4.0 + 2.0 * MARGIN));
    let (low, high) = range([0.0, 10.0].into_iter());
    assert!(low < 0.0 && high > 10.0);
}
