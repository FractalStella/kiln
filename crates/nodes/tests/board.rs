//! Tests of what can be done on a board, and of undoing it.

mod common;

use common::{PICTURE, Project, picture_kinds, shape_kinds};
use kiln_nodes::board::{Comment, Group, Node, Place, Shown};
use kiln_nodes::id::Id;
use kiln_nodes::kind::{Called, Kind, Kinds, Takes, tick, whole};
use kiln_nodes::wires::{Dot, Refused, To};
use kiln_undo::{Limit, Steps};
use serde_json::{Map, json};

#[test]
fn an_id_reads_back_and_has_one_form() {
    let id = Id::random();
    assert_eq!(id.to_string().parse(), Ok(id));
    assert_eq!(id.to_string().len(), 32);
    assert_ne!(id, Id::random());
    for wrong in ["", "4f0c", &id.to_string().to_uppercase().replace(char::is_numeric, "A"), &format!("+{}", &id.to_string()[1..])] {
        assert!(wrong.parse::<Id>().is_err(), "{wrong}");
    }
}

#[test]
fn the_kinds_are_described_without_mistakes() {
    for kinds in [picture_kinds(), shape_kinds(), Kinds::new(&[], &[]).into()] {
        assert_eq!(kinds.mistakes(), Vec::<String>::new());
    }
}

/// A setting that leans on a dot or on another setting that is not there, or of the wrong type.
#[test]
fn a_kind_that_leans_on_what_is_not_there_is_a_mistake() {
    const DOT: Takes = Takes { key: "pictures", name: "Pictures", forms: &[], many: true, needed: true };
    const PLAIN: Kind = Kind {
        key: "plain",
        name: "Plain",
        icon: "",
        tip: "",
        wants: "",
        family: "",
        takes: &[DOT, Takes { key: "one", many: false, ..DOT }],
        gives: &[],
        gives_by: None,
        settings: &[],
        run: |_| Ok(vec![]),
    };
    const GOOD: &[Kind] = &[Kind {
        settings: &[
            whole("shown", "Shown", [1, 9], 1, "").among("pictures"),
            tick("clear", "Clear", false),
            whole("size", "Size", [1, 9], 1, "").off_while("clear", "It is clear"),
        ],
        ..PLAIN
    }];
    const BAD: &[Kind] = &[Kind {
        settings: &[
            whole("shown", "Shown", [1, 9], 1, "").among("one"),
            whole("size", "Size", [1, 9], 1, "").off_while("shown", "It is shown"),
            tick("own", "Own", false).in_place_of("nothing"),
            whole("none", "None", [0, 9], 1, "").named(|_| vec![]),
        ],
        ..PLAIN
    }];
    assert_eq!(Kinds::new(&[GOOD], &[]).mistakes(), Vec::<String>::new());
    assert_eq!(Kinds::new(&[BAD], &[]).mistakes().len(), 4);
}

/// How many dots a node has can depend on how it is set, but no wire loses its dot.
#[test]
fn a_node_has_the_dots_that_it_is_set_to() {
    let (kinds, mut node) = (picture_kinds(), Node { kind: "print".into(), ..Node::default() });
    let print = kinds.get("print").unwrap();
    let dots = |node: &Node, wired: &str| print.gives_of(node, |dot| dot == wired).iter().map(|gives| gives.key).collect::<Vec<_>>();
    assert_eq!(dots(&node, ""), ["picture"]);
    assert_eq!(dots(&node, "second"), ["picture", "second"]);
    node.settings.insert("twice".into(), true.into());
    assert_eq!(dots(&node, ""), ["picture", "second"]);
}

/// A dot is called by what the node knows, else by its own name.
#[test]
fn a_dot_is_called_by_its_node() {
    let (kinds, mut node) = (picture_kinds(), Node { kind: "tally".into(), ..Node::default() });
    let tally = kinds.get("tally").unwrap();
    assert_eq!(tally.called(&node, "picture"), Some(Called::new("Picture")));
    node.settings.insert("counted".into(), json!(["Front"]));
    assert_eq!(tally.called(&node, "picture"), Some(Called { colour: Some([1, 2, 3]), ..Called::new("Front") }));
    assert_eq!(tally.called(&node, "nothing"), None);
    let counted = tally.setting("counted").unwrap();
    assert!(!counted.is_plain() && !counted.is_formed(), "nobody draws what it fills in by itself");
}

