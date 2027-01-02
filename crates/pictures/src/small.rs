//! Small pictures of large ones.

/// A picture at most `most` pixels wide and high, in its own shape: each pixel is the mean of those that it stands for, and what
/// is see-through gives no colour to what is beside it. One that is small enough stays as it is. Gives its size too.
pub fn small([w, h]: [u32; 2], rgba: &[[u8; 4]], most: u32) -> ([u32; 2], Vec<[u8; 4]>) {
    let (long, most) = (w.max(h), most.max(1));
    if long <= most || w == 0 || h == 0 {
        return ([w, h], rgba.to_vec());
    }
    let side = |side: u32| (u64::from(side) * u64::from(most)).div_ceil(u64::from(long)) as u32;
    let size = [side(w), side(h)];
    // Where the pixels that one stands for begin and end. There is always one at least, as it only gets smaller.
    let part = |n: u32, of: u32, all: u32| {
        let at = |n: u32| (u64::from(n) * u64::from(all) / u64::from(of)) as usize;
        at(n)..at(n + 1)
    };
    let pixel = |x: u32, y: u32| {
        let (columns, rows) = (part(x, size[0], w), part(y, size[1], h));
        let count = (columns.len() * rows.len()) as u64;
        let mut sum = [0_u64; 4];
        for row in rows {
            for [r, g, b, a] in &rgba[row * w as usize..][columns.clone()] {
                let a = u64::from(*a);
                for (sum, value) in sum.iter_mut().zip([u64::from(*r) * a, u64::from(*g) * a, u64::from(*b) * a, a]) {
                    *sum += value;
                }
            }
        }
        let [r, g, b, a] = sum;
        let colour = |sum: u64| (sum + a / 2).checked_div(a).unwrap_or_default() as u8;
        [colour(r), colour(g), colour(b), ((a + count / 2) / count) as u8]
    };
    (size, (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| (x, y))).map(|(x, y)| pixel(x, y)).collect())
}
