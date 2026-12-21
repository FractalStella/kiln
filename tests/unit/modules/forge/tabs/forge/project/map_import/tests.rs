use super::*;

#[test]
fn a_tiled_map_becomes_tile_layers_and_kiln_nodes() {
    let d = std::env::temp_dir().join(format!("kiln-tmj-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("art")).unwrap();
    let d = std::fs::canonicalize(&d).unwrap();
    image::RgbaImage::new(32, 16).save(d.join("art/tiles.png")).unwrap();
    let map = serde_json::json!({
        "width": 2, "height": 2, "tilewidth": 16, "tileheight": 16,
        "tilesets": [{"firstgid": 1, "image": "art/tiles.png", "columns": 2, "tilecount": 2, "tilewidth": 16, "tileheight": 16}],
        "layers": [
            {"type": "tilelayer", "name": "Ground", "data": [1, 2, 0, 1]},
            {"type": "objectgroup", "name": "Things", "objects": [
                {"name": "start", "type": "spawn", "x": 0, "y": 0, "width": 0, "height": 0},
                {"name": "door", "type": "warp", "x": 16, "y": 0, "width": 16, "height": 16, "properties": [{"name": "target_scene", "value": "res://maps/b.tscn"}]}
            ]}
        ]
    });
    std::fs::write(d.join("town.tmj"), map.to_string()).unwrap();
    let target = default_target(&d, &d.join("town.tmj"));
    assert_eq!(import_tiled(&d, &d.join("town.tmj"), &target).unwrap(), 5);
    let scene = std::fs::read_to_string(&target).unwrap();
    assert!(scene.contains("type=\"TileMapLayer\"") && scene.contains("res://art/tiles.png"));
    assert!(scene.contains("spawn_name = \"start\"") && scene.contains("target_scene = \"res://maps/b.tscn\""));
    assert!(scene.contains("res://addons/kiln_maps/warp.gd"));
    assert_eq!(cell_bytes(&[(1, 0, 0, 1, 0)]).len(), 14);
    let _ = std::fs::remove_dir_all(&d);
}
