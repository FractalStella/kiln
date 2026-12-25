use super::*;
fn sample() -> Dialogue {
    let mut d = Dialogue::default();
    let mut n = 0;
    make_sample(&mut d, &mut |_, _| {
        n += 1;
        n
    });
    d
}
#[test]
fn slugs() {
    assert_eq!(slug_s("Brom the Great!"), "brom_the_great");
    assert_eq!(slug_s("--a--"), "--a--".trim_matches('_'));
    assert_eq!(slug_s("???"), "x");
}
#[test]
fn sample_links_are_real_and_every_node_can_be_reached() {
    let d = sample();
    assert_eq!(d.clone().drop_broken_links(), 0, "every port points at a node of its own graph");
    for g in &d.graphs {
        let mut seen = std::collections::HashSet::from([g.start.clone()]);
        let mut todo = vec![g.start.clone()];
        while let Some(id) = todo.pop() {
            for (_, to) in g.node(&id).unwrap().targets() {
                if seen.insert(to.to_string()) {
                    todo.push(to.to_string());
                }
            }
        }
        for n in g.nodes.iter().filter(|n| n.ty.has_input()) {
            assert!(seen.contains(&n.id), "{}: the {} node {} can never be reached", g.name, n.ty.name(), n.id);
        }
    }
    assert!(d.graphs.iter().all(|g| g.node(&g.start).is_some_and(|n| n.ty == Ty::Start)), "each graph starts at its Start node");
}
#[test]
fn ports_roundtrip() {
    let mut n = Node::new(Ty::Choice, 0.0, 0.0);
    n.set_port("o1", "abc");
    assert_eq!(n.port_target("o1"), "abc");
    assert_eq!(n.targets().collect::<Vec<_>>(), vec![(1, "abc")]);
    let mut c = Node::new(Ty::Condition, 0.0, 0.0);
    c.set_port("f", "z");
    assert_eq!(c.port_target("f"), "z");
}
#[test]
fn remove_cuts_wires() {
    let mut g = Graph::new("t");
    let a = Node::new(Ty::Line, 0.0, 0.0);
    let id = a.id.clone();
    g.nodes.push(a);
    let s = g.start.clone();
    g.node_mut(&s).unwrap().next = id.clone();
    g.remove_node(&id);
    assert_eq!(g.nodes.len(), 1);
    assert_eq!(g.nodes[0].next, "");
    g.remove_node(&s);
    assert_eq!(g.nodes.len(), 1);
}
#[test]
fn kdlg_shape() {
    let d = sample();
    let v = to_kdlg(&d, "story", &|_| true);
    assert_eq!(v["kiln"], "story/dialogue");
    assert_eq!(v["graphs"][0]["nodes"].as_object().unwrap().len(), 16, "comments are not exported");
    assert_eq!(v["characters"][0]["portraits"]["angry"], "portraits/brom_angry.png");
    assert_eq!(v["variables"][1]["default"], false);
    assert_eq!(v["variables"][0]["default"], 10);
    let s = kdlg_text(&v);
    assert!(s.starts_with("{\n  \"kiln\": \"story/dialogue\",\n  \"format\": 1,\n"), "{}", &s[..80]);
    let set = d.graphs[0].nodes.iter().find(|n| n.ty == Ty::Random).unwrap();
    let nv = &v["graphs"][0]["nodes"][&set.id];
    assert_eq!(nv["outs"][1]["weight"], 2);
    assert!(kdlg_text(nv).contains("\"weight\": 2"));
}
#[test]
fn layout_places_columns() {
    let mut d = sample();
    let g = &mut d.graphs[0];
    auto_layout(g, &|_| (244.0, 100.0));
    let s = g.node(&g.start.clone()).unwrap();
    assert_eq!((s.x, s.y), (40.0, 40.0));
    let l = g.node(&s.next).unwrap();
    assert_eq!(l.x, 330.0);
}
#[test]
fn project_serde_roundtrip() {
    let d = sample();
    let s = serde_json::to_string(&d).unwrap();
    let back: Dialogue = serde_json::from_str(&s).unwrap();
    assert_eq!(d, back);
    let v: Var = serde_json::from_str(r#"{"name":"a","type":"bool","default":true}"#).unwrap();
    assert_eq!(v.default, "true");
}
#[test]
fn a_child_sits_under_its_line_until_the_wire_goes() {
    let mut g = Graph::new("t");
    let mut line = Node::new(Ty::Line, 100.0, 50.0);
    let choice = Node::new(Ty::Choice, 900.0, 900.0);
    let (l, c) = (line.id.clone(), choice.id.clone());
    line.next = c.clone();
    g.nodes.push(line);
    g.nodes.push(choice);
    g.node_mut(&c).unwrap().parent = l.clone();
    assert!(dock(&mut g, &|_| 120.0));
    assert_eq!((g.node(&c).unwrap().x, g.node(&c).unwrap().y), (100.0, 180.0));
    assert_eq!(children(&g, &l), vec![c.clone()]);
    let d = Dialogue::default();
    assert_eq!(asked_by(&d, &g, &c).unwrap().1.id, l);
    g.node_mut(&l).unwrap().next.clear();
    dock(&mut g, &|_| 120.0);
    assert!(g.node(&c).unwrap().parent.is_empty());
}
#[test]
fn face_is_opaque() {
    let p = face_pixels(&Face { bg: "#3b3f4a", skin: "#d9a679", hair: "#5a3a1e", mood: "angry", helmet: true, beard: true });
    assert_eq!(p.len(), 4096);
    assert!(p.chunks(4).all(|c| c[3] == 255));
}

#[test]
fn links_to_missing_nodes_are_cleared_on_open() {
    let mut d = Dialogue::default();
    let mut g = Graph::new("Intro");
    let mut line = Node::new(Ty::Line, 0.0, 0.0);
    line.next = "gone".into();
    let start = g.start.clone();
    g.node_mut(&start).unwrap().next = line.id.clone();
    g.nodes.push(line);
    d.graphs.push(g);
    assert_eq!(d.drop_broken_links(), 1);
    assert_eq!(d.graphs[0].nodes[1].next, "");
    assert!(!d.graphs[0].nodes[0].next.is_empty());
}

#[test]
fn portraits_whose_names_look_the_same_as_files_get_a_path_each() {
    let mut d = Dialogue::default();
    for name in ["アキ", "ユキ", "Bo"] {
        let mut c = Character::new(name, "#ffffff");
        c.portraits = vec![Portrait { name: "happy".into(), tex: None }];
        d.characters.push(c);
    }
    assert_eq!(portrait_paths(&d).concat(), ["portraits/x_happy.png", "portraits/x_happy_2.png", "portraits/bo_happy.png"]);
}
