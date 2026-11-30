use super::*;

#[test]
fn replies_are_matched_by_id_and_an_old_engine_still_works_in_order() {
    assert_eq!(reply_head("12 7"), Some((12, 7)));
    assert_eq!(reply_head("12"), Some((12, 0)));
    let mut queue: std::collections::VecDeque<(u64, char)> = [(1, 'a'), (2, 'b'), (3, 'c')].into();
    assert_eq!(take_waiting(&mut queue, 2), Some('b'));
    assert_eq!(queue.len(), 1);
    assert_eq!(take_waiting(&mut queue, 9), None);
    assert_eq!(take_waiting(&mut queue, 0), Some('c'));
}
