    use super::*;
    fn stage(v: &[Stage], name: &str) -> Stage { v.iter().find(|s| s.name == name).unwrap().clone() }
    #[test] fn a_fresh_box_is_a_good_shape_with_work_still_to_do() {
        let mut s = BuildScene::default(); let id = s.add_mesh_object("Box", emesh::make_box(1.0, 1.0, 1.0));
        let v = check(&s, id).unwrap(); assert_eq!(v.iter().map(|s| s.name).collect::<Vec<_>>(), ["Shape", "UVs", "Material", "Rig", "Motion", "Game"]);
        assert_eq!(stage(&v, "Shape").mark, Mark::Done); assert_eq!(stage(&v, "UVs").mark, Mark::Later); assert_eq!(stage(&v, "Rig").acts, vec![Act::BoneTool]); assert_eq!(stage(&v, "Motion").mark, Mark::Later);
    }
    #[test] fn real_faults_are_found_and_named() {
        let mut s = BuildScene::default(); let mut m = emesh::make_box(1.0, 1.0, 1.0); let all: Vec<usize> = (0..6).collect(); emesh::flip_faces(&mut m, &all);
        assert!(inside_out(&m)); let first = m.verts[0]; m.verts.push(first); assert_eq!(doubles(&m), 1);
        let id = s.add_mesh_object("Bad", m); s.obj_mut(id).unwrap().scl = [1.0, 2.0, 1.0];
        let shape = stage(&check(&s, id).unwrap(), "Shape"); assert_eq!(shape.mark, Mark::Fix);
        assert_eq!(shape.acts, vec![Act::ApplyScale, Act::Outward, Act::MergeDoubles]);
        assert!(check(&s, 999).is_none());
    }
