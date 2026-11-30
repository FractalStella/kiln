use super::*;
#[test]
fn connectors_follow_their_anchors() {
    let mut d = Doc::default();
    let a = d.push(shape(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 60.0)), Form::Rect));
    let b = d.push(shape(Rect::from_min_size(pos2(300.0, 0.0), vec2(100.0, 60.0)), Form::Ellipse));
    let c = d.link(End::on(a, Side::Auto), End::on(b, Side::Auto), false);
    let c = d.conn(c).unwrap().clone();
    let p = d.path(&c);
    assert_eq!(p.first().copied().map(|p| (p.x.round(), p.y.round())), Some((100.0, 30.0)));
    assert_eq!(p.last().copied().map(|p| (p.x.round(), p.y.round())), Some((300.0, 30.0)));
    d.translate(&[b], vec2(-300.0, 200.0));
    let p = d.path(&c);
    assert_eq!(p.first().map(|p| (p.x.round(), p.y.round())), Some((50.0, 60.0)));
    assert_eq!(p.last().map(|p| (p.x.round(), p.y.round())), Some((50.0, 200.0)));
    let mut c2 = c.clone();
    c2.a.side = Side::Right;
    d.get_mut(a).unwrap().rot = std::f32::consts::FRAC_PI_2;
    let p = d.path(&c2);
    let s = p[0];
    assert!((s.x - 50.0).abs() < 0.5 && (s.y - 80.0).abs() < 0.5, "{s:?}");
    let o = shape(Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0)), Form::Triangle);
    let (p, _) = o.anchor(Side::Right);
    assert!((p.x - 75.0).abs() < 0.5 && (p.y - 50.0).abs() < 0.5, "{p:?}");
    let mut e = c.clone();
    e.route = Route::Elbow;
    d.translate(&[b], vec2(200.0, 0.0));
    let p = d.path(&e);
    assert!(p.windows(2).all(|w| (w[0].x - w[1].x).abs() < 0.01 || (w[0].y - w[1].y).abs() < 0.01), "{p:?}");
    let f = d.link(End::on(a, Side::Auto), End::at(pos2(-200.0, 0.0)), false);
    d.translate(&[a], vec2(10.0, 0.0));
    assert_eq!(d.conn(f).unwrap().b.x, -190.0);
    d.remove(&[a]);
    assert!(d.conn(f).is_none() && d.conns.len() == 0);
}
#[test]
fn frames_contain_and_carry() {
    let mut d = Doc::default();
    let f = d.push(frame(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0)), "Frame"));
    let s = d.push(sticky(pos2(100.0, 100.0), PALETTE[3].1));
    let out = d.push(sticky(pos2(600.0, 100.0), PALETTE[3].1));
    assert_eq!((d.get(s).unwrap().frame, d.get(out).unwrap().frame), (f, 0));
    let moving = d.carried(&[f]);
    assert!(moving.contains(&s) && !moving.contains(&out));
    d.translate(&moving, vec2(50.0, 0.0));
    assert_eq!(d.get(s).unwrap().x, 70.0);
    d.translate(&[out], vec2(-450.0, 0.0));
    d.translate(&[s], vec2(0.0, 900.0));
    d.reparent(&[out, s]);
    assert_eq!((d.get(s).unwrap().frame, d.get(out).unwrap().frame), (0, f));
    d.get_mut(f).unwrap().h = 1200.0;
    d.adopt(f);
    assert_eq!(d.get(s).unwrap().frame, f);
    let n = d.objs.len();
    let clip = d.extract(&[f]);
    let new = d.paste(&clip, vec2(1000.0, 0.0));
    assert_eq!(d.objs.len(), n * 2);
    let nf = new.iter().copied().find(|i| d.get(*i).unwrap().kind == Kind::Frame).unwrap();
    assert_eq!(d.members(nf).len(), 2);
    d.remove(&[f]);
    assert_eq!(d.objs.len(), 3);
}
#[test]
fn old_files_migrate() {
    let old = br#"{"items":[{"id":1,"x":10.0,"y":20.0,"w":170.0,"h":54.0,"text":"Root","kind":1,"color":0},{"id":2,"x":200.0,"y":20.0,"w":170.0,"h":54.0,"text":"Child","kind":0,"color":1},{"id":3,"x":0.0,"y":300.0,"w":160.0,"h":64.0,"text":"Loose","kind":0,"color":1},{"id":4,"x":0.0,"y":400.0,"w":160.0,"h":64.0,"text":"T","kind":4,"color":0}],"links":[{"a":1,"b":2}],"next":4}"#;
    let d = Doc::load(old).unwrap();
    assert_eq!(d.version, VERSION);
    assert!(d.items.is_empty() && d.links.is_empty());
    let k = |id: u32| d.get(id).unwrap().kind;
    assert_eq!((k(1), k(2), k(3), k(4)), (Kind::Shape, Kind::Node, Kind::Sticky, Kind::Text));
    assert_eq!(d.get(2).unwrap().fill, [176, 122, 40, 255]);
    assert_eq!(d.conns.len(), 1);
    assert!(d.conns[0].tree && d.next > 4);
    assert_eq!(d.children(1), vec![2]);
    assert_eq!(d.outline(), "- Root\n  - Child\n");
    let s = serde_json::to_string(&d).unwrap();
    assert!(!s.contains("\"items\""));
    assert_eq!(Doc::load(s.as_bytes()).unwrap(), d);
}
#[test]
fn outline_round_trip_and_tidy() {
    let src = "- Game\n  - Art\n    - Sprites\n  - Code\n- Later\n";
    let mut d = Doc::default();
    let ids = d.import_outline(src, pos2(0.0, 0.0));
    assert_eq!((ids.len(), d.conns.len()), (5, 3));
    assert_eq!(d.outline(), src);
    let at = |t: &str| d.objs.iter().find(|o| o.text == t).unwrap().clone();
    assert!(at("Art").x > at("Game").x + at("Game").w && at("Sprites").x > at("Art").x);
    assert!(at("Code").y > at("Art").y && at("Later").y > at("Code").y);
    let mid = (at("Art").center().y + at("Code").center().y) * 0.5;
    assert!((at("Game").center().y - mid).abs() < 1.0);
}
#[test]
fn groups_order_align() {
    let mut d = Doc::default();
    let ids: Vec<u32> = (0..3).map(|i| d.push(sticky(pos2(i as f32 * 300.0, i as f32 * 40.0), PALETTE[3].1))).collect();
    d.group(&ids[..2]);
    assert_eq!(d.with_groups(&[ids[0]]).len(), 2);
    d.ungroup(&ids);
    assert_eq!(d.with_groups(&[ids[0]]).len(), 1);
    d.reorder(&[ids[0]], 2);
    assert_eq!(d.objs.last().unwrap().id, ids[0]);
    d.reorder(&[ids[0]], -1);
    assert_eq!(d.objs[1].id, ids[0]);
    d.align(&ids, 3);
    assert!(ids.iter().all(|i| d.get(*i).unwrap().y == d.get(ids[0]).unwrap().y));
    d.get_mut(ids[1]).unwrap().x = 100.0;
    d.distribute(&ids, false);
    let xs: Vec<f32> = ids.iter().map(|i| d.get(*i).unwrap().x).collect();
    assert!(((xs[1] - xs[0]) - (xs[2] - xs[1])).abs() < 0.01);
}
