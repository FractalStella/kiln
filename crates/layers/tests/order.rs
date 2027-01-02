//! Tests of the order of the layers: folders, moving, deleting and bringing back.

mod common;

use common::{SIZE, canvas, folder, id, order, paint};
use kiln_base::blend::BlendSpace;
use kiln_layers::{Bin, Edit, Kind, Layer, Layers, Pixels, Place};

/// "a one/b one/two/c one/two one d"
fn nested() -> Layers {
    let empty = |name: &str| paint(name, Pixels::new(SIZE));
    canvas(vec![
        (empty("a"), None),
        (empty("b"), Some(4)),
        (empty("c"), Some(3)),
        (folder("two", false), Some(4)),
        (folder("one", false), None),
        (empty("d"), None),
    ])
}

const START: &str = "a one/b one/two/c one/two one d";

#[test]
fn a_folder_is_above_what_is_in_it() {
    let layers = nested();
    assert_eq!(order(&layers), START);
    let inside = |name: &str| layers.with_inside(id(&layers, name)).iter().map(|layer| &*layer.name).collect::<Vec<_>>();
    assert_eq!(inside("one"), ["b", "c", "two", "one"]);
    assert_eq!(inside("two"), ["c", "two"]);
    assert_eq!(inside("d"), ["d"]);
    assert!(layers.is_inside(id(&layers, "c"), id(&layers, "one")));
    assert!(!layers.is_inside(id(&layers, "one"), id(&layers, "one")));
}

#[test]
fn what_does_not_fit_in_a_file_is_put_right() {
    let empty = |name: &str| paint(name, Pixels::new(SIZE));
    // A folder that is not there, one below its layer, a layer used as a folder, and folders in each other.
    let (a, b) = (folder("a", false), folder("b", false));
    let (in_a, in_b) = (Some(a.id), Some(b.id));
    let low = empty("low");
    let in_low = Some(low.id);
    let list = vec![
        low,
        Layer { folder: Some(Layer::new("gone", Kind::Folder { isolated: false }).id), ..empty("lost") },
        Layer { folder: in_low, ..empty("in a layer") },
        Layer { folder: in_b, ..a },
        empty("between"),
        Layer { folder: in_a, ..b },
        Layer { folder: in_a, ..empty("above its folder") },
    ];
    let layers = Layers::new(SIZE, BlendSpace::Linear, list).expect("it can be put right");
    assert_eq!(layers.list().len(), 7, "nothing is lost");
    for layer in layers.list().iter().filter(|layer| layer.folder.is_some()) {
        let folder = layers.folders_of(layer.id).next().expect("its folder is there");
        assert!(folder.is_folder() && layers.with_inside(folder.id).contains(layer), "{}", order(&layers));
    }
    let twice = vec![empty("x"), empty("x")].into_iter().map(|layer| Layer { id: layers.list()[0].id, ..layer });
    assert!(Layers::new(SIZE, BlendSpace::Linear, twice.collect()).is_none(), "two with the same id");
    assert!(Layers::new([10, 10], BlendSpace::Linear, vec![empty("x")]).is_none(), "a picture of another size");
    assert!(Layers::new(SIZE, BlendSpace::Linear, vec![]).is_none());
}

#[test]
fn a_new_layer_goes_where_it_is_asked() {
    for (to, place, after) in [
        ("d", Place::Above, "a one/b one/two/c one/two one d new"),
        ("one", Place::Below, "a new one/b one/two/c one/two one d"),
        ("one", Place::Into, "a one/b one/two/c one/two one/new one d"),
        ("one", Place::Above, "a one/b one/two/c one/two one new d"),
        ("c", Place::Into, "a one/b one/two/c one/two/new one/two one d"),
        ("two", Place::Below, "a one/b one/new one/two/c one/two one d"),
    ] {
        let mut layers = nested();
        let to = id(&layers, to);
        assert!(layers.add(paint("new", Pixels::new(SIZE)), place, to).is_some());
        assert_eq!(order(&layers), after);
    }
    let mut layers = nested();
    let to = id(&layers, "a");
    assert!(layers.add(paint("new", Pixels::new([5, 5])), Place::Above, to).is_none(), "another size");
}

