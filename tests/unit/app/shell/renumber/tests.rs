use super::*;

fn picture(pixel: u8) -> Vec<u8> {
    crate::imgfmt::png(2, 2, &[pixel; 16], image::ExtendedColorType::Rgba8).unwrap()
}
fn put(all: &mut HashMap<String, Vec<u8>>, name: &str, value: Value) {
    all.insert(name.into(), serde_json::to_vec(&value).unwrap());
}
fn get(all: &HashMap<String, Vec<u8>>, name: &str) -> Value {
    json_of(&all[name]).unwrap()
}

fn session() -> Shared {
    let mut shared = Shared::default();
    shared.add_texture("held", 2, 2, vec![10; 16]);
    shared.add_texture("same", 2, 2, vec![30; 16]);
    shared
}

fn file() -> HashMap<String, Vec<u8>> {
    use serde_json::json;
    let mut all = HashMap::new();
    put(&mut all, "shared.json", json!({"next_id": 2, "textures": [{"id": 1, "name": "a"}, {"id": 2, "name": "b"}]}));
    all.insert("shared/1.png".into(), picture(200));
    all.insert("shared/2.png".into(), picture(30));
    let sky =
        crate::godot_props::LINKS.iter().find(|l| matches!(l.kind, crate::godot_props::LK::Tex)).map(crate::godot_props::link_key).unwrap();
    put(
        &mut all,
        "model/scene.json",
        json!({"materials": [{"id": 1, "tex": 1, "links": {sky.clone(): "1"}}, {"id": 2, "tex": 2}], "env": {"links": {sky.clone(): "1", "Camera3D.environment": "1"}}, "objects": [{"id": 1, "links": {sky: "2"}}]}),
    );
    put(
        &mut all,
        "rig2d/doc.json",
        json!({"width": 1, "state": {"next_id": 1, "ext": {"fills": {"0": {"tex": 1}}, "liquids": {"1": {"look": {"tex": 1}}, "2": {"look": {"tex": null}}}}}}),
    );
    all.insert("paint/layers/1.json".into(), b"{}".to_vec());
    all.insert("paint/layers/1_0.png".into(), picture(1));
    all.insert("paint/layers/2.json".into(), b"{}".to_vec());
    all.insert("paint/refs/1_0.img".into(), picture(2));
    all.insert("paint/timelapse/1.json".into(), b"{}".to_vec());
    all.insert("paint/timelapse/1_0.png".into(), picture(3));
    put(
        &mut all,
        "paint/state.json",
        json!({"cur": 1, "main": 1, "open": [2, 1], "fresh": [1], "board_pos": {"1": [5, 5], "2": [0, 0]}, "guides": {"1": {}}, "refs": {"1": [{}]}, "used": {"1": 7}}),
    );
    put(&mut all, "paint/anims.json", json!({"animations": [{"tex": 1}, {"tex": 2}]}));
    put(&mut all, "generate/state.json", json!({"linked": 1, "seed": 1}));
    put(&mut all, "patterns/state.json", json!({"design": {"linked": 1}, "genr": {"linked": 2, "src": 1}}));
    put(&mut all, "nodes/graphs.json", json!({"selected": 1, "graphs": [[1, {"next_id": 1}], [2, {"next_id": 1}]]}));
    put(&mut all, "dialogue/doc.json", json!({"images": [{"id": 1, "shared": 1}]}));
    all
}

