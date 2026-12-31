use super::*;

const SIZE: i32 = 80;

/// A background, an empty layer and "Top", the current one; both ends have a colour.
fn painting() -> Painting {
    let fill = |c: [u8; 4]| c.repeat((SIZE * SIZE) as usize);
    let (mut stack, mut live) = Stack::with_background(SIZE, SIZE, fill([10, 20, 30, 255]));
    stack.add(&mut live, Some(fill([200, 0, 0, 255])), Some("Top".into()));
    stack.track(true);
    Painting::new(stack, live)
}

fn rough(p: &mut Painting) -> [u8; 4] {
    let mut out = vec![0; (SIZE * SIZE * 4) as usize];
    p.compose_map(Map::Rough, &mut out, Rect::new(0, 0, SIZE, SIZE));
    [out[0], out[1], out[2], out[3]]
}

fn stroke(p: &mut Painting, colour: Option<[u8; 4]>, grey: Option<u8>) {
    p.live.begin();
    if let Some(c) = colour {
        p.live.put(0, 0, c);
    }
    if let Some(g) = grey {
        p.open(Map::Rough).put(0, 0, [g, g, g, 255]);
    }
    p.end_stroke();
}

#[test]
fn a_map_is_mixed_by_the_layers_settings_and_gives_everything_back() {
    let mut p = painting();
    assert_eq!(rough(&mut p), [0; 4], "nobody painted it");
    stroke(&mut p, None, Some(200));
    assert_eq!(rough(&mut p), [200, 200, 200, 255]);
    let k = p.stack.active;
    p.stack.switch(&mut p.live, 0);
    assert_eq!(rough(&mut p), [200, 200, 200, 255], "whichever layer is the current one");
    assert_eq!(p.live.get(0, 0), [10, 20, 30, 255]);
    p.stack.list[k].opacity = 0.5;
    assert!((127..=128).contains(&rough(&mut p)[3]));
    p.stack.list[k].shown = false;
    assert_eq!(rough(&mut p), [0; 4]);
    assert!(!p.stack.list[k].shown && p.stack.list[0].shown);
    p.stack.list[k].shown = true;
    p.stack.switch(&mut p.live, k);
    assert_eq!(p.live.get(0, 0), [200, 0, 0, 255]);
    assert!(p.has(Map::Rough) && !p.has(Map::Metal));
}

#[test]
fn one_undo_takes_a_stroke_off_every_map() {
    let mut p = painting();
    stroke(&mut p, Some([0, 255, 0, 255]), Some(90));
    stroke(&mut p, None, Some(30));
    stroke(&mut p, Some([0, 0, 255, 255]), None);
    let now = |p: &mut Painting| (p.live.get(0, 0)[..3].to_vec(), rough(p));
    let (g, z) = (|v: u8| [v, v, v, 255], [0; 4]);
    assert_eq!(now(&mut p), (vec![0, 0, 255], g(30)));
    for want in [(vec![0, 255, 0], g(30)), (vec![0, 255, 0], g(90)), (vec![200, 0, 0], z)] {
        assert!(p.undo());
        assert_eq!(now(&mut p), want);
    }
    for want in [(vec![0, 255, 0], g(90)), (vec![0, 255, 0], g(30)), (vec![0, 0, 255], g(30))] {
        assert!(p.redo());
        assert_eq!(now(&mut p), want);
    }
}

#[test]
fn the_history_says_what_was_painted() {
    let last = |p: &Painting| p.stack.steps().0.last().map(|r| (r.glyph, r.text.clone())).unwrap();
    let mut p = painting();
    stroke(&mut p, Some([0, 255, 0, 255]), Some(90));
    assert_eq!(last(&p), ("brush", "Paint on Top".to_string()));
    stroke(&mut p, None, Some(30));
    assert_eq!(last(&p), ("brush", "Paint rough".to_string()));
}

#[test]
fn a_dropped_stroke_leaves_no_trace() {
    let mut p = painting();
    p.live.begin();
    p.live.put(0, 0, [1, 2, 3, 255]);
    p.open(Map::Rough).put(0, 0, [9, 9, 9, 255]);
    p.cancel_stroke();
    p.end_stroke();
    assert_eq!((p.live.get(0, 0), rough(&mut p)), ([200, 0, 0, 255], [0; 4]));
}

#[test]
fn greys_mix_as_plain_numbers_whatever_the_colours_do() {
    let mut p = painting();
    assert_eq!(p.stack.blend, BlendSpace::Linear);
    p.stack.switch(&mut p.live, 0);
    stroke(&mut p, None, Some(0));
    p.stack.switch(&mut p.live, 1);
    stroke(&mut p, None, Some(255));
    p.stack.list[1].opacity = 0.5;
    assert!((127..=128).contains(&rough(&mut p)[0]), "{:?}", rough(&mut p));
}

