use crate::{project, tabs::Shared};
use serde_json::Value;
use std::collections::HashMap;

type Numbers = HashMap<u32, u32>;

fn json_of(bytes: &[u8]) -> Option<Value> { serde_json::from_slice(bytes).ok() }

fn clashing(shared: &Shared, all: &HashMap<String, Vec<u8>>) -> (Vec<u32>, u32) {
    let Some(list) = all.get("shared.json").and_then(|b| json_of(b)) else { return (vec![], 0) };
    let mut top: u32 = list["next_id"].as_u64().unwrap_or(0) as u32;
    let mut out: Vec<u32> = vec![];
    for entry in list["textures"].as_array().into_iter().flatten() {
        let id = entry["id"].as_u64().unwrap_or(0) as u32;
        top = top.max(id);
        let Some(held) = shared.textures.iter().find(|t| t.id == id) else { continue };
        let differs = all.get(&format!("shared/{id}.png")).and_then(|b| project::decode_rgba(b)).is_some_and(|(w, h, px)| w != held.w || h != held.h || px != *held.rgba);
        if differs { out.push(id); }
    }
    top = top.max(shared.next_id).max(shared.textures.iter().map(|t| t.id).max().unwrap_or(0));
    (out, top)
}

pub fn textures_clash(shared: &Shared, all: &HashMap<String, Vec<u8>>) -> bool { !clashing(shared, all).0.is_empty() }

fn swap(value: &mut Value, numbers: &Numbers) -> bool {
    let Some(new) = value.as_u64().and_then(|old| numbers.get(&(old as u32))) else { return false };
    *value = Value::from(*new);
    true
}

fn swap_at(root: &mut Value, pointer: &str, numbers: &Numbers) -> bool { root.pointer_mut(pointer).is_some_and(|v| swap(v, numbers)) }

fn swap_each(root: &mut Value, list: &str, field: &str, numbers: &Numbers) -> bool {
    let mut changed = false;
    for item in root.pointer_mut(list).and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(value) = item.get_mut(field) { changed |= swap(value, numbers); }
    }
    changed
}

fn swap_named(value: &mut Value, field: &str, numbers: &Numbers) -> bool {
    let mut changed = false;
    match value {
        Value::Object(map) => for (key, inner) in map.iter_mut() { changed |= if key == field && inner.is_number() { swap(inner, numbers) } else { swap_named(inner, field, numbers) }; },
        Value::Array(items) => for inner in items { changed |= swap_named(inner, field, numbers); },
        _ => {}
    }
    changed
}

fn swap_links(holder: &mut Value, numbers: &Numbers) -> bool {
    let Some(links) = holder.get_mut("links").and_then(Value::as_object_mut) else { return false };
    let mut changed = false;
    for (key, value) in links.iter_mut() {
        let is_picture = crate::unity::LINKS.iter().any(|l| matches!(l.kind, crate::unity::LK::Tex) && crate::unity::link_key(l) == *key);
        if !is_picture { continue; }
        let Some(new) = value.as_str().and_then(|v| v.parse::<u32>().ok()).and_then(|old| numbers.get(&old)) else { continue };
        *value = Value::from(new.to_string());
        changed = true;
    }
    changed
}

fn rewrite(all: &mut HashMap<String, Vec<u8>>, name: &str, change: impl FnOnce(&mut Value) -> bool) {
    let Some(mut value) = all.get(name).and_then(|b| json_of(b)) else { return };
    if !change(&mut value) { return; }
    if let Ok(bytes) = serde_json::to_vec(&value) { all.insert(name.to_string(), bytes); }
}

fn scene(root: &mut Value, numbers: &Numbers) -> bool {
    let mut changed = swap_each(root, "/materials", "tex", numbers);
    if let Some(env) = root.get_mut("env") { changed |= swap_links(env, numbers); }
    for list in ["materials", "objects"] {
        for item in root.get_mut(list).and_then(Value::as_array_mut).into_iter().flatten() { changed |= swap_links(item, numbers); }
    }
    changed
}