#[test]
fn layers_move_with_all_that_is_in_them() {
    for (moved, place, to, after) in [
        (&["one"][..], Place::Below, "a", "one/b one/two/c one/two one a d"),
        (&["a"], Place::Into, "two", "one/b one/two/c one/two/a one/two one d"),
        (&["two"], Place::Above, "d", "a one/b one d two/c two"),
        (&["d", "a"], Place::Into, "one", "one/b one/two/c one/two one/a one/d one"),
        (&["c", "two", "b"], Place::Below, "d", "a one b two/c two d"),
    ] {
        let mut layers = nested();
        let ids: Vec<_> = moved.iter().map(|name| id(&layers, name)).collect();
        let to = id(&layers, to);
        assert!(layers.move_to(&ids, place, to), "{moved:?}");
        assert_eq!(order(&layers), after);
    }
    let mut layers = nested();
    let [one, c, d] = ["one", "c", "d"].map(|name| id(&layers, name));
    assert!(!layers.move_to(&[one], Place::Above, c), "into itself");
    assert!(!layers.move_to(&[d], Place::Above, one), "where it is");
    assert!(!layers.move_to(&[d], Place::Above, d));
    assert_eq!(order(&layers), START);
}

#[test]
fn a_step_up_or_down_stays_in_the_folder() {
    let mut layers = nested();
    let [a, b, one] = ["a", "b", "one"].map(|name| id(&layers, name));
    let d = id(&layers, "d");
    assert_eq!(
        [a, b, one, d].map(|id| [layers.can_shift(id, true), layers.can_shift(id, false)]),
        [[true, false], [true, false], [true, true], [false, true]]
    );
    assert!(layers.shift(a, true));
    assert_eq!(order(&layers), "one/b one/two/c one/two one a d");
    assert!(layers.shift(a, false));
    assert_eq!(order(&layers), START);
    assert!(layers.shift(b, true));
    assert_eq!(order(&layers), "a one/two/c one/two one/b one d");
    assert!(!layers.shift(b, true), "it is the topmost of its folder");
    assert!(layers.shift(one, true));
    assert_eq!(order(&layers), "a d one/two/c one/two one/b one");
}

#[test]
fn a_copy_has_its_own_ids() {
    let mut layers = nested();
    let one = id(&layers, "one");
    layers.set_reference(Some(id(&layers, "b")));
    let copy = layers.duplicate(one).expect("it is there");
    assert_eq!(order(&layers), "a one/b one/two/c one/two one one copy/b one copy/two/c one copy/two one copy d");
    assert_eq!(layers.get(copy).map(|layer| &*layer.name), Some("one copy"));
    let mut ids: Vec<_> = layers.list().iter().map(|layer| layer.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), layers.list().len());
    assert_eq!(layers.list().iter().filter(|layer| layer.reference).count(), 1);
}

#[test]
fn grouping_and_taking_the_folder_away() {
    let mut layers = nested();
    let ids = ["a", "d"].map(|name| id(&layers, name));
    let folder = layers.group(&ids).expect("there is something");
    assert_eq!(order(&layers), "one/b one/two/c one/two one Folder 1/a Folder 1/d Folder 1");
    let one = id(&layers, "one");
    assert!(layers.ungroup(&[folder, one]));
    assert_eq!(order(&layers), "b two/c two a d");
    assert!(!layers.ungroup(&[ids[0]]), "no folder");
}

#[test]
fn what_is_deleted_comes_back_where_it_was() {
    let start = nested();
    for names in [&["a"][..], &["one"], &["c"], &["two"], &["d", "b", "a"], &["c", "d"]] {
        let mut layers = start.clone();
        let ids: Vec<_> = names.iter().map(|name| id(&layers, name)).collect();
        let removed = layers.remove(&ids).expect("something stays");
        assert!(ids.iter().all(|id| layers.get(*id).is_none()));
        layers.bring_back(&removed);
        assert_eq!(layers, start, "{names:?}");
    }
}

#[test]
fn what_comes_back_finds_a_place_when_its_own_is_gone() {
    let mut layers = nested();
    let c = id(&layers, "c");
    let removed = layers.remove(&[c]).expect("something stays");
    layers.remove(&[id(&layers, "one")]);
    assert_eq!(layers.bring_back(&removed), Some(c));
    assert_eq!(order(&layers), "a d c");
    // In the middle of a folder that is there now.
    let mut layers = nested();
    let d = id(&layers, "d");
    layers.move_to(&[d], Place::Below, id(&layers, "a"));
    let a = id(&layers, "a");
    let removed = layers.remove(&[a]).expect("something stays");
    layers.move_to(&[d], Place::Above, id(&layers, "one"));
    layers.bring_back(&removed);
    assert_eq!(order(&layers), "one/b one/two/c one/two one a d");
}

