    use super::*;
    #[test] fn untouched_samples_are_hidden_until_changed() {
        let mut shared = crate::tabs::Shared::default();
        let id = shared.add_texture("checker", 64, 64, crate::tabs::build::starter_checker()); shared.add_texture("brick", 8, 8, vec![9; 256]);
        let items = build_items(&shared, &BuildScene::default(), &HashMap::new(), &[], &[]);
        assert_eq!(apply(&items, &Filter::default()).len(), 1);
        assert_eq!(apply(&items, &Filter { starters: true, ..Default::default() }).len(), 2);
        assert_eq!(count_by_kind(&items, false).0[Kind::Tex.idx()], 1);
        shared.update_texture(id, 64, 64, vec![0; 64 * 64 * 4]);
        assert_eq!(apply(&build_items(&shared, &BuildScene::default(), &HashMap::new(), &[], &[]), &Filter::default()).len(), 2);
    }