#[test]
fn a_variation_is_picked_by_its_name() {
    let (kinds, mut node) = (picture_kinds(), Node { kind: "variations".into(), ..Node::default() });
    let kind = kinds.get("variations").unwrap();
    let names = |node: &Node| kind.setting("shown").unwrap().named.unwrap()(node);
    let dots = |node: &Node| -> Vec<String> {
        kind.gives_of(node, |_| false).iter().map(|gives| kind.called(node, gives.key).unwrap().name).collect()
    };
    assert_eq!(
        (names(&node), dots(&node)),
        (vec!["First".into(), "Second".into()], vec!["Which one".into(), "First".into(), "Second".into()])
    );
    node.settings.insert("names".into(), json!(" Day, Night ,, Rain"));
    assert_eq!(names(&node), ["Day", "Night", "Rain"]);
    assert_eq!(dots(&node), ["Which one", "Day", "Night", "Rain"]);
    node.settings.insert("names".into(), json!(vec!["A"; 40].join(",")));
    assert_eq!((names(&node).len(), dots(&node).len()), (12, 13));
}

#[test]
fn a_setting_can_stand_in_for_what_comes_in() {
    let (kinds, mut node) = (picture_kinds(), Node { kind: "print".into(), ..Node::default() });
    let print = kinds.get("print").unwrap();
    assert!(print.needs(&node, &print.takes[0]) && !print.is_on(&node, "kept"));
    node.settings.insert("kept".into(), json!(["Hi"]));
    assert!(!print.needs(&node, &print.takes[0]) && print.is_on(&node, "kept"));
}

#[test]
fn everything_on_the_board_can_be_undone() {
    let mut project = Project::new();
    let document = project.pictures;
    let (front, back) = (project.picture("Front"), project.picture("Back"));
    let (blur, stack) = (project.node("blur"), project.node("stack"));
    project.there_and_back(|whole| whole.add_comment(document, Comment::default()).1);
    let note = project.whole().add_comment(document, Comment { text: "Later".into(), size: [200, 80], ..Comment::default() }).0;
    project.there_and_back(|whole| whole.put_at(&[(front, [5, 6]), (blur, [-7, 8]), (note, [9, 9])]));
    project.there_and_back(|whole| whole.edit_comment(note, |comment| comment.text = "Now".into()));
    project.there_and_back(|whole| whole.edit_canvas(front, |canvas| canvas.name = "Side".into()));
    project.there_and_back(|whole| whole.edit_node(blur, |node| node.folded = true));
    project.there_and_back(|whole| whole.set(blur, "size", json!(40.0)).unwrap());
    project.there_and_back(|whole| whole.duplicate(document, &[blur.item, stack.item, note.item], [10, 10]).1);
    project.there_and_back(|whole| whole.join(common::from_first(front), To { place: blur, dot: Dot::new("picture") }).unwrap());
    project.there_and_back(|whole| whole.join(common::from_first(blur), To { place: back, dot: Dot::new("layer") }).unwrap());
    project.there_and_back(|whole| whole.join(common::from_first(front), To { place: stack, dot: Dot::new("pictures") }).unwrap());
    project.there_and_back(|whole| {
        whole.group(document, &[front.item, blur.item, note.item], &[], Group { name: "Hero".into(), ..Group::default() }).unwrap().1
    });
    let wire = project.whole().wires_into(back)[0].clone();
    project.there_and_back(|whole| whole.cut(&wire.to));
    project.there_and_back(|whole| whole.remove(&[front, blur, stack, note]).unwrap_or_else(|why| panic!("{why}")));
}

#[test]
fn a_node_turns_into_another_of_its_family_and_keeps_what_fits() {
    let mut project = Project::new();
    let (front, blur, palette) = (project.picture("Front"), project.node("blur"), project.node("palette"));
    for (key, value) in [("size", json!(15.0)), ("edge", json!("hard")), ("wrap", json!(true))] {
        drop(project.whole().set(blur, key, value).unwrap());
    }
    project.join(front, blur, "picture");
    project.there_and_back(|whole| whole.turn_into(blur, "grain"));
    let node = project.whole().node(blur).unwrap().clone();
    // "wrap" is a tick in one and a colour in the other, and there is no "edge".
    assert_eq!((node.kind.as_str(), &node.settings), ("grain", json!({ "size": 15.0 }).as_object().unwrap()));
    assert_eq!(project.whole().wires_into(blur).len(), 1);
    // A palette is none of its family.
    drop(project.whole().turn_into(blur, "palette"));
    drop(project.whole().turn_into(palette, "blur"));
    let mut kind = |place| project.whole().node(place).unwrap().kind.clone();
    assert_eq!((kind(blur), kind(palette)), ("grain".into(), "palette".into()));
}

