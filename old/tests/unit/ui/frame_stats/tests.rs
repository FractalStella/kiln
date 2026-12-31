use super::*;

#[test]
fn the_summary_splits_a_frame_into_kilns_work_and_the_rest() {
    let s = |gap, points, waited| Sample { gap, work: 2.0, points, waited };
    let lines = summary(&[s(16.0, 3, 9.0), s(34.0, 0, 0.0), s(10.0, 5, 21.0)], true);
    assert_eq!(lines[0], "50 frames a second, slowest frame 34 ms");
    assert_eq!(lines[1], "Kiln's work 2.0 ms, graphics card and screen 18.0 ms");
    assert_eq!(lines[2], "Pen 4.0 points a frame, longest wait 21 ms", "frames without the pen do not count");
}

#[test]
fn without_a_pen_the_summary_says_whether_kiln_could_have_seen_one() {
    let one = [Sample { gap: 16.0, ..Default::default() }];
    assert_eq!(summary(&one, true)[2], "No pen points");
    assert_eq!(summary(&one, false)[2], "Pen points are only counted on Wayland");
    assert_eq!(summary(&[], true)[0], "Draw or move the pointer to time frames");
}
