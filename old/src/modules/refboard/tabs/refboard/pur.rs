use super::pictures::Packed;
use anyhow::Context as _;
use rusqlite::{Connection, OpenFlags, types::ValueRef};
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

#[derive(Debug)]
pub struct Placed {
    pub picture: Option<usize>,
    pub note: Option<String>,
    pub name: String,
    pub comment: String,
    pub center: [f64; 2],
    pub size: [f64; 2],
    pub angle: f64,
    pub flip: bool,
    pub crop: [f64; 4],
    pub opacity: f64,
    pub locked: bool,
    pub grey: bool,
}

#[derive(Default, Debug)]
pub struct Board {
    pub pictures: Vec<Packed>,
    pub placed: Vec<Placed>,
    pub drawings: usize,
    pub missing: usize,
    /// Pictures it links to that are on this computer but not in the board's own folder: they count as missing until
    /// the user allows them.
    pub outside: Vec<PathBuf>,
}

/// The largest linked picture that is read.
const MOST_BYTES: u64 = 512 << 20;

type Mat = [[f64; 3]; 3];
const IDENTITY: Mat = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut out = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

fn map(m: &Mat, x: f64, y: f64) -> [f64; 2] {
    [x * m[0][0] + y * m[1][0] + m[2][0], x * m[0][1] + y * m[1][1] + m[2][1]]
}

fn invert_affine(m: &Mat) -> Option<Mat> {
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    if det.abs() < 1e-12 {
        return None;
    }
    let (a, b, c, d) = (m[1][1] / det, -m[0][1] / det, -m[1][0] / det, m[0][0] / det);
    Some([[a, b, 0.0], [c, d, 0.0], [-(m[2][0] * a + m[2][1] * c), -(m[2][0] * b + m[2][1] * d), 1.0]])
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> anyhow::Result<&'a [u8]> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.bytes.len()).context("The file ends too early")?;
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }
    fn u8(&mut self) -> anyhow::Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> anyhow::Result<u32> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into().map_err(|_| "bad number").map_err(anyhow::Error::msg)?))
    }
    fn i32(&mut self) -> anyhow::Result<i32> {
        Ok(self.u32()? as i32)
    }
    fn u64(&mut self) -> anyhow::Result<u64> {
        Ok(u64::from_be_bytes(self.take(8)?.try_into().map_err(|_| "bad number").map_err(anyhow::Error::msg)?))
    }
    fn f64(&mut self) -> anyhow::Result<f64> {
        Ok(f64::from_be_bytes(self.take(8)?.try_into().map_err(|_| "bad number").map_err(anyhow::Error::msg)?))
    }
    fn string(&mut self) -> anyhow::Result<String> {
        let n = self.u32()?;
        if n == u32::MAX {
            return Ok(String::new());
        }
        let raw = self.take(n as usize)?;
        let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        Ok(String::from_utf16_lossy(&units))
    }
}

/// The database a .pur hides: the file is a SQLite database whose first bytes were replaced by a header and moved to the end.
fn database(file: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut r = Reader { bytes: file, at: 0 };
    let version = r.string().map_err(|_| anyhow::anyhow!("This is not a PureRef file"))?;
    let major: u32 = version.split('.').next().and_then(|m| m.trim().parse().ok()).context("This is not a PureRef file")?;
    if major < 2 {
        return Err(anyhow::anyhow!("This board was saved by PureRef {version}. Open it in PureRef 2 and save it once, then open it here"));
    }
    if major > 2 {
        return Err(anyhow::anyhow!("This board is from a newer PureRef ({version}) than Kiln can read"));
    }
    r.u32()?;
    let length = r.u64()? as usize;
    r.string()?;
    r.string()?;
    if version != "2.0" {
        let thumb = r.u32()?;
        if thumb != u32::MAX {
            r.take(thumb as usize)?;
        }
    }
    let header = r.at;
    if length > file.len() || header > length {
        return Err(anyhow::anyhow!("The board is damaged: its sizes do not add up"));
    }
    let mut db = file[length..].to_vec();
    db.extend_from_slice(&file[header..length]);
    Ok(db)
}

fn cell(value: ValueRef) -> Vec<u8> {
    match value {
        ValueRef::Text(t) => String::from_utf8_lossy(t).chars().map(|c| c as u32 as u8).collect(),
        ValueRef::Blob(b) => b.to_vec(),
        _ => vec![],
    }
}

fn text_cell(value: ValueRef) -> String {
    match value {
        ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
        ValueRef::Integer(i) => i.to_string(),
        ValueRef::Real(f) => f.to_string(),
        _ => String::new(),
    }
}

