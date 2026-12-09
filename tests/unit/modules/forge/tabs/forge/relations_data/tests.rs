use super::*;

#[test]
fn people_survive_a_trip_through_the_tres() {
    let people = json!({
        "mira": {"name": "Mira \"M\"", "start": 5, "max": 80, "levels": [{"name": "Stranger", "at": 0}, {"name": "Friend, close", "at": 20}],
                 "likes": ["flower", "a, b"], "dislikes": ["junk"], "gift": 4, "talk": 2},
        "sam": {"name": "Sam", "levels": []}
    });
    let file = to_tres(&people);
    assert!(file.starts_with("[gd_resource type=\"Resource\" script_class=\"KilnPeople\""), "{file}");
    assert!(file.contains("res://addons/kiln_relations/person.gd"));
    let back = from_tres(&file);
    assert_eq!(back["mira"]["name"], "Mira \"M\"");
    assert_eq!(back["mira"]["start"], 5);
    assert_eq!(back["mira"]["max"], 80);
    assert_eq!(back["mira"]["levels"][1]["name"], "Friend, close");
    assert_eq!(back["mira"]["levels"][1]["at"], 20);
    assert_eq!(back["mira"]["likes"], json!(["flower", "a, b"]));
    assert_eq!(back["mira"]["gift"], 4);
    assert_eq!(back["sam"]["max"], 100);
    assert_eq!(back["sam"]["talk"], 1);
}

#[test]
fn no_file_means_no_people() {
    assert_eq!(read(std::path::Path::new("/nonexistent")), json!({}));
}
