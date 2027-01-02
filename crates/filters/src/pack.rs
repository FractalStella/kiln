//! Puts rectangles side by side on a square page, in rows from the tallest to the lowest.

/// The corner of each rectangle on a page with sides of `page`, with `space` free round it, in the order of `sizes`. Of two that
/// are as tall, the earlier one comes first. None when they do not fit.
pub(crate) fn pack(sizes: &[[u32; 2]], page: u32, space: u32) -> Option<Vec<[u32; 2]>> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|n| std::cmp::Reverse(sizes[*n][1]));
    let mut corners = vec![[0; 2]; sizes.len()];
    let ([mut x, mut y], mut row) = ([0, 0], 0);
    for n in order {
        let [w, h] = sizes[n].map(|side| side + space * 2);
        if x + w > page {
            (x, y, row) = (0, y + row, 0);
        }
        if w > page || y + h > page {
            return None;
        }
        corners[n] = [x + space, y + space];
        (x, row) = (x + w, row.max(h));
    }
    Some(corners)
}