#[test]
fn a_clipped_layers_map_shows_where_the_colour_of_its_base_does() {
    let mut p = painting();
    stroke(&mut p, None, Some(200));
    let k = p.stack.active;
    p.stack.list[k].clipped = true;
    assert_eq!(rough(&mut p), [0; 4], "the base has no paint");
    // It gets a colour, and says nothing of how rough it is.
    p.stack.switch(&mut p.live, k - 1);
    stroke(&mut p, Some([0, 200, 0, 255]), None);
    assert_eq!(rough(&mut p), [200, 200, 200, 255]);
    p.stack.list[k - 1].opacity = 0.5;
    assert!((127..=128).contains(&rough(&mut p)[3]));
    p.stack.list[k - 1].shown = false;
    assert_eq!(rough(&mut p), [0; 4]);
}

#[test]
fn a_step_on_the_layers_changes_every_map_and_a_stroke_only_its_own() {
    let mut p = painting();
    stroke(&mut p, None, Some(200));
    let whole = Rect::new(0, 0, SIZE, SIZE);
    let ask = |p: &mut Painting| [None, Some(Map::Rough), Some(Map::Metal)].map(|m| p.changed(m));
    ask(&mut p);
    stroke(&mut p, None, Some(90));
    assert_eq!(ask(&mut p), [None, Some(Rect::new(0, 0, 1, 1)), None]);
    p.stack.remove(&mut p.live);
    p.stack.track(true);
    ask(&mut p);
    assert!(p.undo());
    assert_eq!(ask(&mut p), [Some(whole); 3]);
    assert_eq!(rough(&mut p), [90, 90, 90, 255], "a deleted layer comes back with its maps");
}

#[test]
fn a_copied_layer_has_the_maps_of_its_own() {
    let mut p = painting();
    stroke(&mut p, None, Some(80));
    let from = p.stack.list[p.stack.active].uid;
    p.duplicate();
    let to = p.stack.list[p.stack.active].uid;
    assert_ne!(from, to);
    assert_eq!(p.maps_of(to), [Map::Rough]);
    stroke(&mut p, None, Some(200));
    let first = |uid: u32| p.pictures().find(|(_, u, _)| *u == uid).map(|(.., b)| b.get(0, 0)[0]);
    assert_eq!((first(from), first(to)), (Some(80), Some(200)));
}
#[test]
fn a_layer_with_maps_does_not_merge() {
    let mut p = painting();
    assert_eq!(p.merge_why_not(), None);
    stroke(&mut p, None, Some(80));
    assert!(p.merge_why_not().is_some());
}

#[test]
fn a_fill_layer_lays_one_grey_on_a_map_and_goes_back() {
    let mut p = Painting::new(Stack::default(), PixBuf::new(4, 4, vec![0; 64]));
    p.stack.track(true);
    p.add_fill(Fill::solid([200, 10, 10, 255]), [Some(40), None, None]);
    p.stack.track(true);
    assert!(p.stack.editing_mask());
    assert_eq!(Map::ALL.map(|m| p.fill_of(m)), [Some(40), None, None]);
    let at = p.at();
    p.refill_map(Map::Rough, Some(90));
    p.refill_map(Map::Metal, Some(255));
    p.end_stroke();
    assert_eq!((p.at(), Map::ALL.map(|m| p.fill_of(m))), (at + 1, [Some(90), Some(255), None]));
    p.undo();
    assert_eq!(Map::ALL.map(|m| p.fill_of(m)), [Some(40), None, None]);
}
#[test]
fn a_layer_that_was_painted_on_elsewhere_keeps_its_maps() {
    use crate::gfx::picture::layers::Shares;
    let mut p = painting();
    stroke(&mut p, None, Some(200));
    let mut shares = Shares::default();
    let (mut other, mut live, mut there) = p.stack.copied(&p.live, &mut shares, true).open();
    for value in [77, 88] {
        live.begin();
        live.put(0, 0, [value; 4]);
        live.end();
        other.wrote();
        assert!(p.take_over(other.copied(&live, &mut there, false), &mut shares).is_some());
        assert_eq!((p.live.get(0, 0), rough(&mut p)[0]), ([value; 4], 200));
    }
    stroke(&mut p, None, Some(50));
    assert_eq!(rough(&mut p)[0], 50);
    for value in [200, 200, 200] {
        assert!(p.undo());
        assert_eq!(rough(&mut p)[0], value);
    }
    assert_eq!(p.live.get(0, 0), [200, 0, 0, 255]);
    assert!(p.undo());
    assert_eq!(rough(&mut p), [0; 4]);
}
#[test]
fn a_fill_layer_is_dragged_without_a_step() {
    let mut p = painting();
    p.add_fill(Fill::solid([1, 2, 3, 255]), [None; 3]);
    p.stack.edit_mask(&mut p.live, false);
    p.end_stroke();
    p.stack.track(true);
    let (at, was) = (p.at(), Fill::solid([1, 2, 3, 255]));
    for v in [50, 60] {
        p.stack.show_fill(&mut p.live, Fill::solid([v; 4]));
        assert_eq!((p.at(), p.live.get(0, 0)[0]), (at, v));
    }
    p.stack.show_fill(&mut p.live, was);
    p.stack.refill(&mut p.live, Fill::solid([60; 4]), true);
    assert_eq!((p.at(), p.live.get(0, 0)[0]), (at + 1, 60));
    p.undo();
    assert_eq!(p.live.get(0, 0)[0], 1);
}
