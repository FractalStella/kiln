//! Tests of saving, of checking each field, of two people on one board, and of templates.

mod common;

use std::sync::LazyLock;

use common::{PICTURE, Project, from_first, picture_kinds};
use kiln_nodes::board::{Board, Canvas, Comment, Group, Node, Place, Shown, Standing};
use kiln_nodes::fields::Field;
use kiln_nodes::id::Id;
use kiln_nodes::kind::Kinds;
use kiln_nodes::merge::merge;
use kiln_nodes::save::{
    CANVAS_FIELDS, COMMENT_FIELDS, DOCUMENT_FIELDS, FROM_FIELDS, GROUP_FIELDS, NODE_FIELDS, read, read_from, reads_back, write, write_from,
};
use kiln_nodes::templates::{self, At, Making, Ready};
use kiln_nodes::wires::{Dot, From, Took};
use serde_json::{Map, Value, json};

/// What a file has, with the fields of each.
const LISTS: [(&str, &[Field]); 5] = [
    ("canvases", CANVAS_FIELDS),
    ("nodes", NODE_FIELDS),
    ("comments", COMMENT_FIELDS),
    ("groups", GROUP_FIELDS),
    ("documents", DOCUMENT_FIELDS),
];

/// A board on which every field is something else than at the start.
fn full() -> Board {
    let mut board = Board::new(Id::random(), picture_kinds());
    let [canvas, node, other, group, outer] = [(); 5].map(|()| Id::random());
    let own = From { place: Place::canvas(board.id, canvas), dot: Dot::new("whole") };
    let far = From { place: Place::node(Id::random(), Id::random()), dot: Dot::of("layer", Id::random()) };
    board.canvases.insert(canvas, Canvas { name: "Front".into(), at: [1, -2], group: Some(group), other: map(json!({"size": [4, 4]})) });
    let blur = Node {
        kind: "blur".into(),
        at: [3, 4],
        width: Some(50),
        settings: map(json!({"size": 12.5, "edge": "hard", "tint": "#0102ff", "of_a_newer_kiln": [1]})),
        takes: [("picture".into(), Took::One(own.clone()))].into(),
        text: "Hi".into(),
        folded: true,
        group: Some(group),
        other: map(json!({"glow": true})),
    };
    board.nodes.insert(node, blur);
    let wires = vec![(Id::random(), far), (Id::random(), own)];
    board.nodes.insert(other, Node { kind: "stack".into(), takes: [("pictures".into(), Took::Many(wires))].into(), ..Node::default() });
    let note = Comment { text: "Later".into(), at: [5, 6], size: [7, 8], group: Some(group), other: map(json!({"bold": true})) };
    board.comments.insert(Id::random(), note);
    let shown = vec![Shown { node, setting: "size".into(), other: Map::new() }];
    let inner = Group {
        name: "Hero".into(),
        colour: 3,
        home: Some([1, 2, 3, 4]),
        shown,
        group: Some(outer),
        module: None,
        other: map(json!({"x": 1})),
    };
    board.groups = [(group, inner), (outer, Group { name: "All".into(), module: Some("paint".into()), ..Group::default() })].into();
    let standing = Standing { at: [9, -9], group: Some(outer), other: map(json!({"locked": true})) };
    board.documents.insert(Id::random(), standing);
    board
}

fn map(value: Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

/// The item of a list that has the field, to break it.
fn item<'a>(file: &'a mut Map<String, Value>, list: &str, key: &str) -> &'a mut Map<String, Value> {
    let items = file[list].as_array_mut().unwrap().iter_mut().map(|item| item.as_object_mut().unwrap());
    items.into_iter().find(|item| item.contains_key(key)).unwrap_or_else(|| panic!("no item of {list} has {key}"))
}

#[test]
fn a_board_reads_back_from_its_text() {
    let board = full();
    let text = serde_json::to_string(&write(&board)).unwrap();
    assert!(reads_back(&board, &serde_json::from_str(&text).unwrap()));
    assert!(!reads_back(&board, &write(&full())));
}

#[test]
fn what_is_as_at_the_start_is_not_written() {
    let mut board = Board::new(Id::random(), picture_kinds());
    assert!(write(&board).is_empty());
    let id = Id::random();
    board.nodes.insert(id, Node { kind: "blur".into(), ..Node::default() });
    assert_eq!(Value::from(write(&board)), json!({"nodes": [{"id": id.to_string(), "kind": "blur"}]}));
}

