use super::*;
fn layer(x: i32, y: i32, w: u32, h: u32, a: u8, masks: Vec<std::sync::Arc<Mask>>) -> ImpNode {
    ImpNode::Layer {
        name: "l".into(),
        opacity: 1.0,
        hidden: false,
        blend: Blend::Normal,
        x,
        y,
        w,
        h,
        rgba: [9u8, 9, 9, a].repeat((w * h) as usize),
        masks,
        clip_base: None,
    }
}
#[test]
fn union_of_two_layers_with_a_mask() {
    let m = std::sync::Arc::new(Mask { x: 0, y: 0, w: 2, h: 2, a: vec![255, 0, 255, 0], init: 0 });
    let g = vec![
        layer(0, 0, 2, 2, 128, vec![m]),
        ImpNode::Group {
            name: "g".into(),
            opacity: 1.0,
            hidden: false,
            blend: Blend::Normal,
            isolated: false,
            children: vec![layer(4, 0, 2, 2, 255, vec![])],
        },
    ];
    let Some(ImpNode::Layer { x, y, w, h, rgba, hidden, .. }) = union_alpha(&g, "g") else { panic!() };
    assert!(hidden && (x, y, w, h) == (0, 0, 6, 2));
    let a = |px: usize, py: usize| rgba[(py * 6 + px) * 4 + 3];
    assert_eq!(a(0, 0), 128);
    assert_eq!(a(1, 0), 0);
    assert_eq!(a(4, 1), 255);
    assert_eq!(a(3, 0), 0);
}
#[test]
fn empty_group_gives_nothing() {
    assert!(union_alpha(&[], "g").is_none());
    assert!(
        union_alpha(
            &[ImpNode::Group {
                name: "g".into(),
                opacity: 1.0,
                hidden: true,
                blend: Blend::Normal,
                isolated: false,
                children: vec![layer(0, 0, 1, 1, 255, vec![])]
            }],
            "g"
        )
        .is_none()
    );
}
