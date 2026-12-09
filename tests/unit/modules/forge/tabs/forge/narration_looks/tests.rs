use super::*;

#[test]
fn looks_survive_a_trip_through_the_tres() {
    let looks = json!({
        "active": "Night",
        "skins": {
            "Night": {"bg": "#101020e0", "border": "#ff7a2e", "font_size": 20.0, "left": 0.1, "blips": true, "font": "res://fonts/a b.ttf", "choice_bg": ""},
            "Day \"bright\"": {"text": "#000000ff", "radius": 4.0, "texture": "res://ui/box.png"}
        }
    });
    let file = to_tres(&looks);
    assert!(file.starts_with("[gd_resource type=\"Resource\" script_class=\"KilnNarrationLooks\""));
    assert!(
        file.contains("res://addons/kiln_narration/narration_skin.gd")
            && file.contains("[ext_resource type=\"Font\" path=\"res://fonts/a b.ttf\"")
    );
    assert!(!file.contains("choice_bg"), "an empty choice colour keeps Godot's default");
    let back = from_tres(&file);
    assert_eq!(back["active"], "Night");
    let night = &back["skins"]["Night"];
    assert_eq!(night["bg"], "#101020e0");
    assert_eq!(night["font_size"], 20.0);
    assert_eq!(night["left"], 0.1);
    assert_eq!(night["blips"], true);
    assert_eq!(night["font"], "res://fonts/a b.ttf");
    assert!(night.get("script").is_none());
    let day = &back["skins"]["Day \"bright\""];
    assert_eq!(day["texture"], "res://ui/box.png");
    assert_eq!(day["radius"], 4.0);
}

#[test]
fn no_file_means_no_looks() {
    assert_eq!(read(std::path::Path::new("/nonexistent")), json!({}));
}
