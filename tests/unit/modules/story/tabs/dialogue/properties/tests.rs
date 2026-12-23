use super::*;
use egui_kittest::Harness;

fn shown(ty: Ty, type_main: bool) -> Harness<'static, DialogueTab> {
    let mut t = DialogueTab::new();
    let mut g = Graph::new("g");
    let n = Node::new(ty, 320.0, 60.0);
    t.sel = n.id.clone();
    g.nodes.push(n);
    t.gid = g.id.clone();
    t.d.graphs.push(g);
    t.type_main = type_main;
    let mut h: Harness<'static, DialogueTab> = Harness::builder()
        .with_size(vec2(320.0, 700.0))
        .with_context_setup(|c| crate::theme::apply(c))
        .build_ui_state(|ui, t: &mut DialogueTab| t.properties(ui), t);
    h.run_steps(3);
    h
}

#[test]
fn a_double_click_gives_the_keyboard_to_the_main_field() {
    for ty in [Ty::Line, Ty::Choice, Ty::Condition, Ty::Set, Ty::Comment] {
        let h = shown(ty, true);
        assert!(h.ctx.memory(|m| m.focused()).is_some(), "{ty:?}");
        assert!(!h.state().type_main);
    }
}

#[test]
fn selecting_a_node_leaves_the_keyboard_alone() {
    assert!(shown(Ty::Line, false).ctx.memory(|m| m.focused()).is_none());
}

#[test]
fn text_is_shortened_by_letters() {
    assert_eq!(trunc("a  b", 5), "a b");
    assert_eq!(trunc("abcdef", 4), "abc…");
}
