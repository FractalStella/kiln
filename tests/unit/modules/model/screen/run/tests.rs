use super::*;

/// Starts of labels that also name what is added or selected, which says more.
const SHOWS_THE_THING: [&str; 2] = ["plus", "select"];

/// The strip and the menus show an action with the icon that a button with its name has.
#[test]
fn the_icon_of_an_action_is_that_of_its_label() {
    for a in [Mode::Object, Mode::Edit]
        .into_iter()
        .flat_map(keys::lists)
        .chain(keys::IN_FLAT)
        .chain(keys::IN_TEXTURE)
        .chain(keys::IN_SCULPT)
        .flat_map(|list| list.actions())
    {
        let (shown, named) = (icon(a.id), crate::theme::action_icon(a.label));
        let is_free = shown.is_empty() || named.is_empty() || SHOWS_THE_THING.contains(&named);
        assert!(is_free || shown == named, "{} shows {shown}, not {named}", a.label);
    }
}
