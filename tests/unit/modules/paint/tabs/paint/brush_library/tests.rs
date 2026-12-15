use super::*;

#[test]
fn every_built_in_brush_sits_in_exactly_one_category_besides_favourites() {
    let shelf = library::Shelf::default();
    let mine = HashSet::new();
    for b in kiln::builtins() {
        let n = categories().into_iter().filter(|c| in_category(b, *c, &shelf, &mine)).count();
        assert_eq!(n, 1, "{} is in {n} categories", b.name);
    }
}

#[test]
fn one_of_mine_shows_under_mine_not_under_its_group_and_a_star_adds_favourites() {
    let b = Brush { uuid: "mine-1".into(), group: "Ink".into(), ..Brush::default() };
    let mut shelf = library::Shelf::default();
    let mine: HashSet<String> = ["mine-1".to_string()].into();
    assert!(in_category(&b, Category::Mine, &shelf, &mine));
    assert!(!in_category(&b, Category::Group("Ink"), &shelf, &mine));
    assert!(!in_category(&b, Category::Favourites, &shelf, &mine));
    shelf.toggle_favourite("mine-1");
    assert!(in_category(&b, Category::Favourites, &shelf, &mine));
}
