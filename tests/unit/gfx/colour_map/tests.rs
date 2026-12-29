use super::*;

#[test]
fn tone_weights_add_up_to_one() {
    for l in [0.0, 0.2, 0.5, 0.8, 1.0] {
        let w = tone_weights(l);
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    }
    assert_eq!(tone_weights(0.0), [1.0, 0.0, 0.0]);
    assert_eq!(tone_weights(1.0), [0.0, 0.0, 1.0]);
}

#[test]
fn hue_turns_and_colorize_gives_one_hue() {
    let turn = Map::Hue { hue: 120.0, sat: 0.0, bri: 0.0, con: 0.0, colorize: false };
    assert_eq!(turn.at([255, 0, 0]), [0, 255, 0]);
    assert_eq!(turn.at([90, 90, 90]), [90, 90, 90], "grey has no hue to turn");
    let blue = Map::Hue { hue: 240.0, sat: 100.0, bri: 0.0, con: 0.0, colorize: true };
    assert_eq!(blue.at([128, 128, 128])[0..2], [1, 1], "a middle grey turns blue");
}

#[test]
fn the_table_holds_what_the_map_does() {
    let map = Map::channels(|k, v| if k == 0 { 255 - v } else { v });
    let t = map.table();
    assert_eq!(t.len(), 256 * 4);
    assert_eq!([t[40], t[41], t[42], t[43]], [245, 10, 10, 255]);
    let mut px = vec![10, 20, 30, 77];
    map.run(&mut px);
    assert_eq!(px, [245, 20, 30, 77], "alpha stays");
}

#[test]
fn colour_by_hue_changes_one_hue_and_leaves_greys() {
    let mut six = [[0.0; 3]; 6];
    assert_eq!(Map::by_hue(&six).at([200, 40, 90]), [200, 40, 90], "nothing set changes nothing");
    six[0] = [100.0, 0.0, 0.0];
    let map = Map::by_hue(&six);
    let [r, g, b] = map.at([255, 0, 0]);
    assert!(r > 250 && g > 240 && b < 5, "red turns to yellow: {r} {g} {b}");
    assert_eq!([map.at([0, 0, 255]), map.at([90, 90, 90])], [[0, 0, 255], [90, 90, 90]]);
    six[0] = [0.0, -100.0, 0.0];
    let [r, g, b] = Map::by_hue(&six).at([255, 0, 0]);
    assert!(r.abs_diff(g) < 4 && g == b, "the reds lose their colour: {r} {g} {b}");
}
