//! Tests of the reader for the engine's text files.

use kiln_godot_files::text::Text;
use kiln_godot_files::value::Value;

const SETTINGS: &str = "; Kiln game settings (game.kgame), format 1\n\nconfig_version=5\n\n[application]\n\nconfig/name=\"Moss\"\nconfig/tags=PackedStringArray(\"a\", \"b, c\")\n\n[input]\n\njump={\n\"deadzone\": 0.5,\n\"events\": [Object(InputEventKey,\"keycode\":32)\n]\n}\n";

fn read(text: &str) -> Text {
    Text::read(text).unwrap()
}

#[test]
fn a_file_that_is_not_changed_comes_back_the_same() {
    let odd = "[gd_scene format=3]\n\n\n[node name=\"A\" type=\"Label\"]\ntext = \"[node name=\\\"x\\\"]\n; not a comment\na = b\n\"\n  spaced   =  Vector2( 1, 2 )  \n; a comment\nd = {\n\"a\": [1, 2]\n}";
    let binds = "[connection signal=\"a\" from=\".\" to=\".\" method=\"b\" binds= [\"]\", {\n\"k\": 1\n}]]\n";
    for text in ["", "\n\n", "; only a comment", SETTINGS, odd, binds, &SETTINGS.replace('\n', "\r\n")] {
        assert_eq!(read(text).to_string(), text);
    }
    let odd = read(odd);
    assert_eq!(odd.sections.len(), 3, "what a text says is never a line of the file");
    assert_eq!(odd.sections[2].get("spaced"), Some(Value("Vector2( 1, 2 )".into())));
    assert_eq!(odd.sections[2].get("text").unwrap().text().unwrap(), "[node name=\"x\"]\n; not a comment\na = b\n");
    let binds = read(binds);
    assert_eq!(binds.sections[1].field("binds").unwrap().0, "[\"]\", {\n\"k\": 1\n}]");
    assert_eq!(binds.sections[1].field_text("method").as_deref(), Some("b"));
}

#[test]
fn values_are_found_by_their_path() {
    for text in [SETTINGS, &SETTINGS.replace('\n', "\r\n")] {
        let settings = read(text);
        assert_eq!(settings.get("application/config/name").unwrap().text().as_deref(), Some("Moss"));
        assert_eq!(settings.get("config_version").unwrap().numbers(), [5.0]);
        assert_eq!(settings.get("application/config/tags").unwrap().texts(), ["a", "b, c"]);
        assert!(settings.get("input/jump").unwrap().0.ends_with("]\r\n}") || settings.get("input/jump").unwrap().0.ends_with("]\n}"));
        assert_eq!((settings.get("application/name"), settings.get("other/config/name")), (None, None));
    }
}

#[test]
fn only_what_is_changed_is_different() {
    let mut settings = read(SETTINGS);
    settings.set("application/config/name", "Fern \"2\"");
    settings.set("input/jump", Value("{}".into()));
    let one = SETTINGS.replace("\"Moss\"", "\"Fern \\\"2\\\"\"");
    let (before, _) = one.split_once("jump=").unwrap();
    assert_eq!(settings.to_string(), format!("{before}jump={{}}\n"));

    let mut settings = read(SETTINGS);
    settings.set("application/run/main_scene", "res://a.tscn");
    settings.set("display/window/size/viewport_width", 1280);
    settings.set("first", true);
    let text =
        SETTINGS.replace("\"b, c\")\n", "\"b, c\")\nrun/main_scene=\"res://a.tscn\"\n").replace("version=5\n", "version=5\nfirst=true\n");
    assert_eq!(settings.to_string(), text + "\n[display]\n\nwindow/size/viewport_width=1280\n");

    settings.remove("application/run/main_scene");
    settings.remove("first");
    settings.remove("input/no such");
    assert_eq!(settings.to_string(), SETTINGS.to_string() + "\n[display]\n\nwindow/size/viewport_width=1280\n");
}