#[test]
fn a_value_that_is_too_much_for_the_new_kind_starts_again() {
    let mut project = Project::new();
    let blur = project.node("blur");
    drop(project.whole().set(blur, "size", json!(80.0)).unwrap());
    drop(project.whole().turn_into(blur, "grain"));
    let size = project.whole().node(blur).unwrap().settings.get("size").and_then(serde_json::Value::as_f64);
    assert!(size.is_none_or(|size| size <= 20.0), "{size:?}");
}

#[test]
fn a_setting_is_there_only_with_its_choice() {
    let mut project = Project::new();
    let grain = project.node("grain");
    let shown = |project: &mut Project| {
        let node = project.whole().node(grain).unwrap().clone();
        let kinds = picture_kinds();
        kinds.get("grain").unwrap().settings_of(&node).map(|setting| setting.field.key).collect::<Vec<_>>()
    };
    assert_eq!(shown(&mut project), ["size", "way", "wrap"]);
    drop(project.whole().set(grain, "way", json!("clumped")).unwrap());
    assert_eq!(shown(&mut project), ["size", "way", "clumps", "wrap"]);
}

#[test]
fn a_document_and_its_only_canvas_have_one_name() {
    let mut project = Project::new();
    let document = project.pictures;
    let front = project.picture("Front");
    drop(project.whole().rename_document(document, "Hero"));
    let name = |project: &Project, place: Place| project.boards[&document].name(place.item);
    assert_eq!(name(&project, front), "Hero", "what it was called in the file does not count");
    project.there_and_back(|whole| whole.rename_canvas(front, "Knight"));
    assert_eq!((name(&project, front), project.boards[&document].name.as_str()), ("Knight".into(), "Knight"));
    // With a second one, each has its own, and the document too.
    let back = project.picture("Back");
    project.there_and_back(|whole| whole.rename_canvas(back, "Shadow"));
    project.there_and_back(|whole| whole.rename_document(document, "Chess"));
    assert_eq!((name(&project, front), name(&project, back)), ("Knight".into(), "Shadow".into()));
    assert_eq!(project.boards[&document].name, "Chess");
    assert!(project.whole().rename_document(document, "Chess").is_empty(), "the same name is no step");
}

#[test]
fn deleting_a_canvas_that_others_use_is_refused() {
    let mut project = Project::new();
    let (hero, house) = (project.shape("Hero"), project.picture("House"));
    project.join(hero, house, "layer");
    let Err(why) = project.whole().remove(&[hero]) else { panic!("it is used") };
    assert_eq!(why, Refused::InUse { users: vec![house], names: vec!["House".into()] });
    assert_eq!(why.to_string(), "Used by House: cut the wire there first");
    project.there_and_back(|whole| whole.remove(&[hero, house]).unwrap());
}

#[test]
fn deleting_a_node_takes_away_what_it_brought() {
    let mut project = Project::new();
    let (front, back, blur) = (project.picture("Front"), project.picture("Back"), project.node("blur"));
    project.join(front, blur, "picture");
    project.join(blur, back, "layer");
    assert_eq!(project.drawn(back).layers.len(), 1);
    project.there_and_back(|whole| whole.remove(&[blur]).unwrap());
    assert!(project.drawn(back).layers.is_empty());
}

#[test]
fn undoing_a_wire_leaves_what_was_drawn_since() {
    let mut project = Project::new();
    let (front, back) = (project.picture("Front"), project.picture("Back"));
    let mut steps = Steps::new(Limit::default());
    let change = project.whole().join(common::from_first(front), To { place: back, dot: Dot::new("layer") }).unwrap();
    steps.add("Join", change);
    project.drawn(back).draw("!");
    assert!(steps.back(&mut project.whole()));
    let drawn = project.drawn(back);
    assert_eq!((drawn.drawn.as_str(), drawn.layers.len()), ("Back!", 0));
    assert!(steps.forward(&mut project.whole()));
    assert_eq!(project.drawn(back).layers[0].from, common::from_first(front));
}

