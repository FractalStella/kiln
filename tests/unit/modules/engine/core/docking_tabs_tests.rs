use super::*;

#[test]
fn docks_sharing_a_side_show_one_at_a_time_and_remember_which() {
    let mut layout = Layout::default();
    layout.set_side(Dock::Traits, Side::Left);
    assert_eq!(layout.tabs_for(Dock::Parts, &Dock::ALL), None);
    layout.tabbed[Side::Left as usize] = true;
    let (group, front) = layout.tabs_for(Dock::Parts, &Dock::ALL).unwrap();
    assert_eq!((group, front), (vec![Dock::Parts, Dock::Traits], Dock::Parts));
    layout.front[Side::Left as usize] = Dock::Traits.index();
    assert_eq!(layout.tabs_for(Dock::Parts, &Dock::ALL).unwrap().1, Dock::Traits);
    assert_eq!(layout.tabs_for(Dock::Parts, &[Dock::Parts, Dock::Shelf]), None);
    assert_eq!(Layout::from_json(&layout.to_json()), layout);
}