#[test]
fn every_field_that_is_written_is_in_its_list() {
    let file = write(&full());
    let newer = ["size", "glow", "x", "bold", "locked"];
    for (list, fields) in LISTS {
        let items = file[list].as_array().unwrap();
        let keys: Vec<_> = items.iter().flat_map(|item| item.as_object().unwrap().keys()).collect();
        for key in &keys {
            assert!(fields.iter().any(|field| field.key == *key) || newer.contains(&key.as_str()), "{list}: {key} is in no list");
        }
        for field in fields {
            assert!(keys.iter().any(|key| *key == field.key), "{list}: {} is never written", field.key);
        }
    }
}

#[test]
fn each_field_that_is_broken_is_told() {
    for (list, field) in LISTS.into_iter().flat_map(|(list, fields)| fields.iter().map(move |field| (list, field))) {
        let board = full();
        let mut file = write(&board);
        // No field holds a list with this in it, or only that.
        item(&mut file, list, field.key).insert(field.key.into(), json!([{"wrong": true}]));
        let read = read(board.id, board.kinds.clone(), &file);
        assert!(!read.wrongs.is_empty(), "{list}: a wrong {} is not told", field.key);
        assert!(read.wrongs[0].says.contains(field.key), "{list}: {} does not name {}", read.wrongs[0], field.key);
    }
}

#[test]
fn a_wrong_setting_is_named_with_its_limit() {
    let board = full();
    let mut file = write(&board);
    item(&mut file, "nodes", "settings")["settings"]["size"] = json!(300);
    let read = read(board.id, board.kinds, &file);
    assert_eq!(read.wrongs[0].to_string(), "Blur: size is 300, the most is 100. The usual value is used");
    let blur = read.board.nodes.values().find(|node| node.kind == "blur").unwrap();
    assert!(!blur.settings.contains_key("size"));
    assert_eq!(blur.settings["of_a_newer_kiln"], json!([1]), "what is not known stays");
}

#[test]
fn an_id_that_is_there_twice_gets_a_new_one() {
    let board = full();
    let mut file = write(&board);
    let twice = file["canvases"][0].clone();
    file["canvases"].as_array_mut().unwrap().push(twice);
    let read = read(board.id, board.kinds, &file);
    assert_eq!((read.board.canvases.len(), read.wrongs.len()), (2, 1));
}

#[test]
fn a_kind_that_is_not_known_is_kept_whole() {
    let id = Id::random();
    let wire = json!({"node": Id::random().to_string(), "document": Id::random().to_string(), "dot": "x"});
    let node = json!({"id": id.to_string(), "kind": "of_a_newer_kiln", "settings": {"a": {"b": 1}}, "takes": {"in": wire}});
    let file = map(json!({ "nodes": [node] }));
    let read = read(Id::random(), picture_kinds(), &file);
    assert!(read.wrongs.is_empty() && read.mended.is_empty());
    assert_eq!(write(&read.board), file);
}

#[test]
fn links_to_what_is_gone_are_mended() {
    let board = full();
    let mut file = write(&board);
    file.shift_remove("canvases");
    let removed = file["groups"].as_array_mut().unwrap();
    removed.retain(|group| group["name"] != "All");
    let read = read(board.id, board.kinds, &file);
    assert!(read.wrongs.is_empty());
    let sources: Vec<_> = read.board.nodes.values().flat_map(|node| node.takes.values().flat_map(Took::wires)).collect();
    assert_eq!(sources.len(), 1, "only the wire from another document stays");
    assert!(read.board.groups.values().all(|group| group.group.is_none()));
    assert!(!read.mended.is_empty());
}

#[test]
fn groups_in_a_circle_come_apart() {
    let [a, b, inside] = [(); 3].map(|()| Id::random().to_string());
    let groups = json!([{"id": a, "group": b}, {"id": b, "group": a}, {"id": inside, "group": a}]);
    let read = read(Id::random(), picture_kinds(), &map(json!({ "groups": groups })));
    assert_eq!(read.mended.len(), 1);
    assert_eq!(read.board.groups.values().filter(|group| group.group.is_none()).count(), 1);
}