fn paint_layers(all: &mut HashMap<String, Vec<u8>>, numbers: &Numbers) {
    let mut moved: Vec<(String, String)> = vec![];
    for name in all.keys() {
        let Some(rest) = name.strip_prefix("paint/layers/") else { continue };
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let Some(new) = digits.parse::<u32>().ok().and_then(|old| numbers.get(&old)) else { continue };
        moved.push((name.clone(), format!("paint/layers/{new}{}", &rest[digits.len()..])));
    }
    let taken: Vec<(String, Vec<u8>)> = moved.into_iter().filter_map(|(old, new)| all.remove(&old).map(|bytes| (new, bytes))).collect();
    all.extend(taken);
}

fn modules(all: &mut HashMap<String, Vec<u8>>, numbers: &Numbers) {
    for prefix in ["model", "level", "build"] { rewrite(all, &format!("{prefix}/scene.json"), |v| scene(v, numbers)); }
    rewrite(all, "rig2d/doc.json", |v| {
        let mut changed = false;
        for part in ["/state/ext/fills", "/state/ext/liquids"] { if let Some(found) = v.pointer_mut(part) { changed |= swap_named(found, "tex", numbers); } }
        changed
    });
    paint_layers(all, numbers);
    rewrite(all, "paint/state.json", |v| swap_at(v, "/cur", numbers));
    rewrite(all, "paint/anims.json", |v| swap_each(v, "/animations", "tex", numbers));
    rewrite(all, "generate/state.json", |v| swap_at(v, "/linked", numbers));
    rewrite(all, "patterns/state.json", |v| ["/design/linked", "/genr/linked", "/genr/src"].iter().fold(false, |changed, p| swap_at(v, p, numbers) | changed));
    rewrite(all, "nodes/graphs.json", |v| {
        let mut changed = swap_at(v, "/selected", numbers);
        for pair in v.pointer_mut("/graphs").and_then(Value::as_array_mut).into_iter().flatten() { if let Some(id) = pair.get_mut(0) { changed |= swap(id, numbers); } }
        changed
    });
    rewrite(all, "dialogue/doc.json", |v| swap_each(v, "/images", "shared", numbers));
}

