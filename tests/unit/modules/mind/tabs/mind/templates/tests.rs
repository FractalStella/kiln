#[test]
fn every_template_points_only_at_its_own_objects() {
    for (id, _, _) in super::ALL {
        let d = super::build(id);
        assert!(!d.objs.is_empty(), "{id} is empty");
        let ids: std::collections::HashSet<u32> = d.objs.iter().map(|o| o.id).collect();
        assert_eq!(ids.len(), d.objs.len(), "{id}: two objects share an id");
        for c in &d.conns {
            for end in [&c.a, &c.b] {
                // 0 is a loose end at x, y.
                assert!(end.obj == 0 || ids.contains(&end.obj), "{id}: link {} ends at a missing object {}", c.id, end.obj);
            }
        }
        for o in &d.objs {
            assert!(o.frame == 0 || ids.contains(&o.frame), "{id}: object {} sits in a missing frame {}", o.id, o.frame);
        }
    }
    let k = super::build("kanban");
    assert_eq!(k.members(k.objs[0].id).len(), 3, "the first kanban column holds its three cards");
}
