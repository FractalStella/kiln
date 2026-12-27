use super::*;

#[test]
fn the_summary_splits_a_frame_into_kilns_work_and_the_rest() {
    let s = |gap, points, waited| Sample { gap, work: 2.0, points, waited };
    let lines = summary(&[s(16.0, 3, 9.0), s(34.0, 0, 0.0), s(10.0, 5, 21.0)]);
    assert_eq!(lines[0], "50 frames a second, slowest frame 34 ms");
    assert_eq!(lines[1], "Kiln 2.0 ms, graphics card and screen 18.0 ms");
    assert_eq!(lines[2], "Pen 4.0 points a frame, longest wait 21 ms", "frames without the pen do not count");
}

#[test]
fn without_frames_or_a_pen_the_summary_says_so() {
    assert_eq!(summary(&[]), ["No frames timed yet"]);
    assert_eq!(summary(&[Sample { gap: 16.0, ..Default::default() }])[2], "No pen points");
}
