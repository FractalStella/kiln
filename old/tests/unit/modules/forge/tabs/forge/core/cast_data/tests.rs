use super::*;

#[test]
fn characters_survive_a_trip_through_the_tres() {
    let cast = vec![
        json!({"id": "mira", "name": "Mira \"M\"", "color": "#ff0000", "portraits": {"default": "res://m.png", "smile": "res://m_smile.tscn"},
               "text_speed": 0.5, "mouths": {"default": {"open": "res://o.png"}}, "outfits": {"coat": {"unlock": "cg_a", "portraits": {"default": "res://c.png"}}},
               "voice": "res://voice/mira", "voice_clips": [{"id": "hi", "title": "Hello", "path": "res://hi.ogg"}], "notes": "Line one\nline two"}),
        json!({"id": "brom", "name": "Brom", "color": "#ff7a2e", "portraits": {}, "text_speed": 1.0, "mouths": {}, "outfits": {},
               "voice": "", "voice_clips": [], "notes": ""}),
    ];
    let file = to_tres(&cast);
    assert!(file.starts_with("[gd_resource type=\"Resource\" script_class=\"KilnCharacters\""), "{file}");
    assert!(file.contains("res://addons/kiln_narration/character.gd"));
    assert_eq!(from_tres(&file), cast);
}

#[test]
fn dictionaries_godot_spreads_over_lines_are_read() {
    let file = "[gd_resource type=\"Resource\" script_class=\"KilnCharacters\" format=3]\n\n\
        [ext_resource type=\"Script\" path=\"res://addons/kiln_narration/character.gd\" id=\"1\"]\n\n\
        [sub_resource type=\"Resource\" id=\"a\"]\nscript = ExtResource(\"1\")\nid = \"mira\"\nportraits = {\n\"default\": \"res://m.png\",\n\"sad\": \"res://s.png\"\n}\n\n\
        [resource]\ncharacters = Array[ExtResource(\"1\")]([SubResource(\"a\")])\n";
    let back = from_tres(file);
    assert_eq!(back[0]["portraits"]["sad"], "res://s.png");
    assert_eq!(back[0]["color"], "#ff7a2e");
}
