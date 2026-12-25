use anyhow::Context as _;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn res(project: &Path, p: &Path) -> String {
    format!("res://{}", p.strip_prefix(project).unwrap_or(p).to_string_lossy().replace('\\', "/"))
}

fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Godot's TileMapLayer tile_map_data: a format number, then 12 bytes per cell (x, y, source, atlas x, atlas y, alternative).
pub(super) fn cell_bytes(cells: &[(i16, i16, u16, u16, u16)]) -> Vec<u8> {
    let mut out = vec![0u8, 0u8];
    for (x, y, source, ax, ay) in cells {
        for v in [*x as u16, *y as u16, *source, *ax, *ay, 0u16] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

fn prop(object: &Value, name: &str) -> Option<String> {
    object["properties"].as_array()?.iter().find(|p| p["name"] == name).map(|p| match &p["value"] {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    })
}

/// Turns a Tiled map (.tmj JSON, CSV-encoded tile layers) into a Godot scene: one TileMapLayer per tile layer, the
/// tilesets as atlas sources, and objects as Kiln nodes: type/class spawn, warp, event (others become markers).
pub(super) fn import_tiled(project: &Path, map_file: &Path, out_file: &Path) -> anyhow::Result<usize> {
    let text = std::fs::read_to_string(map_file)?;
    let map: Value = serde_json::from_str(&text).map_err(|e| anyhow::anyhow!("Not a Tiled JSON map: {e}"))?;
    let (tw, th) = (map["tilewidth"].as_u64().unwrap_or(16), map["tileheight"].as_u64().unwrap_or(16));
    let base = map_file.parent().unwrap_or(Path::new("."));
    let mut ext = vec![];
    let mut sub = vec![];
    let mut sources: Vec<(u64, u64, u64)> = vec![];
    for (i, ts) in map["tilesets"].as_array().into_iter().flatten().enumerate() {
        if ts["source"].is_string() {
            return Err(anyhow::anyhow!(
                "External tilesets (.tsx) are not read: embed the tileset in the map (Tiled: Map > Embed Tilesets)"
            ));
        }
        let image = base.join(ts["image"].as_str().context("A tileset has no image")?);
        let image = std::fs::canonicalize(&image).unwrap_or(image);
        if !image.starts_with(project) {
            return Err(anyhow::anyhow!("{} is outside the project: copy it into the project first", image.display()));
        }
        let first = ts["firstgid"].as_u64().unwrap_or(1);
        let columns = ts["columns"].as_u64().unwrap_or(1).max(1);
        let count = ts["tilecount"].as_u64().unwrap_or(columns);
        ext.push(format!("[ext_resource type=\"Texture2D\" path={} id=\"tex{i}\"]", q(&res(project, &image))));
        let mut tiles = String::new();
        for t in 0..count {
            tiles.push_str(&format!("{}:{}/0 = 0\n", t % columns, t / columns));
        }
        sub.push(format!(
            "[sub_resource type=\"TileSetAtlasSource\" id=\"src{i}\"]\ntexture = ExtResource(\"tex{i}\")\ntexture_region_size = Vector2i({}, {})\n{tiles}",
            ts["tilewidth"].as_u64().unwrap_or(tw),
            ts["tileheight"].as_u64().unwrap_or(th)
        ));
        sources.push((first, columns, i as u64));
    }
    let mut set = format!("[sub_resource type=\"TileSet\" id=\"tileset\"]\ntile_size = Vector2i({tw}, {th})\n");
    for (i, _) in sources.iter().enumerate() {
        set.push_str(&format!("sources/{i} = SubResource(\"src{i}\")\n"));
    }
    sub.push(set);
    let scene_name = out_file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Map".into());
    let mut nodes = format!("[node name={} type=\"Node2D\"]\ny_sort_enabled = true\n", q(&scene_name));
    let mut placed = 0;
    let width = map["width"].as_i64().unwrap_or(0);
    let kit = |name: &str| crate::project::packages::file_res(&format!("{name}.gd")).map_or_else(String::new, |(_, res)| res);
    let mut scripts: Vec<&str> = vec![];
    for layer in map["layers"].as_array().into_iter().flatten() {
        let name = layer["name"].as_str().unwrap_or("Layer");
        match layer["type"].as_str().unwrap_or("") {
            "tilelayer" => {
                let data = layer["data"]
                    .as_array()
                    .context("Tile layers must use CSV encoding (Tiled: Map Properties > Tile Layer Format: CSV)")?;
                let mut cells = vec![];
                for (i, gid) in data.iter().enumerate() {
                    let gid = gid.as_u64().unwrap_or(0) & 0x0FFF_FFFF;
                    if gid == 0 {
                        continue;
                    }
                    let Some((first, columns, source)) = sources.iter().rev().find(|s| s.0 <= gid).copied() else { continue };
                    let local = gid - first;
                    cells.push((
                        (i as i64 % width) as i16,
                        (i as i64 / width) as i16,
                        source as u16,
                        (local % columns) as u16,
                        (local / columns) as u16,
                    ));
                }
                placed += cells.len();
                let bytes: Vec<String> = cell_bytes(&cells).iter().map(|b| b.to_string()).collect();
                nodes.push_str(&format!(
                    "\n[node name={} type=\"TileMapLayer\" parent=\".\"]\ntile_map_data = PackedByteArray({})\ntile_set = SubResource(\"tileset\")\n",
                    q(name),
                    bytes.join(", ")
                ));
            }
            "objectgroup" => {
                for o in layer["objects"].as_array().into_iter().flatten() {
                    let kind = o["type"].as_str().or_else(|| o["class"].as_str()).unwrap_or("").to_lowercase();
                    let label = o["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(&kind).to_string();
                    let (w, h) = (o["width"].as_f64().unwrap_or(0.0), o["height"].as_f64().unwrap_or(0.0));
                    let (x, y) = (o["x"].as_f64().unwrap_or(0.0) + w / 2.0, o["y"].as_f64().unwrap_or(0.0) + h / 2.0);
                    let at = format!("position = Vector2({x}, {y})\n");
                    let node_name = q(&if label.is_empty() { "Object".to_string() } else { label.clone() });
                    match kind.as_str() {
                        "spawn" => {
                            scripts.push("spawn");
                            nodes.push_str(&format!("\n[node name={node_name} type=\"Marker2D\" parent=\".\"]\n{at}script = ExtResource(\"spawn\")\nspawn_name = {}\n", q(&prop(o, "spawn_name").unwrap_or(label.clone()))));
                            if let Some(f) = prop(o, "facing") {
                                nodes.push_str(&format!("facing = {}\n", q(&f)));
                            }
                        }
                        "warp" | "event" => {
                            scripts.push(if kind == "warp" { "warp" } else { "event_node" });
                            let script = if kind == "warp" { "warp" } else { "event_node" };
                            nodes.push_str(&format!(
                                "\n[node name={node_name} type=\"Area2D\" parent=\".\"]\n{at}script = ExtResource(\"{script}\")\n"
                            ));
                            if kind == "warp" {
                                nodes.push_str(&format!(
                                    "target_scene = {}\ntarget_spawn = {}\n",
                                    q(&prop(o, "target_scene").unwrap_or_default()),
                                    q(&prop(o, "target_spawn").unwrap_or_else(|| "start".into()))
                                ));
                            } else {
                                nodes.push_str(&format!("event_file = {}\n", q(&prop(o, "event_file").unwrap_or_default())));
                            }
                            let shape_id = format!("shape{placed}_{}", nodes.len());
                            sub.push(format!(
                                "[sub_resource type=\"RectangleShape2D\" id=\"{shape_id}\"]\nsize = Vector2({}, {})\n",
                                w.max(tw as f64),
                                h.max(th as f64)
                            ));
                            nodes.push_str(&format!(
                                "\n[node name=\"Shape\" type=\"CollisionShape2D\" parent={}]\nshape = SubResource(\"{shape_id}\")\n",
                                q(&label)
                            ));
                        }
                        _ => nodes.push_str(&format!("\n[node name={node_name} type=\"Marker2D\" parent=\".\"]\n{at}")),
                    }
                    placed += 1;
                }
            }
            _ => {}
        }
    }
    scripts.sort();
    scripts.dedup();
    for s in &scripts {
        ext.push(format!("[ext_resource type=\"Script\" path={} id=\"{s}\"]", q(&kit(s))));
    }
    let doc = format!("[gd_scene format=3]\n\n{}\n\n{}\n{}", ext.join("\n"), sub.join("\n"), nodes);
    if let Some(parent) = out_file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    crate::util::files::save_file(out_file, doc)?;
    Ok(placed)
}

pub(super) fn default_target(project: &Path, map_file: &Path) -> PathBuf {
    project
        .join("maps")
        .join(format!("{}.tscn", map_file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "map".into())))
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/project/map_import/tests.rs"]
mod tests;
