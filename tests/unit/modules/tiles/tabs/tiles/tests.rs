use super::*;
#[test]
fn adding_and_moving_layers_can_be_undone() {
    let mut t = Tiles::fresh();
    let names = |t: &Tiles| t.map.layers.iter().map(|l| l.name.clone()).collect::<Vec<_>>();
    let first = names(&t);
    t.run("layer");
    let added = names(&t);
    t.run("down");
    let moved = names(&t);
    assert!(first != added && added != moved);
    t.run("up");
    assert_eq!(names(&t), added);
    t.run("undo");
    assert_eq!(names(&t), moved);
    t.run("undo");
    assert_eq!(names(&t), added);
    t.run("undo");
    assert_eq!(names(&t), first);
    assert_eq!(t.layer, first.len() - 1);
    t.run("redo");
    t.run("redo");
    assert_eq!(names(&t), moved);
}
#[test]
fn painting_filling_and_godot_data() {
    let mut m = Map {
        w: 4,
        h: 3,
        sets: vec![Tileset { name: "t".into(), w: 32, h: 16, tile: 16, solid: vec![1], ..Tileset::default() }],
        layers: vec![Layer { cells: vec![-1; 12], ..Layer::default() }],
        palette: vec![],
    };
    assert_eq!((m.sets[0].cols(), m.sets[0].rows(), m.sets[0].src(1)), (2, 1, (16, 0)));
    m.set(0, 1, 1, 1);
    m.fill(0, 0, 0, &Stamp { w: 1, h: 1, tiles: vec![0] });
    assert_eq!(m.layers[0].cells.iter().filter(|c| **c == 0).count(), 11);
    assert_eq!(m.get(0, 1, 1), Some(1));
    let st = Stamp { w: 2, h: 1, tiles: vec![0, 1] };
    assert_eq!((Map::stamp_at(&st, 0, 0, 0, 0), Map::stamp_at(&st, 0, 0, 3, 2)), (0, 1));
    let b = m.godot_cells(0);
    assert_eq!(b.len(), 2 + 12 * 12);
    assert_eq!(&b[2..14], &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let ts = m.godot_tileset("map");
    assert!(
        ts.contains("1:0/0/physics_layer_0/polygon_0/points")
            && !ts.contains("0:0/0/physics")
            && ts.contains("sources/0 = SubResource(\"atlas_0\")")
    );
    assert!(m.godot_scene("map").contains("type=\"TileMapLayer\""));
    m.resize(2, 2);
    assert_eq!(m.layers[0].cells.len(), 4);
    assert_eq!(m.get(0, 1, 1), Some(1));
}
#[test]
fn templates_and_tile_drawing() {
    assert_eq!(blob_masks().len(), 47);
    assert_eq!(template_inside(2, 0, 0.5, 0.5), Some(true));
    assert_eq!(template_inside(2, 0, 0.5, 0.1), Some(false));
    assert_eq!(template_inside(1, 3, 0.9, 0.1), Some(true));
    assert_eq!(template_inside(1, 3, 0.1, 0.9), Some(false));
    assert_eq!(peering(2, 46).map(|b| b.len()), Some(8));
    assert_eq!(peering(1, 15).map(|b| b.len()), Some(4));
    let mut t = Tiles::fresh();
    t.color = [9, 9, 9, 255];
    t.create_set(&NewSet { name: "g".into(), tile: 8, cols: 0, rows: 0, template: 2, block: true });
    assert_eq!((t.map.sets[0].w, t.map.sets[0].h, t.mode == Mode::Draw), (64, 48, true));
    assert_eq!(t.px_get(0, 4, 4), [9, 9, 9, 255]);
    assert_eq!(t.px_get(0, 4, 0), [0; 4]);
    assert!(
        t.map.godot_tileset("m").contains("terrain_set_0/mode = 0")
            && t.map.godot_tileset("m").contains("terrains_peering_bit/top_side = 0")
    );
    t.edit = 1;
    t.view = View::Tile;
    t.same = true;
    t.color = [200, 0, 0, 255];
    t.pen = Pen::Pencil;
    t.pen_press((1, 1), false);
    t.pen_release();
    assert_eq!(t.px_get(0, 8 + 1, 1), [200, 0, 0, 255]);
    t.run("undo");
    assert_eq!(t.px_get(0, 9, 1)[0], 0);
    t.run("redo");
    assert_eq!(t.px_get(0, 9, 1)[0], 200);
    t.map.set(0, 2, 0, 5);
    t.view = View::OnMap;
    t.pen_press((2 * 8 + 3, 2), false);
    t.pen_release();
    assert_eq!(t.px_get(0, 5 * 8 + 3, 2), [200, 0, 0, 255]);
    t.grow(0, 1, 0);
    assert_eq!(t.map.sets[0].cols(), 9);
    assert_eq!(t.map.get(0, 2, 0), Some(5));
    t.map.set(0, 3, 0, 8);
    t.grow(0, 1, 1);
    assert_eq!(t.map.get(0, 3, 0), Some(8));
    t.map.set(0, 4, 0, 10);
    t.grow(0, 1, 0);
    assert_eq!(t.map.get(0, 4, 0), Some(11));
}
