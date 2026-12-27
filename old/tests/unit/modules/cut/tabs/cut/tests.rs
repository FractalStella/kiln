use super::*;
#[test]
fn split_pack_and_old_saves() {
    let mut c = Cut::fresh();
    c.doc.media = vec![
        Media { path: "a.mp4".into(), dur: 10.0, video: true, audio: true, ..Media::default() },
        Media { path: "b.png".into(), dur: 5.0, video: true, still: true, ..Media::default() },
        Media { path: "m.ogg".into(), dur: 30.0, audio: true, ..Media::default() },
    ];
    c.add_clip(0);
    c.add_clip(1);
    c.add_clip(2);
    assert_eq!(c.doc.clips.iter().map(|x| (x.track, x.start)).collect::<Vec<_>>(), vec![(0, 0.0), (0, 10.0), (1, 0.0)]);
    c.doc.clips[0].keys = vec![Key::default(), Key { t: 8.0, ..Key::default() }];
    c.sel = Sel::Clip(0);
    c.head = 4.0;
    c.split();
    assert_eq!((c.doc.clips[0].len, c.doc.clips[1].off, c.doc.clips[1].len, c.doc.clips[1].start), (4.0, 4.0, 6.0, 4.0));
    assert_eq!(c.doc.clips[1].keys[0].t, 4.0);
    c.doc.clips[1].start = 6.0;
    c.run("pack");
    assert_eq!(c.doc.clips.iter().filter(|x| x.track == 0).map(|x| x.start).collect::<Vec<_>>(), vec![0.0, 4.0, 10.0]);
    let mut d: Doc = serde_json::from_str(r#"{"media":[{"path":"a.mp4","dur":3,"video":true}],"clips":[{"media":0,"track":0,"start":0,"off":0,"len":2,"vol":1,"fade":0.5,"mute":false}]}"#).unwrap();
    d.migrate();
    assert_eq!((d.clips[0].fin, d.clips[0].fout, d.clips[0].speed, d.clips[0].opacity, d.clips[0].xf.s), (0.5, 0.5, 1.0, 1.0, 1.0));
}
