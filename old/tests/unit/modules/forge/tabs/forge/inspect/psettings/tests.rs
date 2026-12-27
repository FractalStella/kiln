use super::*;
#[test]
fn enum_hints_parse() {
    assert_eq!(
        parse_enum("Windowed,Minimized,Max:5,Next"),
        vec![(0, "Windowed".into()), (1, "Minimized".into()), (5, "Max".into()), (6, "Next".into())]
    );
}
#[test]
fn kinds_from_host() {
    assert_eq!(host_kind(2, "range", "0,100,1"), Kind::Int(Some((0.0, 100.0))));
    assert_eq!(host_kind(4, "file", "*.png,*.svg"), Kind::Image);
    assert_eq!(host_kind(4, "file", "*.tscn"), Kind::File("tscn".into()));
    assert_eq!(host_kind(20, "", ""), Kind::Color);
    assert_eq!(host_kind(4, "enum", "a,b"), Kind::EnumStr(vec!["a".into(), "b".into()]));
}
#[test]
fn set_and_reset_write_project_godot() {
    let d = std::env::temp_dir().join(format!("kiln-ps-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("game.kgame"), "config_version=5\n\n[application]\n\nconfig/name=\"A\"\n").unwrap();
    let mut s = PSet::default();
    s.load(&d);
    assert_eq!(s.rows.iter().find(|r| r.name == "application/config/name").unwrap().val, "\"A\"");
    s.set_val(&d, "application/config/name", "\"B\"");
    s.set_val(&d, "display/window/size/viewport_width", "1920");
    let t = std::fs::read_to_string(d.join("game.kgame")).unwrap();
    assert_eq!(pcfg::get(&t, "application/config/name").unwrap(), "\"B\"");
    assert_eq!(pcfg::get(&t, "display/window/size/viewport_width").unwrap(), "1920");
    s.reset(&d, "display/window/size/viewport_width");
    let t = std::fs::read_to_string(d.join("game.kgame")).unwrap();
    assert!(pcfg::get(&t, "display/window/size/viewport_width").is_none());
    s.set_val(&d, "display/window/size/viewport_width", "1152");
    assert!(pcfg::get(&std::fs::read_to_string(d.join("game.kgame")).unwrap(), "display/window/size/viewport_width").is_none());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn every_common_setting_has_a_page_that_shows_it() {
    let shown = [Sub::Game, Sub::Window, Sub::Controls, Sub::Graphics, Sub::Sound, Sub::Languages];
    for spec in basic_specs() {
        assert!(shown.contains(&page_of(spec.0)), "{} is on a page that does not draw common settings", spec.0);
    }
}

#[test]
fn the_file_wins_over_what_the_engine_started_with() {
    let list = serde_json::json!([
        { "n": "application/config/name", "t": 4, "v": "\"Old\"", "d": "\"\"" },
        { "n": "physics/2d/default_gravity", "t": 3, "v": "500.0", "d": "980.0" },
    ]);
    let mut set = PSet::default();
    set.merge(list.as_array().unwrap(), "[application]\n\nconfig/name=\"New\"\n");
    let value = |name: &str| set.rows.iter().find(|r| r.name == name).unwrap().val.clone();
    assert_eq!(value("application/config/name"), "\"New\"");
    assert_eq!(value("physics/2d/default_gravity"), "980.0", "taken out of the file: back to its default");
}
