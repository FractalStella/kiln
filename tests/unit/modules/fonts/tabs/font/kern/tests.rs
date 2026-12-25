use super::*;

fn pairs() -> Pairs {
    let mut p = Pairs::new();
    add(&mut p, 'R', "AT A".chars());
    p.get_mut(&'R').unwrap().insert('A', -12);
    add(&mut p, 'A', "V".chars());
    p.get_mut(&'A').unwrap().insert('V', -70);
    p
}

#[test]
fn a_line_is_closed_up_between_the_two_characters_only() {
    assert_eq!(after(&pairs(), &['R', 'A', 'V', 'A', 'R']), vec![-12, -70, 0, 0, 0]);
    assert!(after(&pairs(), &[]).is_empty());
}

#[test]
fn adding_again_keeps_the_distance_and_a_space_makes_no_pair() {
    let mut p = pairs();
    add(&mut p, 'R', "A".chars());
    assert_eq!(p[&'R'], BTreeMap::from([('A', -12), ('T', 0)]));
}

#[test]
fn only_pairs_that_change_something_are_written() {
    assert_eq!(list(&pairs()), vec![('A', 'V', -70), ('R', 'A', -12)]);
}

#[test]
fn a_character_that_is_gone_leaves_no_pairs() {
    let mut p = pairs();
    forget(&mut p, 'A');
    assert_eq!(p, Pairs::from([('R', BTreeMap::from([('T', 0)]))]));
    remove(&mut p, 'R', 'T');
    assert!(p.is_empty());
}

/// Read by the layout in the OpenType specification: a header, then sorted pairs.
#[test]
fn the_table_is_one_sorted_horizontal_subtable() {
    let bytes = table(vec![(3, 1, -20), (1, 9, 15), (1, 2, -300)]);
    let words: Vec<u16> = bytes.chunks(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect();
    assert_eq!(words[..4], [0, 1, 0, bytes.len() as u16 - 4]);
    assert_eq!(words[4..9], [1, 3, 12, 1, 6]);
    assert_eq!(words[9..], [1, 2, -300i16 as u16, 1, 9, 15, 3, 1, -20i16 as u16]);
}

#[test]
fn too_many_pairs_do_not_overflow_the_length() {
    let bytes = table((0..=u16::MAX).map(|g| (g, 1, 1)).collect());
    assert_eq!(bytes.len(), 4 + HEAD as usize + MAX_PAIRS * PAIR as usize);
    assert_eq!(u16::from_be_bytes([bytes[6], bytes[7]]) as usize, bytes.len() - 4);
}
