    use super::*;
    #[test] fn groups_take_members_and_a_rename_follows_into_modifiers() {
        let mut o = Object::new(1, "box", ObjKind::Mesh); *o.mesh_mut() = emesh::make_box(1.0, 1.0, 1.0);
        let name = free_name(&o.mesh); o.mesh_mut().groups.push(emesh::VGroup { name: name.clone(), w: vec![] });
        assert_ne!(free_name(&o.mesh), name);
        assign(o.mesh_mut(), 0, &[3, 1, 2].into(), Some(0.5)); assign(o.mesh_mut(), 0, &[2].into(), None);
        assert_eq!(o.mesh.groups[0].w, vec![(1, 0.5), (3, 0.5)]);
        let mut md = Modifier::new(ModKind::new("smooth").unwrap()); md.group = name; o.mods.push(md);
        rename(&mut o, 0, "Top"); assert_eq!((o.mesh.groups[0].name.as_str(), o.mods[0].group.as_str()), ("Top", "Top"));
        let blob = model::encode_mesh(&o.mesh, &[]); let back = model::decode_mesh(&blob, &mut []).unwrap(); assert_eq!(back.groups, o.mesh.groups);
    }
