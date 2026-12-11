use super::*;

fn at(scene: &str, x: f32, body: i64, dead: bool) -> Option<Reading> {
    Some(Reading { scene: scene.into(), dims: 2, at: [x, 0.0, 0.0], body, dead })
}

#[test]
fn a_probe_reply_is_read_and_bad_replies_are_ignored() {
    let read = parse("res://a.tscn|2|10.5|-4.0|0.0|77|0\n").unwrap();
    assert_eq!((read.scene.as_str(), read.dims, read.at, read.body, read.dead), ("res://a.tscn", 2, [10.5, -4.0, 0.0], 77, false));
    for bad in ["", "ERR script did not compile", "res://a.tscn|4|1|1|1|1|0", "res://a.tscn|2|nan|1|0|1|0", "|2|1|1|0|1|0"] {
        assert!(parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn walking_stalling_and_dying_are_told_apart_and_kept_on_disk() {
    let dir = std::env::temp_dir().join(format!("kiln-playheat-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut heat = PlayHeat::default();
    heat.open(&dir);
    for step in 0..10 {
        heat.record(at("res://a.tscn", step as f32 * 100.0, 1, false));
    }
    for _ in 0..40 {
        heat.record(at("res://a.tscn", 900.0, 1, false));
    }
    heat.record(at("res://a.tscn", 0.0, 2, false));
    heat.record(at("res://a.tscn", 50.0, 2, true));
    heat.record(at("res://a.tscn", 50.0, 2, true));
    heat.record(at("res://a.tscn", 0.0, 3, false));
    heat.record(at("res://b.tscn", 0.0, 4, false));
    heat.record(None);
    let a = &heat.scenes["res://a.tscn"];
    assert_eq!(a.stalls, vec![[900.0, 0.0, 0.0]]);
    assert_eq!(a.deaths, vec![[900.0, 0.0, 0.0], [0.0, 0.0, 0.0]]);
    assert_eq!(a.path.len(), 52);
    assert_eq!(heat.scenes["res://b.tscn"].deaths.len(), 1);
    heat.stopped();
    let mut again = PlayHeat::default();
    again.open(&dir);
    assert_eq!(again.scenes["res://a.tscn"].deaths.len(), 2);
    again.clear("res://a.tscn");
    let mut empty = PlayHeat::default();
    empty.open(&dir);
    assert!(!empty.scenes.contains_key("res://a.tscn") && empty.scenes.contains_key("res://b.tscn"));
    std::fs::remove_dir_all(&dir).ok();
}
