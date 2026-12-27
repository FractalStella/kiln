//! Lists: the part a person selects.

/// The items from `from` to `to` in list order, both kept, for Shift+click. Only `to` when one of them is not listed.
pub fn range_between<T: PartialEq + Copy>(order: &[T], from: T, to: T) -> Vec<T> {
    let (Some(a), Some(b)) = (order.iter().position(|x| *x == from), order.iter().position(|x| *x == to)) else { return vec![to] };
    order[a.min(b)..=a.max(b)].to_vec()
}
