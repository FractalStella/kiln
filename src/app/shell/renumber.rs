use crate::modules::Shared;
use serde_json::Value;
use std::collections::HashMap;

type Numbers = HashMap<u32, u32>;

fn json_of(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice(bytes).ok()
}

fn clashing(shared: &Shared, all: &HashMap<String, Vec<u8>>) -> (Vec<u32>, u32) {
    let Some(list) = all.get("shared.json").and_then(|b| json_of(b)) else { return (vec![], 0) };
    let mut top: u32 = list["next_id"].as_u64().unwrap_or(0) as u32;
    let mut out: Vec<u32> = vec![];
    for entry in list["textures"].as_array().into_iter().flatten() {
        let id = entry["id"].as_u64().unwrap_or(0) as u32;
        top = top.max(id);
        let Some(held) = shared.textures.iter().find(|t| t.id == id) else {
            if shared.put_by.contains(&id) {
                out.push(id);
            }
            continue;
        };
        let differs = all
            .get(&format!("shared/{id}.png"))
            .and_then(|b| crate::imgfmt::decode_rgba(b))
            .is_some_and(|(w, h, px)| w != held.w || h != held.h || px != *held.rgba);
        if differs {
            out.push(id);
        }
    }
    // Paint's deleted canvases have a number too, though they are no textures of the file.
    let state = all.get("paint/state.json").and_then(|b| json_of(b));
    let deleted = state.as_ref().and_then(|s| s["trash"].as_object()).into_iter().flat_map(|t| t.keys());
    for id in deleted.filter_map(|key| key.parse::<u32>().ok()) {
        top = top.max(id);
        if shared.put_by.contains(&id) || shared.textures.iter().any(|t| t.id == id) {
            out.push(id);
        }
    }
    top = top
        .max(shared.put_by.last().copied().unwrap_or(0))
        .max(shared.next_id)
        .max(shared.textures.iter().map(|t| t.id).max().unwrap_or(0));
    (out, top)
}

// Shared textures are numbered from 1 per session, so two files can use the same numbers. A module that starts saving a texture number must be added to this file, or opening a clashing file breaks that reference, and to `modules::USES_TEXTURES`.
pub fn textures_clash(shared: &Shared, all: &HashMap<String, Vec<u8>>) -> bool {
    !clashing(shared, all).0.is_empty()
}

fn swap(value: &mut Value, numbers: &Numbers) -> bool {
    let Some(new) = value.as_u64().and_then(|old| numbers.get(&(old as u32))) else { return false };
    *value = Value::from(*new);
    true
}

fn swap_at(root: &mut Value, pointer: &str, numbers: &Numbers) -> bool {
    root.pointer_mut(pointer).is_some_and(|v| swap(v, numbers))
}

fn swap_each(root: &mut Value, list: &str, field: &str, numbers: &Numbers) -> bool {
    let mut changed = false;
    for item in root.pointer_mut(list).and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(value) = item.get_mut(field) {
            changed |= swap(value, numbers);
        }
    }
    changed
}

fn swap_named(value: &mut Value, field: &str, numbers: &Numbers) -> bool {
    let mut changed = false;
    match value {
        Value::Object(map) => {
            for (key, inner) in map.iter_mut() {
                changed |= if key == field && inner.is_number() { swap(inner, numbers) } else { swap_named(inner, field, numbers) };
            }
        }
        Value::Array(items) => {
            for inner in items {
                changed |= swap_named(inner, field, numbers);
            }
        }
        _ => {}
    }
    changed
}

/// The numbers that name the entries of an object.
fn swap_keys(by_number: &mut Value, numbers: &Numbers) -> bool {
    let Some(map) = by_number.as_object_mut() else { return false };
    let new = |key: &String| key.parse::<u32>().ok().and_then(|old| numbers.get(&old)).map(u32::to_string);
    if !map.keys().any(|key| new(key).is_some()) {
        return false;
    }
    *map = std::mem::take(map).into_iter().map(|(key, value)| (new(&key).unwrap_or(key), value)).collect();
    true
}

fn swap_links(holder: &mut Value, numbers: &Numbers) -> bool {
    let Some(links) = holder.get_mut("links").and_then(Value::as_object_mut) else { return false };
    let mut changed = false;
    for (key, value) in links.iter_mut() {
        let is_picture = crate::godot_props::LINKS
            .iter()
            .any(|l| matches!(l.kind, crate::godot_props::LK::Tex) && crate::godot_props::link_key(l) == *key);
        if !is_picture {
            continue;
        }
        let Some(new) = value.as_str().and_then(|v| v.parse::<u32>().ok()).and_then(|old| numbers.get(&old)) else { continue };
        *value = Value::from(new.to_string());
        changed = true;
    }
    changed
}