#[test]
fn what_changes_nothing_is_no_step() {
    let mut project = Project::new();
    let blur = project.node("blur");
    assert!(project.whole().put_at(&[(blur, [0, 0])]).is_empty());
    assert!(project.whole().set(blur, "size", json!(10)).unwrap().is_empty(), "it is 10 at the start");
    assert!(project.whole().cut(&To { place: blur, dot: Dot::new("picture") }).is_empty());
}

#[test]
fn a_setting_keeps_to_its_limits() {
    let mut project = Project::new();
    let blur = project.node("blur");
    let mut set = |key, value| project.whole().set(blur, key, value).map(drop).map_err(|wrong| wrong.to_string());
    assert_eq!(set("size", json!(300)), Err("Blur: size is 300, the most is 100".into()));
    assert_eq!(set("edge", json!("round")), Err("Blur: edge is \"round\", which is none of soft, hard".into()));
    assert_eq!(set("speed", json!(1)), Err("Blur: It has no setting speed".into()));
    assert_eq!(set("edge", json!("hard")), Ok(()));
    assert_eq!(project.whole().node(blur).unwrap().settings.len(), 1);
    drop(project.whole().set(blur, "edge", json!("soft")));
    assert!(project.whole().node(blur).unwrap().settings.is_empty(), "what is as at the start is not kept");
}

#[test]
fn groups_hold_groups_and_go_with_the_last_thing_in_them() {
    let mut project = Project::new();
    let document = project.pictures;
    let (one, two, three) = (project.node("blur"), project.node("blur"), project.node("blur"));
    let (outer, _) = project.whole().group(document, &[one.item, two.item, three.item], &[], Group::default()).unwrap();
    let (inner, _) = project.whole().group(document, &[one.item, two.item], &[], Group::default()).unwrap();
    let board = &project.boards[&document];
    assert_eq!(board.groups[&inner].group, Some(outer), "it stands in the group that both were in");
    assert_eq!(board.round(inner), [inner, outer]);
    assert_eq!(board.all_in(outer).len(), 3);
    assert_eq!(project.whole().put_in(document, &[], &[outer], Some(inner)).err(), Some(Refused::GroupInItself));
    project.there_and_back(|whole| whole.ungroup(document, &[outer]));
    assert_eq!(project.boards[&document].groups[&inner].group, None);
    project.there_and_back(|whole| whole.remove(&[one, two]).unwrap());
    assert!(project.boards[&document].groups.is_empty());
}

#[test]
fn a_group_with_a_place_of_its_own_stays_when_it_is_empty() {
    let mut project = Project::new();
    let (document, blur) = (project.pictures, project.node("blur"));
    let shown = vec![Shown { node: blur.item.id(), setting: "size".into(), other: Map::new() }];
    let (id, _) =
        project.whole().group(document, &[blur.item], &[], Group { home: Some([0, 0, 50, 50]), shown, ..Group::default() }).unwrap();
    drop(project.whole().remove(&[blur]));
    let group = &project.boards[&document].groups[&id];
    assert!(group.shown.is_empty(), "the node it showed is gone");
}

#[test]
fn copies_keep_the_wires_that_come_in() {
    let mut project = Project::new();
    let (document, front) = (project.pictures, project.picture("Front"));
    let (first, second, out) = (project.node("blur"), project.node("blur"), project.node("blur"));
    project.join(front, first, "picture");
    project.join(first, second, "picture");
    project.join(second, out, "picture");
    let (new, _) = project.whole().duplicate(document, &[first.item, second.item], [10, 20]);
    assert_eq!(new.len(), 2);
    let wires = project.whole().wires();
    let into_new: Vec<_> = wires.iter().filter(|wire| new.contains(&wire.to.place.item)).map(|wire| wire.from.place).collect();
    assert!(into_new.contains(&front));
    assert!(into_new.iter().any(|place| new.contains(&place.item)), "the wire between them is copied too");
    assert_eq!(project.whole().wires_into(out)[0].from.place, second, "what goes out stays with the first one");
    assert_eq!(project.boards[&document].nodes[&new[0].id()].at, [10, 20]);
    assert_eq!(project.drawn(front).form, PICTURE);
}
