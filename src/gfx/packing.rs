//! Puts rectangles side by side on square pages, in rows from the tallest to the lowest.

#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub name: String,
    pub page: usize,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Each rectangle on a page with `pad` free round it. An error when one is larger than a page.
pub fn shelf_pack(sizes: &[(String, u32, u32)], page: u32, pad: u32) -> anyhow::Result<Vec<Placed>> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by(|a, b| sizes[*b].2.cmp(&sizes[*a].2).then(sizes[*a].0.cmp(&sizes[*b].0)));
    let mut out: Vec<Placed> = vec![];
    let (mut pg, mut x, mut y, mut shelf) = (0usize, 0u32, 0u32, 0u32);
    for i in order {
        let (name, w, h) = (&sizes[i].0, sizes[i].1, sizes[i].2);
        if w + pad * 2 > page || h + pad * 2 > page {
            return Err(anyhow::anyhow!("{name} is {w} × {h}, bigger than a {page} page"));
        }
        if x + w + pad * 2 > page {
            x = 0;
            y += shelf;
            shelf = 0;
        }
        if y + h + pad * 2 > page {
            pg += 1;
            x = 0;
            y = 0;
            shelf = 0;
        }
        out.push(Placed { name: name.clone(), page: pg, x: x + pad, y: y + pad, w, h });
        x += w + pad * 2;
        shelf = shelf.max(h + pad * 2);
    }
    Ok(out)
}

#[cfg(test)]
#[path = "../../tests/unit/gfx/packing/tests.rs"]
mod tests;