#[test]
fn the_last_layer_stays() {
    let mut layers = nested();
    let all: Vec<_> = layers.list().iter().map(|layer| layer.id).collect();
    assert!(!layers.can_remove(&all) && layers.remove(&all).is_none());
    assert!(!layers.can_remove(&[]));
    assert_eq!(order(&layers), START);
}

#[test]
fn the_bin_skips_what_is_back_already() {
    let (mut layers, mut bin) = (nested(), Bin::default());
    let start = layers.clone();
    let [a, d] = ["a", "d"].map(|name| id(&layers, name));
    bin.put(layers.remove(&[a]).expect("something stays"));
    bin.put(layers.remove(&[d]).expect("something stays"));
    assert!(bin.next(&layers).is_some_and(|removed| removed.layers().all(|layer| layer.id == d)));
    // Undo brought both back.
    assert!(bin.next(&start).is_none());
    layers.bring_back(&bin.take(&layers).expect("d"));
    layers.bring_back(&bin.take(&layers).expect("a"));
    assert_eq!(layers, start);
    for _ in 0..40 {
        bin.put(layers.clone().remove(&[a]).expect("something stays"));
    }
    let mut count = 0;
    layers.remove(&[a]);
    while bin.take(&layers).is_some() {
        count += 1;
    }
    assert_eq!(count, Bin::MOST);
}

#[test]
fn one_layer_alone_and_back() {
    let mut layers = nested();
    let [a, c, d] = ["a", "c", "d"].map(|name| id(&layers, name));
    layers.get_mut(a).expect("a").shown = false;
    let shown = |layers: &Layers| layers.list().iter().filter(|layer| layer.shown).map(|layer| layer.name.clone()).collect::<Vec<_>>();
    let was = layers.show_alone(c, None);
    assert_eq!(shown(&layers), ["c", "two", "one"]);
    let was = layers.show_alone(d, was);
    assert_eq!(shown(&layers), ["d"]);
    assert!(layers.show_alone(d, was).is_none());
    assert_eq!(shown(&layers), ["b", "c", "two", "one", "d"], "a was hidden before");
}

#[test]
fn an_edit_says_why_it_cannot_be() {
    let mut layers = nested();
    let [one, c] = ["one", "c"].map(|name| id(&layers, name));
    let why = |layers: &Layers, edit, id, on_mask| layers.why_not(edit, id, on_mask).unwrap_or("fine");
    assert_eq!(why(&layers, Edit::Paint, c, false), "fine");
    assert!(why(&layers, Edit::Paint, one, false).starts_with("This is a folder"));
    assert!(why(&layers, Edit::Paint, one, true).contains("no mask"));
    assert!(layers.add_mask(one, None) && !layers.add_mask(one, None));
    assert_eq!(why(&layers, Edit::Paint, one, true), "fine");
    layers.get_mut(c).expect("c").lock_position = true;
    assert_eq!(why(&layers, Edit::Paint, c, false), "fine");
    assert!(why(&layers, Edit::Transform, c, false).contains("position is locked"));
    layers.get_mut(c).expect("c").shown = false;
    assert!(why(&layers, Edit::Filter, c, false).contains("is hidden"));
    layers.get_mut(c).expect("c").lock_pixels = true;
    assert!(why(&layers, Edit::Paint, c, false).contains("pixels are locked"));
    layers.get_mut(one).expect("one").shown = false;
    assert!(why(&layers, Edit::Paint, c, false).contains("folder is hidden"));
}

#[test]
fn one_layer_at_a_time_is_the_reference() {
    let mut layers = nested();
    let (a, b) = (id(&layers, "a"), id(&layers, "b"));
    layers.set_reference(Some(a));
    let removed = layers.remove(&[a]).expect("others are left");
    layers.set_reference(Some(b));
    layers.bring_back(&removed).expect("it was there");
    let new = kiln_layers::Layer { reference: true, ..common::paint("new", kiln_layers::Pixels::new(common::SIZE)) };
    layers.add(new, kiln_layers::Place::Above, b).expect("there is room");
    let list: Vec<_> = layers.list().iter().filter(|layer| layer.reference).map(|layer| layer.id).collect();
    assert_eq!(list, [b]);
}
