#[test]
fn templates_build() {
    for (id, _, _) in super::ALL {
        let d = super::build(id);
        assert!(!d.objs.is_empty(), "{id}");
    }
    let k = super::build("kanban");
    assert_eq!(k.members(k.objs[0].id).len(), 3);
}
