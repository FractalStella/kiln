use super::*;
const WEB: &str = r#"{"kilnMusic":1,"song":{"id":"gabc","name":"Web song","mode":"tracker","bpm":125,"master":{"vol":0.8,"reverb":{"on":true,"mix":0.25},"delay":{"on":true,"time":0.3,"fb":0.3,"mix":0.2}},
      "tr":{"channels":2,"rpb":4,"patterns":[{"rows":8,"ch":[{"0":{"n":60,"i":0,"v":48},"4":{"n":-1}},{"2":{"n":64,"i":1,"v":40,"fx":"0","fp":55},"3":{"fx":"0","fp":55}}]}],"order":[0],
      "chan":[{"vol":0.8,"pan":0,"mute":false,"solo":false,"send":0.1,"dsend":0},{"vol":0.7,"pan":0.2,"mute":false,"solo":false,"send":0,"dsend":0}]},"roll":null},
      "instruments":[{"id":"i_lead","name":"Lead","type":"pulse","p":{"a":0.005,"d":0.1,"s":0.6,"r":0.1,"gain":0.3,"vib":{"rate":5.5,"depth":0,"delay":0.15},"pe":{"cents":0,"time":0.06},"duty":0.5}},
      {"id":"i_s","name":"Smp","type":"sample","p":{"hash":"abc123","file":"x.wav","root":60,"loop":true,"loopStart":0.1,"loopEnd":0.4,"a":0.002,"r":0.08,"gain":0.8}}],"sfx":[]}"#;
#[test]
fn web_song_round_trips() {
    let v: Value = serde_json::from_str(WEB).unwrap();
    let (song, insts, sfx) = parse_song_file(&v).unwrap();
    let t = song.tr.as_ref().unwrap();
    assert_eq!(t.patterns[0].ch.len(), 2);
    assert_eq!(t.patterns[0].ch[0].len(), 8);
    assert_eq!(t.patterns[0].ch[0][0].n, Some(60));
    assert_eq!(t.patterns[0].ch[0][4].n, Some(-1));
    assert_eq!(t.patterns[0].ch[1][2].fx, Some('0'));
    assert_eq!(t.patterns[0].ch[1][2].fp, 55);
    assert!(t.patterns[0].ch[1][0].is_empty());
    assert!(insts[1].p.looping && (insts[1].p.loop_start - 0.1).abs() < 1e-6 && (insts[1].p.loop_end - 0.4).abs() < 1e-6);
    let out = song_file(&song, &insts.iter().collect::<Vec<_>>(), &sfx.iter().collect::<Vec<_>>());
    assert_eq!(out["kilnMusic"], 1);
    assert_eq!(out["song"]["tr"]["channels"], 2);
    assert!(out["song"]["tr"]["patterns"][0]["ch"][0].is_object());
    assert_eq!(out["song"]["tr"]["patterns"][0]["ch"][0].as_object().unwrap().len(), 2);
    assert_eq!(out["instruments"][1]["p"]["loopStart"].as_f64().map(|x| (x * 10.0).round()), Some(1.0));
    assert!(out["instruments"][1]["p"].get("loop_start").is_none());
    let (s2, i2, _) = parse_song_file(&out).unwrap();
    assert_eq!(s2, song);
    assert_eq!(i2, insts);
}
#[test]
fn roll_song_and_project_music() {
    let insts = starter_instruments();
    let roll = demo_roll(&insts);
    let f = song_file(&roll, &insts.iter().collect::<Vec<_>>(), &[]);
    let (s, i, _) = parse_song_file(&f).unwrap();
    assert_eq!(s, roll);
    assert_eq!(i.len(), insts.len());
    let tr = demo_tracker(&insts);
    let f = song_file(&tr, &[], &[]);
    assert_eq!(parse_song_file(&f).unwrap().0, tr);
    let proj = json!({"music": {"songs": [serde_json::from_str::<Value>(WEB).unwrap()["song"].clone()], "instruments": serde_json::from_str::<Value>(WEB).unwrap()["instruments"].clone(), "sfx": [], "assets": [{"hash": "abc123", "name": "x.wav", "size": 3, "kind": "sample", "embedded": true, "embed": "AQID"}]}});
    let (d, assets) = parse_project_music(&proj).unwrap();
    assert_eq!(d.songs.len(), 1);
    assert_eq!(assets, vec![("abc123".to_string(), vec![1u8, 2, 3])]);
    assert_eq!(d.assets[0].kind, "sample");
}
#[test]
fn instrument_and_sfx_files() {
    let i = default_inst(InstType::Sample, Some("s"));
    let f = instrument_file(&i, None);
    assert_eq!(parse_instrument_file(&f).unwrap().0, i);
    let e = SfxEntry { id: "s1".into(), name: "boom".into(), params: Default::default() };
    let g = sfx_file(&e);
    let b = parse_sfx_file(&g).unwrap();
    assert_eq!((b.name.as_str(), &b.params), ("boom", &e.params));
    assert!(parse_song_file(&json!({"x": 1})).is_err());
}
