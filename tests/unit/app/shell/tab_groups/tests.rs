    use super::*;
    fn s(v: &[&str]) -> Vec<String> { v.iter().map(|x| x.to_string()).collect() }
    #[test] fn tabs_are_dragged_grouped_and_stay_together() {
        let mut order = s(&["a", "b", "c", "d"]); let mut g = vec![];
        apply(&mut order, &mut g, &TabOp::Drop { tab: "d".into(), before: Some("a".into()), onto_group: None }); assert_eq!(order, s(&["d", "a", "b", "c"]));
        apply(&mut order, &mut g, &TabOp::NewGroup("a".into())); apply(&mut order, &mut g, &TabOp::JoinGroup("c".into(), 0)); assert_eq!(order, s(&["d", "a", "c", "b"]));
        apply(&mut order, &mut g, &TabOp::Drop { tab: "b".into(), before: Some("c".into()), onto_group: None }); assert_eq!((order.clone(), g[0].members.len()), (s(&["d", "a", "b", "c"]), 3), "dropped between two members, it joins");
        apply(&mut order, &mut g, &TabOp::Drop { tab: "b".into(), before: None, onto_group: None }); assert_eq!((order.clone(), g[0].members.clone()), (s(&["d", "a", "c", "b"]), s(&["a", "c"])));
        apply(&mut order, &mut g, &TabOp::Leave("a".into())); assert_eq!(order, s(&["d", "c", "a", "b"]));
        assert_eq!(apply(&mut order, &mut g, &TabOp::CloseRight("c".into())), s(&["a", "b"])); assert_eq!(apply(&mut order, &mut g, &TabOp::CloseGroup(0)), s(&["c"]));
        apply(&mut order, &mut g, &TabOp::Leave("c".into())); assert!(g.is_empty());
    }
