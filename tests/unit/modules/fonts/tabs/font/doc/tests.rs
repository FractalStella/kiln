use super::*;

fn dot() -> Vec<u8> {
    let mut ink = vec![0; CELL * CELL];
    stamp(&mut ink, 256.0, 200.0, 30.0, 30.0, 0.0, false);
    ink
}

#[test]
fn a_removed_ligature_takes_everything_of_it_along() {
    let mut doc = Doc::default();
    let fi = doc.add_lig("fi").unwrap().unwrap();
    assert_eq!((doc.add_lig("fi"), doc.add_lig("x").is_err()), (Ok(None), true));
    doc.draw(fi, dot());
    doc.adj.insert(fi, [1, 2]);
    doc.ligs.clear();
    doc.forget(fi);
    assert!(!doc.is_drawn(fi) && doc.adj.is_empty());
}

#[test]
fn a_tall_letter_gets_its_caron_as_an_apostrophe() {
    let mut doc = Doc::default();
    doc.draw('d', dot());
    assert_eq!(doc.parts('ď'), None);
    doc.draw('\'', dot());
    assert_eq!(doc.parts('ď'), Some(('d', '\'', chars::Place::Right)));
    assert_eq!(doc.build_accents(&['ď', 'd']), 1);
    let (letter, built) = (ink_box(&doc.drawings[&'d']).unwrap(), ink_box(&doc.drawings[&'ď']).unwrap());
    assert!(built.2 > letter.2 && (built.0, built.1, built.3) == (letter.0, letter.1, letter.3));
}

#[test]
fn a_step_is_named_after_what_changed() {
    let old = Doc::default();
    let with = |change: &dyn Fn(&mut Doc)| {
        let mut new = old.clone();
        change(&mut new);
        step_name(&old, &new)
    };
    assert_eq!(with(&|d| d.draw('A', dot())), "change to A");
    assert_eq!(with(&|d| "AB".chars().for_each(|c| d.draw(c, dot()))), "change to 2 characters");
    assert_eq!(with(&|d| d.tracking = 5), "spacing");
    assert_eq!(with(&|d| d.cap = 650), "guide lines");
    assert_eq!(with(&|d| d.name = "New".into()), "font settings");
}
