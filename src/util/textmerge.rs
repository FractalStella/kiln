fn lcs_hunks(a: &[&str], b: &[&str]) -> Option<Vec<(usize, usize, Vec<String>)>> {
    let (n, m) = (a.len(), b.len());
    if n.saturating_mul(m) > 6_000_000 {
        return None;
    }
    let mut t = vec![0u32; (n + 1) * (m + 1)];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            t[at(i, j)] = if a[i] == b[j] { t[at(i + 1, j + 1)] + 1 } else { t[at(i + 1, j)].max(t[at(i, j + 1)]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut hunks = vec![];
    let mut start: Option<(usize, usize)> = None;
    let close = |start: &mut Option<(usize, usize)>, i: usize, j: usize, hunks: &mut Vec<(usize, usize, Vec<String>)>| {
        if let Some((si, sj)) = start.take() {
            hunks.push((si, i, b[sj..j].iter().map(|s| s.to_string()).collect()));
        }
    };
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            close(&mut start, i, j, &mut hunks);
            i += 1;
            j += 1;
        } else {
            if start.is_none() {
                start = Some((i, j));
            }
            if i < n && (j >= m || t[at(i + 1, j)] >= t[at(i, j + 1)]) {
                i += 1;
            } else {
                j += 1;
            }
        }
    }
    close(&mut start, i, j, &mut hunks);
    Some(hunks)
}

fn overlap(a: &(usize, usize, Vec<String>), b: &(usize, usize, Vec<String>)) -> bool {
    a.0 == b.0 || (a.0 < b.1 && b.0 < a.1)
}

pub fn merge_text(base: &str, local: &str, incoming: &str) -> Option<String> {
    if local == incoming {
        return Some(local.to_string());
    }
    if local == base {
        return Some(incoming.to_string());
    }
    if incoming == base {
        return Some(local.to_string());
    }
    let b: Vec<&str> = base.lines().collect();
    let l: Vec<&str> = local.lines().collect();
    let i: Vec<&str> = incoming.lines().collect();
    let (hl, hi) = (lcs_hunks(&b, &l)?, lcs_hunks(&b, &i)?);
    let (mut x, mut y, mut pos) = (0, 0, 0);
    let mut out: Vec<String> = vec![];
    while x < hl.len() || y < hi.len() {
        let take_local;
        if x < hl.len() && y < hi.len() {
            if overlap(&hl[x], &hi[y]) {
                if hl[x] == hi[y] {
                    for s in &b[pos..hl[x].0.max(pos)] {
                        out.push(s.to_string());
                    }
                    out.extend(hl[x].2.iter().cloned());
                    pos = hl[x].1;
                    x += 1;
                    y += 1;
                    continue;
                }
                return None;
            }
            take_local = hl[x].0 < hi[y].0;
        } else {
            take_local = x < hl.len();
        }
        let h = if take_local {
            x += 1;
            &hl[x - 1]
        } else {
            y += 1;
            &hi[y - 1]
        };
        for s in &b[pos.min(h.0)..h.0] {
            out.push(s.to_string());
        }
        out.extend(h.2.iter().cloned());
        pos = h.1;
    }
    for s in &b[pos.min(b.len())..] {
        out.push(s.to_string());
    }
    let mut text = out.join("\n");
    if local.ends_with('\n') || incoming.ends_with('\n') {
        text.push('\n');
    }
    Some(text)
}
