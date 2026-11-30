use super::*;
fn film() -> Media {
    Media { path: "a.mp4".into(), dur: 10.0, video: true, ..Media::default() }
}
#[test]
fn trimming_stays_inside_the_file_and_keeps_the_other_edge_still() {
    let mut c = Clip { start: 5.0, off: 2.0, len: 4.0, ..Clip::default() };
    trim(&mut c, &film(), true, 6.0);
    assert_eq!((c.start, c.off, c.len), (6.0, 3.0, 3.0));
    trim(&mut c, &film(), true, 0.0);
    assert_eq!((c.start, c.off, c.len), (3.0, 0.0, 6.0));
    trim(&mut c, &film(), false, 100.0);
    assert_eq!((c.start, c.len), (3.0, 10.0));
    trim(&mut c, &film(), false, 0.0);
    assert!((c.len - 0.1).abs() < 1e-4);
    let mut fast = Clip { start: 0.0, off: 0.0, len: 5.0, speed: 2.0, ..Clip::default() };
    trim(&mut fast, &film(), false, 9.0);
    assert_eq!(fast.len, 5.0, "twice the speed uses the file up twice as fast");
}
#[test]
fn snapping_catches_either_end_and_ripple_delete_closes_the_hole() {
    let mut cut = Cut::fresh();
    cut.doc.media = vec![film()];
    cut.doc.clips = vec![
        Clip { start: 0.0, len: 4.0, ..Clip::default() },
        Clip { start: 4.0, len: 2.0, ..Clip::default() },
        Clip { start: 9.0, len: 1.0, ..Clip::default() },
    ];
    assert_eq!(snapped(&cut.doc, Sel::Clip(2), 20.0, 6.08, 1.0, 0.1), 6.0);
    assert_eq!(snapped(&cut.doc, Sel::Clip(2), 20.0, 18.95, 1.0, 0.1), 19.0, "its end meets the playhead");
    assert_eq!(snapped(&cut.doc, Sel::Clip(2), 20.0, 7.5, 1.0, 0.1), 7.5);
    cut.sel = Sel::Clip(1);
    cut.ripple_delete();
    assert_eq!(cut.doc.clips.iter().map(|c| c.start).collect::<Vec<_>>(), vec![0.0, 7.0]);
    cut.sel = Sel::Clip(0);
    cut.duplicate();
    assert_eq!(cut.doc.clips[2].start, 8.0);
    cut.head = 4.5;
    cut.jump(false);
    assert_eq!(cut.head, 4.0);
    cut.jump(true);
    assert_eq!(cut.head, 7.0);
}
#[test]
fn edits_can_be_undone() {
    let mut cut = Cut::fresh();
    cut.add_adjust("blur", 1.0);
    cut.remember(true);
    cut.add_adjust("bw", 5.0);
    cut.remember(false);
    cut.remember(true);
    cut.history(true);
    assert_eq!(cut.doc.adjust.len(), 1);
    cut.history(true);
    assert!(cut.doc.adjust.is_empty());
    cut.history(false);
    assert_eq!(cut.doc.adjust.len(), 1);
}