pub fn renumber(shared: &Shared, all: &mut HashMap<String, Vec<u8>>) -> usize {
    let (old, mut top) = clashing(shared, all);
    if old.is_empty() { return 0; }
    let numbers: Numbers = old.iter().map(|id| { top += 1; (*id, top) }).collect();
    let pictures: Vec<(u32, Vec<u8>)> = numbers.iter().filter_map(|(old, new)| all.remove(&format!("shared/{old}.png")).map(|b| (*new, b))).collect();
    for (new, bytes) in pictures { all.insert(format!("shared/{new}.png"), bytes); }
    rewrite(all, "shared.json", |v| {
        swap_each(v, "/textures", "id", &numbers);
        v["next_id"] = Value::from(top);
        true
    });
    modules(all, &numbers);
    numbers.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(pixel: u8) -> Vec<u8> { project::png(2, 2, &[pixel; 16], image::ExtendedColorType::Rgba8).unwrap() }
    fn put(all: &mut HashMap<String, Vec<u8>>, name: &str, value: Value) { all.insert(name.into(), serde_json::to_vec(&value).unwrap()); }
    fn get(all: &HashMap<String, Vec<u8>>, name: &str) -> Value { json_of(&all[name]).unwrap() }

    fn session() -> Shared { let mut shared = Shared::default(); shared.add_texture("held", 2, 2, vec![10; 16]); shared.add_texture("same", 2, 2, vec![30; 16]); shared }

    fn file() -> HashMap<String, Vec<u8>> {
        use serde_json::json;
        let mut all = HashMap::new();
        put(&mut all, "shared.json", json!({"next_id": 2, "textures": [{"id": 1, "name": "a"}, {"id": 2, "name": "b"}]}));
        all.insert("shared/1.png".into(), picture(200));
        all.insert("shared/2.png".into(), picture(30));
        let sky = crate::unity::LINKS.iter().find(|l| matches!(l.kind, crate::unity::LK::Tex)).map(crate::unity::link_key).unwrap();
        put(&mut all, "model/scene.json", json!({"materials": [{"id": 1, "tex": 1, "links": {sky.clone(): "1"}}, {"id": 2, "tex": 2}], "env": {"links": {sky.clone(): "1", "Camera3D.environment": "1"}}, "objects": [{"id": 1, "links": {sky: "2"}}]}));
        put(&mut all, "rig2d/doc.json", json!({"width": 1, "state": {"next_id": 1, "ext": {"fills": {"0": {"tex": 1}}, "liquids": {"1": {"look": {"tex": 1}}, "2": {"look": {"tex": null}}}}}}));
        all.insert("paint/layers/1.json".into(), b"{}".to_vec());
        all.insert("paint/layers/1_0.png".into(), picture(1));
        all.insert("paint/layers/2.json".into(), b"{}".to_vec());
        put(&mut all, "paint/state.json", json!({"cur": 1}));
        put(&mut all, "paint/anims.json", json!({"animations": [{"tex": 1}, {"tex": 2}]}));
        put(&mut all, "generate/state.json", json!({"linked": 1, "seed": 1}));
        put(&mut all, "patterns/state.json", json!({"design": {"linked": 1}, "genr": {"linked": 2, "src": 1}}));
        put(&mut all, "nodes/graphs.json", json!({"selected": 1, "graphs": [[1, {"next_id": 1}], [2, {"next_id": 1}]]}));
        put(&mut all, "dialogue/doc.json", json!({"images": [{"id": 1, "shared": 1}]}));
        all
    }

    #[test] fn only_the_clashing_number_moves_and_every_module_follows() {
        let shared = session();
        let mut all = file();
        assert!(textures_clash(&shared, &all));
        assert_eq!(renumber(&shared, &mut all), 1);
        assert!(!textures_clash(&shared, &all));
        assert!(all.contains_key("shared/3.png") && !all.contains_key("shared/1.png"));
        let list = get(&all, "shared.json");
        assert_eq!((list["next_id"].as_u64(), list["textures"][0]["id"].as_u64(), list["textures"][1]["id"].as_u64()), (Some(3), Some(3), Some(2)));
        let model = get(&all, "model/scene.json");
        assert_eq!((model["materials"][0]["id"].as_u64(), model["materials"][0]["tex"].as_u64(), model["materials"][1]["tex"].as_u64()), (Some(1), Some(3), Some(2)));
        assert!(model["materials"][0]["links"].as_object().unwrap().values().all(|v| v == "3"));
        assert_eq!(model["env"]["links"]["Camera3D.environment"], "1");
        assert!(model["objects"][0]["links"].as_object().unwrap().values().all(|v| v == "2"));
        let rig = get(&all, "rig2d/doc.json");
        assert_eq!((rig["width"].as_u64(), rig["state"]["next_id"].as_u64(), rig["state"]["ext"]["fills"]["0"]["tex"].as_u64()), (Some(1), Some(1), Some(3)));
        assert_eq!(rig["state"]["ext"]["liquids"]["1"]["look"]["tex"].as_u64(), Some(3));
        assert!(all.contains_key("paint/layers/3.json") && all.contains_key("paint/layers/3_0.png") && all.contains_key("paint/layers/2.json") && !all.contains_key("paint/layers/1.json"));
        assert_eq!(get(&all, "paint/state.json")["cur"], 3);
        assert_eq!(get(&all, "paint/anims.json")["animations"], serde_json::json!([{"tex": 3}, {"tex": 2}]));
        assert_eq!(get(&all, "generate/state.json"), serde_json::json!({"linked": 3, "seed": 1}));
        assert_eq!(get(&all, "patterns/state.json"), serde_json::json!({"design": {"linked": 3}, "genr": {"linked": 2, "src": 3}}));
        assert_eq!(get(&all, "nodes/graphs.json"), serde_json::json!({"selected": 3, "graphs": [[3, {"next_id": 1}], [2, {"next_id": 1}]]}));
        assert_eq!(get(&all, "dialogue/doc.json")["images"][0], serde_json::json!({"id": 1, "shared": 3}));
    }

    #[test] fn a_file_without_a_clash_is_left_as_it_was() {
        let mut all = file();
        let before = all.clone();
        assert_eq!(renumber(&Shared::default(), &mut all), 0);
        assert_eq!(all, before);
    }
}