#[test]
fn a_setting_can_be_added_to_any_file() {
    let set = |text: &str, path: &str| {
        let mut settings = read(text);
        settings.set(path, 1);
        assert_eq!(read(&settings.to_string()).get(path), Some(1.into()), "{text:?}");
        settings.to_string()
    };
    assert_eq!(set("", "a/b"), "[a]\n\nb=1\n");
    assert_eq!(set("", "b"), "b=1\n");
    assert_eq!(set("[a]", "a/b"), "[a]\n\nb=1\n");
    assert_eq!(set("[a]\n\nc=2", "a/b"), "[a]\n\nc=2\nb=1\n");
    assert_eq!(set("[a]\n\nc=2", "d/b"), "[a]\n\nc=2\n\n[d]\n\nb=1\n");
    assert_eq!(set("; top\n\n[a]\n\nc=2\n", "b"), "; top\n\nb=1\n\n[a]\n\nc=2\n");
    assert_eq!(set("[a]\r\n\r\nc=2\r\n", "a/b"), "[a]\r\n\r\nc=2\r\nb=1\r\n");
    assert_eq!(set("[a]\n\nc=2\n", "a/my key"), "[a]\n\nc=2\n\"my key\"=1\n");
    assert_eq!(set("[my mod]\n\nc=2\n", "my mod/b"), "[my mod]\n\nc=2\nb=1\n");
}

#[test]
fn fields_and_settings_of_a_scene_change_in_place() {
    let mut scene = read(
        "[gd_scene format=3]\n\n[node name=\"A\"  type=\"Node2D\" groups=[\"x y\", \"z\"]]\nspeed = 2.0\n\n[node name=\"B\" parent=\".\"]\n",
    );
    let node = &mut scene.sections[2];
    node.set_field("name", "Hero");
    node.remove_field("type");
    node.set_field("index", Value("\"0\"".into()));
    assert!(node.rename("speed", "pace") && !node.rename("speed", "pace"));
    node.set("visible", false);
    scene.sections[3].set("scale", Value::of("Vector2", &[1.0, 0.5]));
    assert_eq!(
        scene.to_string(),
        "[gd_scene format=3]\n\n[node name=\"Hero\" groups=[\"x y\", \"z\"] index=\"0\"]\npace = 2.0\nvisible = false\n\n[node name=\"B\" parent=\".\"]\nscale = Vector2(1.0, 0.5)\n"
    );
}

#[test]
fn a_damaged_file_says_where() {
    let line = |text: &str| Text::read(text).unwrap_err().line;
    assert_eq!(line("[a]\n\n<<<<<<< ours\nb=1\n=======\nb=2\n>>>>>>> theirs\n"), 3);
    assert_eq!(line("[a]\n\nb=1\n=======\n"), 4);
    assert_eq!(line("[a]\nb=\"never closed\n\n[c]\n"), 2);
    assert_eq!(line("[a]\nb={\n"), 2);
    assert_eq!(line("[a\nb=1\n"), 1);
    assert_eq!(line("[a]\njust words\n"), 2);
}

#[test]
fn values_are_written_and_read_as_the_engine_does() {
    for text in ["", "plain", "a \"b\" \\ c\nd", "é 😀", "\\n"] {
        assert_eq!(Value::from(text).text().as_deref(), Some(text));
    }
    assert_eq!(Value("\"\\u00e9\\t\\U01F600\"".into()).text().unwrap(), "é\t😀");
    assert_eq!([Value::from(1.0), Value::from(0.1), Value::from(3)], ["1.0", "0.1", "3"].map(|v| Value(v.into())));
    assert_eq!(Value("Color(1, 0.5, 0, 1)".into()).numbers(), [1.0, 0.5, 0.0, 1.0]);
    assert_eq!((Value("true".into()).is_on(), Value("1".into()).is_on()), (Some(true), None));
    let texts = ["a".to_string(), "b, \"c\"".into()];
    assert_eq!(Value::from(&texts[..]).0, "PackedStringArray(\"a\", \"b, \\\"c\\\"\")");
    assert_eq!(Value::from(&texts[..]).texts(), texts);
    for not_a_text in ["12", "\"a\" + \"b\"", "&\"name\"", "\"open"] {
        assert_eq!(Value(not_a_text.into()).text(), None, "{not_a_text}");
    }
}
