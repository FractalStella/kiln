use super::*;
fn ks(v: &[(f32, f32)]) -> Vec<Key> {
    v.iter().map(|(t, x)| Key::new(*t, *x, Ease::Linear)).collect()
}
#[test]
fn clean_removes_only_redundant_keys() {
    let mut a = ks(&[(0.0, 0.0), (0.5, 5.0), (1.0, 10.0)]);
    assert_eq!(clean_channel(&mut a), 1, "a key on a straight line");
    assert_eq!(a.len(), 2);
    let mut b = ks(&[(0.0, 0.0), (0.5, 7.0), (1.0, 10.0)]);
    assert_eq!(clean_channel(&mut b), 0, "a real bend stays");
    let mut c = ks(&[(0.0, 3.0), (0.4, 3.0), (0.8, 3.0), (1.0, 9.0)]);
    clean_channel(&mut c);
    assert!(
        c.len() == 2 && c[0].v == 3.0 && c[1].v == 9.0,
        "a hold keeps its last key: {:?}",
        c.iter().map(|k| (k.t, k.v)).collect::<Vec<_>>()
    );
    let mut d = ks(&[(0.0, 1.0)]);
    assert_eq!(clean_channel(&mut d), 0, "a lone key stays");
    let mut e = ks(&[(0.0, 0.0), (1.0, 4.0), (2.0, 0.0)]);
    assert_eq!(clean_channel(&mut e), 0);
}