fn variant(bytes: &[u8]) -> anyhow::Result<(u32, Reader<'_>)> {
    let mut r = Reader { bytes, at: 0 };
    let kind = r.u32()?;
    r.u8()?;
    if kind == 1024 {
        let n = r.u32()? as usize;
        r.take(n)?;
    }
    Ok((kind, r))
}

fn transform(bytes: &[u8]) -> Mat {
    let read = || -> anyhow::Result<Mat> {
        let (kind, mut r) = variant(bytes)?;
        if kind != 80 {
            return Err(anyhow::anyhow!("not a transform"));
        }
        let mut m = [[0.0; 3]; 3];
        for row in m.iter_mut() {
            for v in row.iter_mut() {
                *v = r.f64()?;
            }
        }
        Ok(m)
    };
    read().unwrap_or(IDENTITY)
}

fn path_bounds(bytes: &[u8]) -> Option<[f64; 4]> {
    let (kind, mut r) = variant(bytes).ok()?;
    if kind != 1024 {
        return None;
    }
    let count = r.u32().ok()?;
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for _ in 0..count.min(4096) {
        r.i32().ok()?;
        let (x, y) = (r.f64().ok()?, r.f64().ok()?);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    (x1 > x0 && y1 > y0).then_some([x0, y0, x1, y1])
}

fn size_cell(bytes: &[u8]) -> Option<[f64; 2]> {
    let (kind, mut r) = variant(bytes).ok()?;
    if kind != 22 {
        return None;
    }
    Some([r.f64().ok()?, r.f64().ok()?])
}

/// Plain text of the note's HTML: line breaks kept, tags and styles dropped.
pub fn html_text(html: &str) -> String {
    // Same length as `html`, so a place in one is a place in the other.
    let lower = html.to_ascii_lowercase();
    let mut keep = String::new();
    let mut at = 0;
    while at < html.len() {
        let hidden = ["<head", "<style"].iter().filter_map(|t| lower[at..].find(t).map(|p| (p + at, *t))).min();
        match hidden {
            Some((start, tag)) => {
                keep.push_str(&html[at..start]);
                let close = if tag == "<head" { "</head>" } else { "</style>" };
                at = lower[start..].find(close).map(|p| start + p + close.len()).unwrap_or(html.len());
            }
            None => {
                keep.push_str(&html[at..]);
                break;
            }
        }
    }
    let mut out = String::new();
    let mut tag = String::new();
    let mut inside = false;
    for c in keep.chars() {
        match c {
            '<' => {
                inside = true;
                tag.clear();
            }
            '>' if inside => {
                inside = false;
                let name = tag.trim_start_matches('/').split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("").to_lowercase();
                if name == "br"
                    || (tag.starts_with('/')
                        && matches!(name.as_str(), "p" | "div" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "tr"))
                {
                    out.push('\n');
                }
            }
            _ if inside => tag.push(c),
            _ => out.push(c),
        }
    }
    let out = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    let mut lines: Vec<&str> = out.lines().map(|l| l.trim_end()).collect();
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    while lines.first().is_some_and(|l| l.is_empty()) {
        lines.remove(0);
    }
    lines.join("\n")
}

/// The bytes of an ordinary file of a sensible size.
fn picture_file(path: &Path) -> Option<Vec<u8>> {
    // Asked before opening: opening a pipe or a device could wait for ever.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MOST_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MOST_BYTES).then_some(bytes)
}

/// A full path on a disk of this computer: not a network place, a device or one that climbs with "..".
fn on_a_local_disk(source: &str) -> Option<PathBuf> {
    let path = Path::new(source);
    let plain =
        !source.starts_with(r"\\") && !source.starts_with("//") && !["/dev/", "/proc/", "/sys/"].iter().any(|d| source.starts_with(d));
    let fits = path.components().all(|c| match c {
        Component::Prefix(p) => matches!(p.kind(), std::path::Prefix::Disk(_)),
        Component::ParentDir => false,
        _ => true,
    });
    (plain && fits && path.is_absolute()).then(|| path.to_path_buf())
}

/// Where a linked picture is now. A board is often moved together with its pictures, so its own folder comes first.
enum Linked {
    Beside(PathBuf),
    Elsewhere(PathBuf),
    Gone,
}

fn linked(source: &str, folder: Option<&Path>) -> Linked {
    let home = folder.and_then(|f| f.canonicalize().ok());
    // A link inside the folder can still lead out of it.
    let beside = |p: &Path| p.canonicalize().ok().filter(|p| home.as_ref().is_some_and(|h| p.starts_with(h)) && p.is_file());
    let full = on_a_local_disk(source);
    if let Some(p) = full.as_deref().and_then(beside) {
        return Linked::Beside(p);
    }
    let parts: Vec<&str> = source.split(['/', '\\']).filter(|p| !p.is_empty() && !p.ends_with(':')).collect();
    if let Some(folder) = folder.filter(|_| !parts.contains(&"..")) {
        let found = (0..parts.len()).find_map(|skip| {
            let mut path = folder.to_path_buf();
            path.extend(&parts[skip..]);
            beside(&path)
        });
        if let Some(p) = found {
            return Linked::Beside(p);
        }
    }
    full.filter(|p| p.is_file()).map_or(Linked::Gone, Linked::Elsewhere)
}

struct Node {
    parent: i64,
    matrix: Mat,
    z: f64,
}

/// Where a rectangle of an item's own space lands on the board: its centre, unrotated size, turn in degrees and whether it is mirrored.
fn place(m: &Mat, l: f64, t: f64, r: f64, b: f64) -> ([f64; 2], [f64; 2], f64, bool) {
    let (p0, p1, p2, p3) = (map(m, l, t), map(m, r, t), map(m, r, b), map(m, l, b));
    let (ex, ey) = ([p1[0] - p0[0], p1[1] - p0[1]], [p3[0] - p0[0], p3[1] - p0[1]]);
    let flip = ex[0] * ey[1] - ex[1] * ey[0] < 0.0;
    let angle = if flip { (-ex[1]).atan2(-ex[0]) } else { ex[1].atan2(ex[0]) }.to_degrees();
    ([(p0[0] + p2[0]) / 2.0, (p0[1] + p2[1]) / 2.0], [ex[0].hypot(ex[1]), ey[0].hypot(ey[1])], angle, flip)
}

/// Reads a board. Linked pictures are looked for in `folder`, the board's own; elsewhere only when `anywhere` is allowed.
pub fn read(file: &[u8], folder: Option<&Path>, anywhere: bool) -> anyhow::Result<Board> {
    let db = database(file)?;
    let temp = tempfile::Builder::new().prefix("kiln-pur-").suffix(".sqlite").tempfile()?.into_temp_path();
    std::fs::write(&temp, &db)?;
    let conn = Connection::open_with_flags(&temp, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let bad = |e: rusqlite::Error| anyhow::anyhow!("The board could not be read: {e}");
    let mut board = Board::default();

    let mut picture_of: std::collections::HashMap<i64, (usize, f64, f64)> = Default::default();
    {
        let mut q = conn.prepare("SELECT id, data, width, height, source FROM images").map_err(bad)?;
        let mut rows = q.query([]).map_err(bad)?;
        while let Some(row) = rows.next().map_err(bad)? {
            let id: i64 = row.get(0).map_err(bad)?;
            let mut bytes = match row.get_ref(1).map_err(bad)? {
                ValueRef::Blob(b) if !b.is_empty() => Some(b.to_vec()),
                _ => None,
            };
            if bytes.is_none() {
                let source = text_cell(row.get_ref(4).map_err(bad)?);
                bytes = match linked(&source, folder) {
                    Linked::Beside(path) => picture_file(&path),
                    Linked::Elsewhere(path) if anywhere => picture_file(&path),
                    Linked::Elsewhere(path) => {
                        board.outside.push(path);
                        None
                    }
                    Linked::Gone => None,
                };
            }
            let (w, h): (f64, f64) =
                (row.get::<_, Option<f64>>(2).map_err(bad)?.unwrap_or(0.0), row.get::<_, Option<f64>>(3).map_err(bad)?.unwrap_or(0.0));
            if let Some(bytes) = bytes {
                board.pictures.push(Packed::new(bytes));
                picture_of.insert(id, (board.pictures.len() - 1, w, h));
            }
        }
    }

    let mut nodes: std::collections::HashMap<i64, Node> = Default::default();
    let mut common: std::collections::HashMap<i64, (String, String, f64, bool)> = Default::default();
    {
        let mut q = conn.prepare("SELECT id, parent, name, transform, z, opacity, locked, comment FROM items").map_err(bad)?;
        let mut rows = q.query([]).map_err(bad)?;
        while let Some(row) = rows.next().map_err(bad)? {
            let id: i64 = row.get(0).map_err(bad)?;
            let z: f64 = row.get::<_, Option<f64>>(4).map_err(bad)?.unwrap_or(0.0);
            nodes.insert(
                id,
                Node {
                    parent: row.get::<_, Option<i64>>(1).map_err(bad)?.unwrap_or(-1),
                    matrix: transform(&cell(row.get_ref(3).map_err(bad)?)),
                    z,
                },
            );
            common.insert(
                id,
                (
                    text_cell(row.get_ref(2).map_err(bad)?),
                    text_cell(row.get_ref(7).map_err(bad)?),
                    row.get::<_, Option<f64>>(5).map_err(bad)?.unwrap_or(1.0),
                    row.get::<_, Option<i64>>(6).map_err(bad)?.unwrap_or(0) != 0,
                ),
            );
        }
    }
    let chain = |id: i64| -> (Mat, Vec<f64>) {
        let (mut m, mut zs, mut at, mut steps) = (IDENTITY, vec![], id, 0);
        while let Some(n) = nodes.get(&at) {
            m = mul(&m, &n.matrix);
            zs.push(n.z);
            at = n.parent;
            steps += 1;
            if steps > 64 {
                break;
            }
        }
        zs.reverse();
        (m, zs)
    };

    let mut keyed: Vec<(Vec<f64>, i64, Placed)> = vec![];
    {
        let mut q = conn.prepare("SELECT id, image, image_transform, image_bounds, flags FROM items_images").map_err(bad)?;
        let mut rows = q.query([]).map_err(bad)?;
        while let Some(row) = rows.next().map_err(bad)? {
            let id: i64 = row.get(0).map_err(bad)?;
            let image: i64 = row.get::<_, Option<i64>>(1).map_err(bad)?.unwrap_or(-1);
            let Some(&(index, w, h)) = picture_of.get(&image) else {
                board.missing += 1;
                continue;
            };
            if w <= 0.0 || h <= 0.0 {
                board.missing += 1;
                continue;
            }
            let own = transform(&cell(row.get_ref(2).map_err(bad)?));
            let (world, zs) = chain(id);
            let m = mul(&own, &world);
            let mut crop = [0.0, 0.0, 1.0, 1.0];
            if let (Some(b), Some(inv)) = (path_bounds(&cell(row.get_ref(3).map_err(bad)?)), invert_affine(&own)) {
                let (a, c) = (map(&inv, b[0], b[1]), map(&inv, b[2], b[3]));
                let (l, t, r, bt) = (a[0].min(c[0]) / w, a[1].min(c[1]) / h, a[0].max(c[0]) / w, a[1].max(c[1]) / h);
                let clipped = [l.clamp(0.0, 1.0), t.clamp(0.0, 1.0), r.clamp(0.0, 1.0), bt.clamp(0.0, 1.0)];
                if clipped[2] - clipped[0] > 0.001 && clipped[3] - clipped[1] > 0.001 {
                    crop = clipped;
                }
            }
            let (center, size, angle, flip) = place(&m, crop[0] * w, crop[1] * h, crop[2] * w, crop[3] * h);
            let flags = row.get::<_, Option<i64>>(4).map_err(bad)?.unwrap_or(1);
            let (name, comment, opacity, locked) = common.get(&id).cloned().unwrap_or_default();
            keyed.push((
                zs,
                id,
                Placed {
                    picture: Some(index),
                    note: None,
                    name,
                    comment,
                    center,
                    size,
                    angle,
                    flip,
                    crop,
                    opacity,
                    locked,
                    grey: flags & 2 != 0,
                },
            ));
        }
    }
    {
        let mut q = conn.prepare("SELECT id, text, fixed_size FROM items_notes").map_err(bad)?;
        let mut rows = q.query([]).map_err(bad)?;
        while let Some(row) = rows.next().map_err(bad)? {
            let id: i64 = row.get(0).map_err(bad)?;
            let text = html_text(&text_cell(row.get_ref(1).map_err(bad)?));
            let (world, zs) = chain(id);
            let fixed = size_cell(&cell(row.get_ref(2).map_err(bad)?)).filter(|s| s[0] > 0.0 && s[1] > 0.0);
            let lines = text.lines().count().max(1) as f64;
            let longest = text.lines().map(|l| l.chars().count()).max().unwrap_or(4) as f64;
            let own_size = fixed.unwrap_or([(longest * 8.5 + 24.0).clamp(120.0, 420.0), lines * 22.0 + 20.0]);
            let (center, size, angle, flip) = place(&world, 0.0, 0.0, own_size[0], own_size[1]);
            let (name, comment, opacity, locked) = common.get(&id).cloned().unwrap_or_default();
            keyed.push((
                zs,
                id,
                Placed {
                    picture: None,
                    note: Some(text),
                    name,
                    comment,
                    center,
                    size,
                    angle,
                    flip,
                    crop: [0.0, 0.0, 1.0, 1.0],
                    opacity,
                    locked,
                    grey: false,
                },
            ));
        }
    }
    board.drawings = conn.query_row("SELECT count(*) FROM items_drawings", [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize;
    keyed.sort_by(|a, b| {
        for (x, y) in a.0.iter().zip(&b.0) {
            let o = x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal);
            if o != std::cmp::Ordering::Equal {
                return o;
            }
        }
        a.0.len().cmp(&b.0.len()).then(a.1.cmp(&b.1))
    });
    board.placed = keyed.into_iter().map(|k| k.2).collect();
    Ok(board)
}