#[test]
fn where_a_wire_comes_from_is_short_and_checked() {
    let (own, canvas) = (Id::random(), Id::random());
    let from = From { place: Place::canvas(own, canvas), dot: Dot::new("whole") };
    assert_eq!(Value::from(write_from(&from, own)), json!({"canvas": canvas.to_string()}));
    let far = write_from(&from, Id::random());
    assert_eq!(read_from(&far.into(), Id::random()), Ok(from));
    let wrong = [json!({}), json!({"canvas": 1}), json!({"canvas": canvas, "node": canvas}), json!("x")];
    for wrong in wrong {
        assert!(read_from(&wrong, own).is_err(), "{wrong}");
    }
    assert!(FROM_FIELDS.iter().all(|field| field.key != "id"), "a wire among many adds its own id");
}

/// Merges what two people made of a board.
fn merged(base: &Board, mine: &Board, theirs: &Board) -> (Board, Vec<String>, Vec<String>) {
    let merged = merge(&write(base), &write(mine), &write(theirs));
    let read = read(base.id, base.kinds.clone(), &merged.file);
    assert!(read.wrongs.is_empty(), "{:?}", read.wrongs);
    (read.board, merged.clashes, merged.kept)
}

#[test]
fn two_people_on_one_board() {
    let base = full();
    let node = *base.nodes.iter().find(|(_, node)| node.kind == "blur").unwrap().0;
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    mine.nodes.insert(Id::random(), Node { kind: "blur".into(), ..Node::default() });
    theirs.nodes.insert(Id::random(), Node { kind: "stack".into(), ..Node::default() });
    mine.nodes.get_mut(&node).unwrap().settings.insert("size".into(), json!(20));
    theirs.nodes.get_mut(&node).unwrap().settings.insert("wrap".into(), json!(true));
    mine.nodes.get_mut(&node).unwrap().at = [9, 4];
    theirs.nodes.get_mut(&node).unwrap().at = [3, 99];
    let (both, clashes, kept) = merged(&base, &mine, &theirs);
    assert_eq!((clashes, kept), (vec![], vec![]));
    assert_eq!(both.nodes.len(), base.nodes.len() + 2);
    let both = &both.nodes[&node];
    assert_eq!((&both.settings["size"], &both.settings["wrap"], both.at), (&json!(20), &json!(true), [9, 4]));
}

#[test]
fn the_same_setting_is_asked_about_and_the_same_place_is_not() {
    let base = full();
    let node = *base.nodes.iter().find(|(_, node)| node.kind == "blur").unwrap().0;
    let with = |size: f64, left: i32| {
        let mut board = base.clone();
        let node = board.nodes.get_mut(&node).unwrap();
        node.settings.insert("size".into(), json!(size));
        node.at = [left, 0];
        board
    };
    let (both, clashes, _) = merged(&base, &with(20.0, 1), &with(30.0, 2));
    assert_eq!(clashes, [format!("nodes/{node}/settings/size")]);
    assert_eq!((&both.nodes[&node].settings["size"], both.nodes[&node].at), (&json!(20.0), [1, 0]));
    let (at_start, _, _) = merged(&base, &with(20.0, 0), &with(20.0, 5));
    assert_eq!(at_start.nodes[&node].at, [0, 0], "also when mine is not written");
}

#[test]
fn a_wire_that_both_changed_is_never_half_of_each() {
    let base = full();
    let node = *base.nodes.iter().find(|(_, node)| node.kind == "blur").unwrap().0;
    let with = |place: Place| {
        let mut board = base.clone();
        board.nodes.get_mut(&node).unwrap().takes.insert("picture".into(), Took::One(from_first(place)));
        board
    };
    let (far, near) =
        (Place::canvas(Id::random(), Id::random()), Place::node(base.id, *base.nodes.keys().find(|id| **id != node).unwrap()));
    let (both, clashes, _) = merged(&base, &with(far), &with(near));
    assert_eq!(clashes, [format!("nodes/{node}/takes/picture")]);
    assert_eq!(both.nodes[&node].takes["picture"], Took::One(from_first(far)));
}

