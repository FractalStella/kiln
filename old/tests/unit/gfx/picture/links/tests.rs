use super::*;

fn canvases(ids: &[u32]) -> Links {
    let mut l = Links::default();
    for pair in ids.windows(2) {
        l.connect(End::Canvas(pair[0]), End::Canvas(pair[1])).unwrap();
    }
    l
}

#[test]
fn a_chain_is_read_from_its_first_page_whichever_is_asked() {
    let l = canvases(&[4, 2, 9]);
    for c in [4, 2, 9] {
        assert_eq!(l.chain(c), [4, 2, 9]);
    }
    assert_eq!(l.chain(7), [7], "a canvas on its own");
}

#[test]
fn a_page_has_one_page_before_and_one_after() {
    let mut l = canvases(&[1, 2, 3]);
    l.connect(End::Canvas(1), End::Canvas(3)).unwrap();
    assert_eq!((l.chain(1), l.chain(2)), (vec![1, 3], vec![2]));
}

#[test]
fn pages_never_go_round_in_a_circle() {
    let mut l = canvases(&[1, 2, 3]);
    let was = l.clone();
    assert!(l.connect(End::Canvas(3), End::Canvas(1)).is_err());
    assert!(l.connect(End::Canvas(2), End::Canvas(2)).is_err());
    assert_eq!(l, was);
}

#[test]
fn a_new_page_goes_in_between() {
    let mut l = canvases(&[1, 2]);
    l.insert(1, 5, Way::Out);
    l.insert(1, 6, Way::In);
    l.insert(2, 7, Way::In);
    assert_eq!(l.chain(5), [6, 1, 5, 7, 2]);
}

#[test]
fn deleting_a_canvas_joins_the_pages_beside_it() {
    let mut l = canvases(&[1, 2, 3]);
    let palette = l.add_node(Kind::Palette, [0, 0], 100);
    l.connect(End::Canvas(2), End::Node(palette)).unwrap();
    l.remove_canvas(2);
    assert_eq!(l.chain(1), [1, 3]);
    assert_eq!(l.inputs(palette).count(), 0);
}

#[test]
fn a_booklet_has_one_cover() {
    let mut l = canvases(&[1, 2, 3]);
    l.set_role(2, Role::Cover);
    l.set_role(1, Role::Cover);
    assert_eq!((l.role(1), l.role(2)), (Role::Cover, Role::Page));
}

#[test]
fn arrows_only_carry_what_the_node_takes() {
    let mut l = Links::default();
    let [palette, recolour, note, check] = [Kind::Palette, Kind::Recolour, Kind::Note, Kind::Check].map(|k| l.add_node(k, [0, 0], 100));
    assert!(l.connect(End::Canvas(1), End::Node(palette)).is_ok());
    assert!(l.connect(End::Canvas(2), End::Node(palette)).is_ok());
    assert_eq!(l.inputs(palette).count(), 2, "a palette takes many canvases");
    assert!(l.connect(End::Node(palette), End::Node(recolour)).is_ok());
    assert!(l.connect(End::Canvas(1), End::Node(recolour)).is_ok());
    assert!(l.connect(End::Canvas(2), End::Node(recolour)).is_ok());
    assert_eq!(l.inputs(recolour).collect::<Vec<_>>(), [End::Node(palette), End::Canvas(2)], "one picture and one palette");
    assert!(l.connect(End::Node(palette), End::Canvas(1)).is_err());
    assert!(l.connect(End::Node(palette), End::Node(check)).is_err());
    assert!(l.connect(End::Node(note), End::Node(recolour)).is_err());
}

/// Undo on one canvas leaves what was joined since on others.
#[test]
fn an_undo_step_holds_only_what_it_changed() {
    let before = canvases(&[1, 2]);
    let mut now = before.clone();
    now.insert(1, 5, Way::Out);
    now.set_role(5, Role::Double);
    let (undo, redo) = before.change(&now).unwrap();
    assert!(now.change(&now).is_none());
    let mut later = now.clone();
    later.connect(End::Canvas(8), End::Canvas(9)).unwrap();
    later.put(&undo, |_| true);
    assert_eq!((later.chain(1), later.chain(8), later.role(5)), (vec![1, 2], vec![8, 9], Role::Page));
    later.put(&redo, |_| true);
    assert_eq!((later.chain(1), later.role(5)), (vec![1, 5, 2], Role::Double));
}

#[test]
fn undo_brings_back_a_deleted_node_with_its_arrows() {
    let mut l = Links::default();
    let id = l.add_node(Kind::Palette, [3, 4], 100);
    l.connect(End::Canvas(1), End::Node(id)).unwrap();
    let was = l.clone();
    l.remove_node(id);
    let (undo, _) = was.change(&l).unwrap();
    l.put(&undo, |_| true);
    assert_eq!(l, was);
}