fn rewrite(all: &mut HashMap<String, Vec<u8>>, name: &str, change: impl FnOnce(&mut Value) -> bool) {
    let Some(mut value) = all.get(name).and_then(|b| json_of(b)) else { return };
    if !change(&mut value) {
        return;
    }
    if let Ok(bytes) = serde_json::to_vec(&value) {
        all.insert(name.to_string(), bytes);
    }
}

fn scene(root: &mut Value, numbers: &Numbers) -> bool {
    let mut changed = swap_each(root, "/materials", "tex", numbers);
    if let Some(env) = root.get_mut("env") {
        changed |= swap_links(env, numbers);
    }
    for list in ["materials", "objects"] {
        for item in root.get_mut(list).and_then(Value::as_array_mut).into_iter().flatten() {
            changed |= swap_links(item, numbers);
        }
    }
    changed
}

/// The files that Paint keeps by canvas: layers, reference pictures and recordings.
fn paint_files(all: &mut HashMap<String, Vec<u8>>, numbers: &Numbers) {
    let mut moved: Vec<(String, String)> = vec![];
    for name in all.keys() {
        for folder in ["paint/layers/", "paint/refs/", "paint/timelapse/", "paint/trash/"] {
            let Some(rest) = name.strip_prefix(folder) else { continue };
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            let Some(new) = digits.parse::<u32>().ok().and_then(|old| numbers.get(&old)) else { continue };
            moved.push((name.clone(), format!("{folder}{new}{}", &rest[digits.len()..])));
        }
    }
    let taken: Vec<(String, Vec<u8>)> = moved.into_iter().filter_map(|(old, new)| all.remove(&old).map(|bytes| (new, bytes))).collect();
    all.extend(taken);
}

fn modules(all: &mut HashMap<String, Vec<u8>>, numbers: &Numbers) {
    for prefix in ["model", "level", "build"] {
        rewrite(all, &format!("{prefix}/scene.json"), |v| scene(v, numbers));
    }
    rewrite(all, "rig2d/doc.json", |v| {
        let mut changed = false;
        for part in ["/state/ext/fills", "/state/ext/liquids"] {
            if let Some(found) = v.pointer_mut(part) {
                changed |= swap_named(found, "tex", numbers);
            }
        }
        changed
    });
    paint_files(all, numbers);
    rewrite(all, "paint/state.json", |v| {
        let mut changed = swap_at(v, "/cur", numbers) | swap_at(v, "/main", numbers);
        for list in ["/open", "/fresh"] {
            for id in v.pointer_mut(list).and_then(Value::as_array_mut).into_iter().flatten() {
                changed |= swap(id, numbers);
            }
        }
        // What lies by canvas: places on the board, references, guides and rulers.
        for part in ["board_pos", "refs", "guides", "assist", "was_at", "used", "trash"] {
            changed |= v.get_mut(part).is_some_and(|by| swap_keys(by, numbers));
        }
        changed
    });
    rewrite(all, "paint/anims.json", |v| swap_each(v, "/animations", "tex", numbers));
    rewrite(all, "generate/state.json", |v| swap_at(v, "/linked", numbers));
    rewrite(all, "patterns/state.json", |v| {
        ["/design/linked", "/genr/linked", "/genr/src"].iter().fold(false, |changed, p| swap_at(v, p, numbers) | changed)
    });
    rewrite(all, "nodes/graphs.json", |v| {
        let mut changed = swap_at(v, "/selected", numbers);
        for pair in v.pointer_mut("/graphs").and_then(Value::as_array_mut).into_iter().flatten() {
            if let Some(id) = pair.get_mut(0) {
                changed |= swap(id, numbers);
            }
        }
        changed
    });
    rewrite(all, "dialogue/doc.json", |v| swap_each(v, "/images", "shared", numbers));
}

pub fn renumber(shared: &Shared, all: &mut HashMap<String, Vec<u8>>) -> usize {
    let (old, mut top) = clashing(shared, all);
    if old.is_empty() {
        return 0;
    }
    let numbers: Numbers = old
        .iter()
        .map(|id| {
            top += 1;
            (*id, top)
        })
        .collect();
    let pictures: Vec<(u32, Vec<u8>)> =
        numbers.iter().filter_map(|(old, new)| all.remove(&format!("shared/{old}.png")).map(|b| (*new, b))).collect();
    for (new, bytes) in pictures {
        all.insert(format!("shared/{new}.png"), bytes);
    }
    rewrite(all, "shared.json", |v| {
        swap_each(v, "/textures", "id", &numbers);
        v["next_id"] = Value::from(top);
        true
    });
    modules(all, &numbers);
    numbers.len()
}

#[cfg(test)]
#[path = "../../../tests/unit/app/shell/renumber/tests.rs"]
mod tests;