#[test]
fn what_one_deleted_and_the_other_changed_stays() {
    let base = full();
    let node = *base.nodes.iter().find(|(_, node)| node.kind == "blur").unwrap().0;
    let (mut without, mut changed) = (base.clone(), base.clone());
    without.nodes.remove(&node);
    changed.nodes.get_mut(&node).unwrap().text = "Changed".into();
    for (mine, theirs) in [(&without, &changed), (&changed, &without)] {
        let (both, clashes, kept) = merged(&base, mine, theirs);
        assert_eq!((both.nodes[&node].text.as_str(), clashes, kept), ("Changed", vec![], vec![format!("nodes/{node}")]));
    }
    let (both, _, kept) = merged(&base, &without, &base);
    assert!(!both.nodes.contains_key(&node) && kept.is_empty(), "nobody changed it");
}

#[test]
fn removing_the_last_one_is_no_change_of_the_whole_list() {
    let mut base = full();
    base.nodes.retain(|_, node| node.kind == "blur");
    let node = *base.nodes.keys().next().unwrap();
    base.nodes.get_mut(&node).unwrap().settings = map(json!({"size": 20}));
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    mine.nodes.get_mut(&node).unwrap().settings.clear();
    theirs.nodes.get_mut(&node).unwrap().settings.insert("wrap".into(), json!(true));
    let (both, clashes, _) = merged(&base, &mine, &theirs);
    assert_eq!((&both.nodes[&node].settings, clashes), (&map(json!({"wrap": true})), vec![]));
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    mine.nodes.clear();
    let new = Id::random();
    theirs.nodes.insert(new, Node { kind: "stack".into(), ..Node::default() });
    mine.groups.values_mut().chain(base.groups.values_mut()).chain(theirs.groups.values_mut()).for_each(|group| group.shown.clear());
    let (both, clashes, _) = merged(&base, &mine, &theirs);
    assert_eq!((both.nodes.keys().copied().collect::<Vec<_>>(), clashes), (vec![new], vec![]));
}

#[test]
fn one_wrong_wire_leaves_the_others() {
    let board = full();
    let mut file = write(&board);
    let stack = file["nodes"].as_array_mut().unwrap().iter_mut().find(|node| node["kind"] == "stack").unwrap();
    stack["takes"]["pictures"][0]["dot"] = json!(5);
    stack["takes"]["pictures"][1]["of_a_newer_kiln"] = json!(5);
    let read = read(board.id, board.kinds, &file);
    let stack = read.board.nodes.values().find(|node| node.kind == "stack").unwrap();
    assert_eq!((stack.takes["pictures"].wires().count(), read.wrongs.len()), (1, 2));
}

#[test]
fn a_loop_that_two_people_made_is_cut_once() {
    let mut project = Project::new();
    let (front, back, blur) = (project.picture("Front"), project.picture("Back"), project.node("blur"));
    project.join(front, back, "layer");
    project.join(back, blur, "picture");
    // As it is after merging the work of someone who joined them the other way round.
    let layer = common::Layer { id: Id::random(), from: from_first(blur), on_top: String::new(), is_guide: false };
    project.drawn(front).layers.push(layer);
    let told = project.whole().mend();
    assert_eq!((told.len(), project.whole().wires().len()), (1, 2));
    assert!(project.whole().mend().is_empty());
}

#[test]
fn a_wire_that_does_not_fit_is_cut() {
    let mut project = Project::new();
    let (hero, blur) = (project.shape("Hero"), project.node("blur"));
    let board = project.boards.get_mut(&blur.document).unwrap();
    let takes = &mut board.nodes.get_mut(&blur.item.id()).unwrap().takes;
    takes.insert("picture".into(), Took::One(from_first(hero)));
    takes.insert("of_a_newer_kiln".into(), Took::One(from_first(hero)));
    assert_eq!(project.whole().mend(), ["Blur does not take what Hero gives: the wire is cut"]);
    assert_eq!(project.whole().wires_into(blur).len(), 1, "a dot that is not known stays");
}