/// Undo on another canvas may bring a deleted node back: a new one must not have taken its number.
#[test]
fn a_node_never_gets_the_number_of_a_deleted_one() {
    let mut l = Links::default();
    let old = l.add_node(Kind::Palette, [0, 0], 100);
    let was = l.clone();
    l.remove_node(old);
    let (undo, _) = was.change(&l).unwrap();
    let new = l.add_node(Kind::Note, [0, 0], 100);
    l.put(&undo, |_| true);
    assert_eq!((l.node(old).unwrap().kind, l.node(new).unwrap().kind), (Kind::Palette, Kind::Note));
}

#[test]
fn a_saved_board_drops_what_is_not_there() {
    let mut l = canvases(&[1, 2, 3]);
    l.set_role(3, Role::BackCover);
    l.arrows.push(Arrow::new(End::Canvas(1), End::Node(44)));
    l.tidy(|id| id != 3);
    assert_eq!(l, canvases(&[1, 2]));
}

/// A picture of `from` that is layer `layer` in `to`.
fn picture(from: u32, to: u32, layer: u32) -> Arrow {
    Arrow { into: Dot::Layer(layer), ..Arrow::new(End::Canvas(from), End::Canvas(to)) }
}

/// A board of the first version with nodes names no dots: its arrows are pages, and find the dot that takes them.
#[test]
fn a_board_saved_before_dots_had_names_loads_as_it_was() {
    let saved = r#"{"arrows":[
        {"from":{"canvas":1},"to":{"canvas":2}},
        {"from":{"node":1},"to":{"node":2}},
        {"from":{"canvas":2},"to":{"node":2}}],
        "nodes":[{"id":1,"kind":"palette","at":[0,0],"width":100},{"id":2,"kind":"recolour","at":[0,0],"width":100}]}"#;
    let mut l: Links = serde_json::from_str(saved).unwrap();
    l.tidy(|_| true);
    assert_eq!(l.chain(2), [1, 2]);
    let into = |from: End, to: End| l.arrows.iter().find(|a| (a.from, a.to) == (from, to)).map(|a| a.into);
    assert_eq!(into(End::Canvas(2), End::Node(2)), Some(Dot::Main));
    assert_eq!(into(End::Node(1), End::Node(2)), Some(Dot::Slot(1)), "the palette goes to the second dot of Recolour");
}

#[test]
fn a_wire_keeps_its_dots_when_it_is_saved() {
    let mut l = canvases(&[1, 2]);
    l.join(Arrow { out: Dot::Layer(7), guide: true, ..picture(1, 2, 3) }).unwrap();
    let again: Links = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
    assert_eq!(again, l);
}

#[test]
fn a_picture_into_a_canvas_is_no_page() {
    let mut l = canvases(&[1, 2]);
    l.join(picture(3, 2, 5)).unwrap();
    l.join(picture(1, 2, 6)).unwrap();
    assert_eq!((l.chain(2), l.chain(3)), (vec![1, 2], vec![3]));
    // Another picture for the same layer takes the place of the first.
    l.join(picture(4, 2, 5)).unwrap();
    assert_eq!(l.arrows.iter().filter(|a| a.into == Dot::Layer(5)).map(|a| a.from).collect::<Vec<_>>(), [End::Canvas(4)]);
}

#[test]
fn pictures_go_round_in_no_circle_but_guides_may() {
    let mut l = Links::default();
    l.join(picture(1, 2, 5)).unwrap();
    l.join(picture(2, 3, 5)).unwrap();
    assert!(l.join(picture(3, 1, 5)).is_err());
    assert!(l.join(Arrow { guide: true, ..picture(3, 1, 5) }).is_ok());
    // The reading order has nothing to do with it.
    assert!(l.connect(End::Canvas(3), End::Canvas(1)).is_ok());
}

/// Shades held a canvas and a palette in old boards, and showed the palette's colours.
#[test]
fn an_old_board_keeps_the_palette_of_its_shades() {
    let mut l = Links::default();
    let (palette, shades) = (l.add_node(Kind::Palette, [0, 0], 100), l.add_node(Kind::Shades, [0, 0], 100));
    l.arrows = vec![Arrow::new(End::Node(palette), End::Node(shades)), Arrow::new(End::Canvas(1), End::Node(shades))];
    l.tidy(|_| true);
    assert_eq!(l.inputs(shades).collect::<Vec<_>>(), [End::Node(palette)]);
}

#[test]
fn the_nodes_that_feed_a_canvas_are_found_through_others() {
    let mut l = Links::default();
    let [a, b, c] = [Kind::Filter, Kind::Filter, Kind::Check].map(|k| l.add_node(k, [0, 0], 100));
    l.connect(End::Canvas(1), End::Node(a)).unwrap();
    l.connect(End::Node(a), End::Node(b)).unwrap();
    l.connect(End::Node(b), End::Node(c)).unwrap();
    assert!(l.feeding().is_empty());
    l.join(Arrow { into: Dot::Layer(5), ..Arrow::new(End::Node(b), End::Canvas(2)) }).unwrap();
    assert_eq!(l.feeding(), [b, a]);
    assert!(
        l.join(Arrow { into: Dot::Layer(5), ..Arrow::new(End::Canvas(2), End::Canvas(1)) }).is_err(),
        "round in a circle through nodes"
    );
}

