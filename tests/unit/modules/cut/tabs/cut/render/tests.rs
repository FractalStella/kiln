use super::*;
fn doc() -> Doc {
    let mut d = Doc::default();
    d.media = vec![
        Media { path: "a.mp4".into(), dur: 10.0, video: true, audio: true, still: false, vw: 1280, vh: 720 },
        Media { path: "b.png".into(), dur: 5.0, video: true, audio: false, still: true, vw: 0, vh: 0 },
        Media { path: "m.ogg".into(), dur: 30.0, video: false, audio: true, still: false, vw: 0, vh: 0 },
    ];
    d.clips = vec![
        Clip { media: 0, len: 4.0, ..Clip::default() },
        Clip {
            media: 0,
            start: 4.0,
            off: 4.0,
            len: 6.0,
            trans: Some(Trans { kind: "wipeleft".into(), dur: 1.0 }),
            fx: vec![Fx::new("blur"), Fx::new("color")],
            ..Clip::default()
        },
        Clip {
            media: 1,
            start: 2.0,
            len: 3.0,
            layer: 1,
            key: Keyer { mode: 1, ..Keyer::default() },
            masks: vec![Mask { shape: 1, pts: vec![[0.1, 0.1], [0.9, 0.9]], ..Mask::default() }],
            keys: vec![Key { t: 0.0, xf: Xf::default(), ease: 3 }, Key { t: 3.0, xf: Xf { s: 2.0, x: 0.1, ..Xf::default() }, ease: 0 }],
            ..Clip::default()
        },
        Clip { media: 2, track: 1, len: 8.0, speed: 2.0, fin: 1.0, ..Clip::default() },
    ];
    d
}
#[test]
fn graph_strings() {
    let d = doc();
    let (a, masks) = d.export_plan("out.mp4", "/tmp/m").unwrap();
    let f = &a[a.iter().position(|x| x == "-filter_complex").unwrap() + 1];
    assert!(f.contains("xfade=transition=wipeleft:duration=1.000:offset=4.000"), "{f}");
    assert!(f.contains("gblur=sigma=8.0000") && !f.contains("eq="), "{f}");
    assert!(f.contains("chromakey=color=0x00ff00:similarity=0.1500") && f.contains("despill=type=green"), "{f}");
    assert!(
        f.contains("alphamerge") && f.contains("perspective=") && f.contains("eval=frame") && f.contains("if(lt((0.000+in/30),3.0000)"),
        "{f}"
    );
    assert!(
        f.contains("[r0]overlay=0:0:eof_action=pass") && f.contains("[o0][r1]overlay") && f.contains("setpts=PTS-STARTPTS+2.000/TB[r1]"),
        "{f}"
    );
    assert!(f.contains("atempo=2.0000") || f.contains("atempo=2,"), "{f}");
    assert!(f.contains("afade=t=in:st=0:d=1.000") && f.contains("amix=inputs="), "{f}");
    assert_eq!(masks.len(), 1);
    assert_eq!((masks[0].clip, masks[0].n, masks[0].path.as_str()), (2, 1, "/tmp/m/m2.png"));
    assert!(a.windows(2).any(|w| w == ["-loop", "1"]) && a.last().unwrap() == "out.mp4");
    assert!(a.windows(4).any(|w| w == ["-ss", "0.000", "-t", "5.000"]), "{a:?}");
    let (p, _) = d.preview_plan(4.5, 640, None, "/tmp/m").unwrap();
    let pf = &p[p.iter().position(|x| x == "-filter_complex").unwrap() + 1];
    assert!(
        pf.contains("xfade=transition=wipeleft:duration=1.000:offset=0.000") && pf.contains("trim=start=4.483") && pf.contains("s=640x360"),
        "{pf}"
    );
    assert!(Doc::default().ffmpeg_args("x").is_err());
}
#[test]
fn the_effects_track_applies_only_during_its_own_time() {
    let mut d = doc();
    d.adjust =
        vec![Adjust { start: 2.0, len: 1.5, fx: Fx::new("bw") }, Adjust { start: 6.0, len: 1.0, fx: Fx { on: false, ..Fx::new("blur") } }];
    let (a, _) = d.export_plan("out.mp4", "/tmp/m").unwrap();
    let f = &a[a.iter().position(|x| x == "-filter_complex").unwrap() + 1];
    assert!(
        f.contains("hue=s=0.0000,scale=1920:1080[jf0]") && f.contains("enable='between(t,2.000,3.500)'[j0]") && !f.contains("[j1]"),
        "{f}"
    );
}
#[test]
fn keyframes_and_masks() {
    let k = [Key { t: 0.0, xf: Xf { s: 1.0, ..Xf::default() }, ease: 3 }, Key { t: 2.0, xf: Xf { s: 3.0, ..Xf::default() }, ease: 0 }];
    let c = Clip { keys: k.to_vec(), ..Clip::default() };
    assert!((c.xf_at(1.0).s - 2.0).abs() < 1e-4 && (c.xf_at(5.0).s - 3.0).abs() < 1e-4 && c.xf_at(-1.0).s == 1.0);
    assert_eq!(
        chan(&k, 1.0, |v| v.s, "T"),
        "if(lt(T,0.0000),1.0000,if(lt(T,2.0000),1.0000+(2.0000)*clip((T-0.0000)/2.0000,0,1)*clip((T-0.0000)/2.0000,0,1)*(3-2*clip((T-0.0000)/2.0000,0,1)),3.0000))"
    );
    let f = Xf::framing([0.25, 0.25, 0.5, 0.5], [0.0; 4]);
    assert!((f.s - 2.0).abs() < 1e-5 && f.x.abs() < 1e-5);
    let m =
        Clip { masks: vec![Mask { shape: 0, pts: vec![[0.25, 0.25], [0.75, 0.75]], feather: 0.0, ..Mask::default() }], ..Clip::default() };
    let a = mask_alpha(&m, 0.0, 8, 8, true);
    assert_eq!((a[0], a[3 * 8 + 3]), (0, 255));
    let inv = Clip { masks: vec![Mask { invert: true, ..m.masks[0].clone() }], ..Clip::default() };
    assert_eq!(mask_alpha(&inv, 0.0, 8, 8, true)[0], 255);
}
#[test]
#[ignore = "needs ffmpeg"]
fn ffmpeg_runs_the_graph() {
    let dir = std::env::temp_dir().join(format!("kiln-cut-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = |n: &str| dir.join(n).display().to_string();
    let ok = |a: &[String]| {
        std::process::Command::new("ffmpeg")
            .args(a)
            .output()
            .map(|o| {
                if !o.status.success() {
                    eprintln!("{}", String::from_utf8_lossy(&o.stderr));
                }
                o.status.success()
            })
            .unwrap_or(false)
    };
    if !ok(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=s=320x180:r=30:d=10",
        "-f",
        "lavfi",
        "-i",
        "sine=d=10",
        "-shortest",
        &p("a.mp4"),
    ]
    .map(String::from))
    {
        eprintln!("no ffmpeg, skipped");
        return;
    }
    assert!(ok(&[
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "color=c=0x00ff00:s=160x120,drawbox=x=40:y=30:w=80:h=60:c=red:t=fill",
        "-frames:v",
        "1",
        &p("b.png")
    ]
    .map(String::from)));
    let mut d = doc();
    d.media[0].path = p("a.mp4");
    d.media[1].path = p("b.png");
    d.media[1].vw = 160;
    d.media[1].vh = 120;
    d.media[2].path = p("a.mp4");
    d.w = 320;
    d.h = 180;
    d.clips[1].reverse = true;
    d.clips[0].fx = FX.iter().map(|x| Fx::new(x.id)).collect();
    d.clips[0].keys = vec![Key::default(), Key { t: 4.0, xf: Xf { r: 30.0, crop: [0.1, 0.0, 0.2, 0.0], ..Xf::default() }, ease: 1 }];
    d.clips[2].masks[0].keys =
        vec![MaskKey { t: 0.0, pts: vec![[0.0, 0.0], [0.5, 0.5]] }, MaskKey { t: 3.0, pts: vec![[0.5, 0.5], [1.0, 1.0]] }];
    d.adjust = FX.iter().enumerate().map(|(k, x)| Adjust { start: k as f32 * 0.4, len: 0.4, fx: Fx::new(x.id) }).collect();
    let (a, m) = d.export_plan(&p("out.mp4"), &p("masks")).unwrap();
    d.write_masks(&m).unwrap();
    assert!(ok(&a), "export failed");
    for t in [0.5, 3.0, 4.5, 9.0] {
        let (a, m) = d.preview_plan(t, 160, Some((2, 1)), &p("pm")).unwrap();
        d.write_masks(&m).unwrap();
        let o = std::process::Command::new("ffmpeg").args(&a).output().unwrap();
        assert!(o.status.success() && o.stdout.starts_with(b"\x89PNG"), "preview at {t}: {}", String::from_utf8_lossy(&o.stderr));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