#[test]
fn a_template_is_put_down_again_with_its_wires() {
    let mut project = Project::new();
    let (document, front, back) = (project.pictures, project.picture("Front"), project.picture("Back"));
    let (first, second, stack) = (project.node("blur"), project.node("blur"), project.node("stack"));
    project.join(front, first, "picture");
    project.join(front, second, "picture");
    project.join(first, stack, "pictures");
    project.join(second, stack, "pictures");
    project.join(stack, back, "layer");
    drop(project.whole().set(first, "size", json!(30)).unwrap());
    drop(project.whole().put_at(&[(first, [100, 50]), (second, [100, 150]), (stack, [300, 100])]));
    let items = [front.item, first.item, second.item, stack.item];
    let (group, _) = project.whole().group(document, &items, &[], Group { name: "Glow".into(), ..Group::default() }).unwrap();
    let template = project.whole().template(document, group).unwrap();
    let folder = tempfile::tempdir().unwrap();
    templates::save(folder.path(), &template).unwrap();
    templates::save(folder.path(), &template).unwrap();
    let list = templates::list(folder.path(), &picture_kinds());
    assert_eq!(list.len(), 1, "it takes the place of the one with its name");
    let template = &list[0].1;
    assert_eq!((template.name.as_str(), template.board().nodes.len()), ("Glow", 3), "the canvas stays behind");
    let before = project.seen();
    let (put, mut change) = project.whole().put_template(document, template, [1000, 1000], 2.0);
    let feeds = template.takes(&PICTURE);
    assert_eq!(feeds.len(), 2, "one wire fed both");
    change.and(project.whole().feed_template(&from_first(back), &feeds, &put));
    let out = template.gives(|form| *form == PICTURE).unwrap();
    let new_stack = put[&out.node];
    assert_eq!(project.whole().wires_into(new_stack).len(), 2);
    assert_eq!(project.whole().node(new_stack).unwrap().at, [1400, 1100]);
    let sizes: Vec<_> =
        put.values().filter_map(|place| project.boards[&document].nodes[&place.item.id()].settings.get("size").cloned()).collect();
    assert_eq!(sizes, [json!(30)]);
    kiln_undo::Step::undo(&mut change, &mut project.whole());
    assert_eq!(project.seen(), before);
}

/// Two blurs of one picture on each other.
fn ready() -> &'static [Ready] {
    static ALL: LazyLock<Vec<Ready>> = LazyLock::new(|| {
        let mut making = Making::new(picture_kinds());
        let at = |node: Id, dot: &str| At { node, dot: dot.into() };
        let stack = making.node("stack", [300, 50], &[]);
        for (row, size) in [(0, 20), (100, 30)] {
            let blur = making.node("blur", [0, row], &[("size", json!(size))]);
            making.feed(at(blur, "picture"));
            making.join(at(blur, "picture"), at(stack, "pictures"));
        }
        vec![Ready { template: making.done("Twice").unwrap(), icon: "Blend", what: "Blurred twice", also: "" }]
    });
    &ALL
}

#[test]
fn a_template_of_a_module_is_put_down_as_one_of_the_user() {
    let kinds = Kinds::new(&[], &[]).with_templates(ready);
    let template = &kinds.templates()[0].template;
    assert_eq!((template.name.as_str(), template.board().nodes.len(), template.takes(&PICTURE).len()), ("Twice", 3, 2));
    let mut project = Project::new();
    let (document, front) = (project.pictures, project.picture("Front"));
    let (put, _) = project.whole().put_template(document, template, [10, 20], 1.0);
    drop(project.whole().feed_template(&from_first(front), &template.takes(&PICTURE), &put));
    let stack = put[&template.gives(|form| *form == PICTURE).unwrap().node];
    let wires = project.whole().wires_into(stack);
    assert_eq!((wires.len(), project.boards[&document].groups.len()), (2, 1));
    for wire in wires {
        assert_eq!(project.whole().wires_into(wire.from.place)[0].from.place, front);
    }
    assert!(picture_kinds().templates().is_empty(), "a module need not have any");
}

#[test]
fn damaged_and_newer_templates_are_left_alone() {
    let folder = tempfile::tempdir().unwrap();
    let node = json!({"id": Id::random().to_string(), "kind": "blur"});
    let files = [
        ("newer.json", json!({"format": 99, "name": "Newer", "nodes": [node]}).to_string()),
        ("damaged.json", "{".into()),
        ("empty.json", json!({"format": 1, "name": "Empty"}).to_string()),
        ("right.json", json!({"format": 1, "name": "Right", "nodes": [node]}).to_string()),
    ];
    for (name, text) in files {
        std::fs::write(folder.path().join(name), text).unwrap();
    }
    let names: Vec<_> = templates::list(folder.path(), &picture_kinds()).into_iter().map(|(_, template)| template.name).collect();
    assert_eq!(names, ["Right"]);
    templates::remove(&folder.path().join("right.json")).unwrap();
    assert!(templates::list(folder.path(), &picture_kinds()).is_empty());
}