#[test]
fn a_booklet_node_takes_the_pages_and_leaves_them_joined() {
    let mut l = Links::default();
    let [a, b, c] = [1, 2, 3].map(End::Canvas);
    l.connect(a, b).unwrap();
    let book = l.add_node(Kind::Booklet, [0, 0], 100);
    l.connect(b, End::Node(book)).unwrap();
    assert!(l.arrows[1].is_page() && l.arrows[1].into == Dot::Page);
    assert_eq!(l.carries(&l.arrows[1]), Some(Carries::Page));
    // A page after it, and another one that takes its place.
    l.connect(b, c).unwrap();
    assert_eq!((l.chain(1), l.inputs(book).collect::<Vec<_>>()), (vec![1, 2, 3], vec![b]));
    l.remove_canvas(2);
    assert_eq!((l.chain(1), l.inputs(book).collect::<Vec<_>>()), (vec![1, 3], vec![a]));
    let file = l.add_node(Kind::File, [0, 0], 100);
    assert!(l.join(Arrow { into: Dot::Page, ..Arrow::new(a, End::Node(file)) }).is_err(), "a file takes a picture, not pages");
}

/// A Switch counts its pictures by their order.
#[test]
fn the_order_of_wires_into_one_dot_is_kept() {
    let mut l = Links::default();
    let make = l.add_node(Kind::Generate, [0, 0], 100);
    let switch = l.add_node(Kind::Switch, [0, 0], 100);
    let from = [End::Node(make), End::Canvas(1), End::Canvas(2)];
    from.into_iter().for_each(|f| l.connect(f, End::Node(switch)).unwrap());
    let order = |l: &Links| l.inputs(switch).collect::<Vec<_>>();
    l.tidy(|_| true);
    assert_eq!(order(&l), from, "loading");
    let was = l.clone();
    l.cut(l.arrows[0]);
    let (before, after) = was.change(&l).unwrap();
    l.put(&before, |_| true);
    assert_eq!(order(&l), from, "undo");
    l.put(&after, |_| true);
    assert_eq!(order(&l), from[1..], "redo");
}

#[test]
fn a_canvas_may_take_the_palette_made_from_it() {
    let mut l = Links::default();
    let node = l.add_node(Kind::Palette, [0, 0], 100);
    l.connect(End::Canvas(1), End::Node(node)).unwrap();
    let wire = |from: End| Arrow { into: Dot::Palette, ..Arrow::new(from, End::Canvas(1)) };
    assert!(l.refuses(&wire(End::Canvas(2))).is_some(), "a picture is no palette");
    l.join(wire(End::Node(node))).unwrap();
    assert!(l.colours_a_canvas(node) && !l.holds(End::Node(node)));
    assert!(l.starts(1), "no picture comes in");
    // Kept, its colours no longer follow the picture, so what is made of them can go there too.
    let shades = l.add_node(Kind::Shades, [0, 0], 100);
    l.connect(End::Node(node), End::Node(shades)).unwrap();
    assert!(l.refuses(&wire(End::Node(shades))).is_some());
    l.node_mut(node).unwrap().hold(super::super::slots::Slots::of(&[[1, 2, 3]]));
    assert!(l.refuses(&wire(End::Node(shades))).is_none());
}

#[test]
fn a_wire_into_a_setting_brings_what_the_setting_takes_and_is_saved() {
    let mut l = Links::default();
    let [names, number, yes, switch, blend] =
        [Kind::Variations, Kind::Number, Kind::YesNo, Kind::Switch, Kind::Blend].map(|k| l.add_node(k, [0, 0], 100));
    let into = |from: u32, to: u32, n: u8| Arrow { into: Dot::Set(n), ..Arrow::new(End::Node(from), End::Node(to)) };
    l.connect(End::Node(names), End::Node(switch)).unwrap();
    assert_eq!(l.arrows, [into(names, switch, 0)], "it finds the setting by itself");
    let maths = l.add_node(Kind::Maths, [0, 0], 100);
    l.connect(End::Node(number), End::Node(maths)).unwrap();
    assert_eq!(l.arrows.pop(), Some(into(number, maths, 1)), "A, not what it works out");
    // A setting holds one wire.
    l.join(into(number, switch, 0)).unwrap();
    assert_eq!(l.arrows, [into(number, switch, 0)]);
    l.join(into(number, blend, 1)).unwrap();
    assert!(l.refuses(&into(yes, blend, 1)).is_some(), "an opacity is no yes or no");
    assert!(l.refuses(&into(yes, number, 0)).is_some(), "a Number is set by hand");
    let json = serde_json::to_string(&l).unwrap();
    assert!(json.contains(r#""into":{"set":1}"#), "{json}");
    let mut read: Links = serde_json::from_str(&json).unwrap();
    read.tidy(|_| true);
    assert_eq!(read.arrows, l.arrows);
}