#[test]
fn only_the_clashing_number_moves_and_every_module_follows() {
    let shared = session();
    let mut all = file();
    assert!(textures_clash(&shared, &all));
    assert_eq!(renumber(&shared, &mut all), 1);
    assert!(!textures_clash(&shared, &all));
    assert!(all.contains_key("shared/3.png") && !all.contains_key("shared/1.png"));
    let list = get(&all, "shared.json");
    assert_eq!(
        (list["next_id"].as_u64(), list["textures"][0]["id"].as_u64(), list["textures"][1]["id"].as_u64()),
        (Some(3), Some(3), Some(2))
    );
    let model = get(&all, "model/scene.json");
    assert_eq!(
        (model["materials"][0]["id"].as_u64(), model["materials"][0]["tex"].as_u64(), model["materials"][1]["tex"].as_u64()),
        (Some(1), Some(3), Some(2))
    );
    assert!(model["materials"][0]["links"].as_object().unwrap().values().all(|v| v == "3"));
    assert_eq!(model["env"]["links"]["Camera3D.environment"], "1");
    assert!(model["objects"][0]["links"].as_object().unwrap().values().all(|v| v == "2"));
    let rig = get(&all, "rig2d/doc.json");
    assert_eq!(
        (rig["width"].as_u64(), rig["state"]["next_id"].as_u64(), rig["state"]["ext"]["fills"]["0"]["tex"].as_u64()),
        (Some(1), Some(1), Some(3))
    );
    assert_eq!(rig["state"]["ext"]["liquids"]["1"]["look"]["tex"].as_u64(), Some(3));
    assert!(
        all.contains_key("paint/layers/3.json")
            && all.contains_key("paint/layers/3_0.png")
            && all.contains_key("paint/layers/2.json")
            && !all.contains_key("paint/layers/1.json")
    );
    for file in ["refs/3_0.img", "timelapse/3.json", "timelapse/3_0.png"] {
        assert!(all.contains_key(&format!("paint/{file}")), "{file}");
    }
    assert_eq!(
        get(&all, "paint/state.json"),
        serde_json::json!({"cur": 3, "main": 3, "open": [2, 3], "fresh": [3], "board_pos": {"3": [5, 5], "2": [0, 0]}, "guides": {"3": {}}, "refs": {"3": [{}]}, "used": {"3": 7}})
    );
    assert_eq!(get(&all, "paint/anims.json")["animations"], serde_json::json!([{"tex": 3}, {"tex": 2}]));
    assert_eq!(get(&all, "generate/state.json"), serde_json::json!({"linked": 3, "seed": 1}));
    assert_eq!(get(&all, "patterns/state.json"), serde_json::json!({"design": {"linked": 3}, "genr": {"linked": 2, "src": 3}}));
    assert_eq!(get(&all, "nodes/graphs.json"), serde_json::json!({"selected": 3, "graphs": [[3, {"next_id": 1}], [2, {"next_id": 1}]]}));
    assert_eq!(get(&all, "dialogue/doc.json")["images"][0], serde_json::json!({"id": 1, "shared": 3}));
}

#[test]
fn a_deleted_canvas_never_shares_a_number_with_another() {
    let trashed = |id: &str| {
        let mut all = HashMap::new();
        put(&mut all, "shared.json", serde_json::json!({"next_id": 2, "textures": [{"id": 2, "name": "b"}]}));
        all.insert("shared/2.png".into(), picture(30));
        put(&mut all, "paint/state.json", serde_json::json!({"trash": {id: {"name": "gone"}}}));
        all.insert(format!("paint/trash/{id}.png"), picture(9));
        all.insert(format!("paint/layers/{id}.json"), b"{}".to_vec());
        all
    };
    // One the file deleted has the number of one here.
    let mut all = trashed("1");
    assert_eq!(renumber(&session(), &mut all), 1);
    assert!(all.contains_key("paint/trash/3.png") && all.contains_key("paint/layers/3.json") && !all.contains_key("paint/layers/1.json"));
    assert_eq!(get(&all, "paint/state.json")["trash"]["3"]["name"], "gone");
    // One of the file has the number of one deleted here.
    let mut shared = Shared::default();
    shared.put_by.insert(2);
    let mut all = trashed("1");
    assert_eq!(renumber(&shared, &mut all), 1);
    assert_eq!(get(&all, "shared.json")["textures"][0]["id"], 3);
}

#[test]
fn a_file_without_a_clash_is_left_as_it_was() {
    let mut all = file();
    let before = all.clone();
    assert_eq!(renumber(&Shared::default(), &mut all), 0);
    assert_eq!(all, before);
}
