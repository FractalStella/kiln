use super::*;
use egui::pos2;

#[test]
fn a_drag_becomes_a_region_in_picture_fractions() {
    let picture = Rect::from_min_size(pos2(100.0, 50.0), vec2(200.0, 100.0));
    assert_eq!(drawn_region(pos2(150.0, 75.0), pos2(250.0, 125.0), picture), Some([0.25, 0.25, 0.5, 0.5]));
    assert_eq!(drawn_region(pos2(250.0, 125.0), pos2(0.0, 0.0), picture), Some([0.0, 0.0, 0.75, 0.75]));
    assert_eq!(drawn_region(pos2(150.0, 75.0), pos2(151.0, 76.0), picture), None);
}

#[test]
fn regions_land_where_the_kit_reads_them() {
    let mut censor = json!({});
    region_list(&mut censor, Target::Censor, "res://a.png", -1).unwrap().push(json!({"rect": [0, 0, 1, 1]}));
    assert_eq!(censor["res://a.png"].as_array().unwrap().len(), 1);
    assert!(region_list(&mut censor, Target::Censor, "", -1).is_none());
    let mut scene = json!({"stages": [{"name": "A"}]});
    region_list(&mut scene, Target::Touch, "", -1).unwrap().push(json!(1));
    region_list(&mut scene, Target::Touch, "", 0).unwrap().push(json!(2));
    assert_eq!((scene["regions"].clone(), scene["stages"][0]["regions"].clone()), (json!([1]), json!([2])));
    assert!(region_list(&mut scene, Target::Touch, "", 4).is_none());
}

#[test]
fn colours_read_with_and_without_alpha() {
    assert_eq!(parse_colour("#ff7a2e"), Some(Color32::from_rgb(255, 122, 46)));
    assert_eq!(parse_colour("#00000080"), Some(Color32::from_rgba_unmultiplied(0, 0, 0, 128)));
    assert_eq!(parse_colour("red"), None);
    assert_eq!(parse_colour("#12"), None);
}
