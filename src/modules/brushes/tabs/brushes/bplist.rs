#[derive(Clone, Debug)]
pub enum V {
    Str(String),
    Int(i64),
    Real(f64),
    Bool(bool),
    Uid(u32),
    Data(Vec<u8>),
    Arr(Vec<V>),
    Dict(Vec<(String, V)>),
}

pub fn s(t: &str) -> V {
    V::Str(t.to_string())
}

pub fn write(top: &V) -> Vec<u8> {
    enum O {
        Leaf(V),
        Arr(Vec<usize>),
        Dict(Vec<usize>, Vec<usize>),
    }
    fn add(v: &V, objs: &mut Vec<O>) -> usize {
        let at = objs.len();
        match v {
            V::Arr(items) => {
                objs.push(O::Arr(vec![]));
                let r: Vec<usize> = items.iter().map(|i| add(i, objs)).collect();
                objs[at] = O::Arr(r);
            }
            V::Dict(kv) => {
                objs.push(O::Dict(vec![], vec![]));
                let k: Vec<usize> = kv.iter().map(|(k, _)| add(&V::Str(k.clone()), objs)).collect();
                let vs: Vec<usize> = kv.iter().map(|(_, v)| add(v, objs)).collect();
                objs[at] = O::Dict(k, vs);
            }
            leaf => objs.push(O::Leaf(leaf.clone())),
        }
        at
    }
    let mut objs = vec![];
    add(top, &mut objs);
    let rs = if objs.len() < 256 {
        1
    } else if objs.len() < 65536 {
        2
    } else {
        4
    };
    let r = |out: &mut Vec<u8>, i: usize| {
        let b = (i as u32).to_be_bytes();
        out.extend_from_slice(&b[4 - rs..]);
    };
    fn head(out: &mut Vec<u8>, kind: u8, n: usize) {
        if n < 15 {
            out.push(kind << 4 | n as u8);
        } else {
            out.push(kind << 4 | 0xF);
            int(out, n as i64);
        }
    }
    fn int(out: &mut Vec<u8>, v: i64) {
        if (0..256).contains(&v) {
            out.extend_from_slice(&[0x10, v as u8]);
        } else if (0..65536).contains(&v) {
            out.push(0x11);
            out.extend_from_slice(&(v as u16).to_be_bytes());
        } else if (0..1 << 31).contains(&v) {
            out.push(0x12);
            out.extend_from_slice(&(v as u32).to_be_bytes());
        } else {
            out.push(0x13);
            out.extend_from_slice(&v.to_be_bytes());
        }
    }
    let mut out = b"bplist00".to_vec();
    let mut offs = vec![];
    for o in &objs {
        offs.push(out.len());
        match o {
            O::Leaf(V::Str(t)) => {
                if t.is_ascii() {
                    head(&mut out, 5, t.len());
                    out.extend_from_slice(t.as_bytes());
                } else {
                    let u: Vec<u16> = t.encode_utf16().collect();
                    head(&mut out, 6, u.len());
                    for c in u {
                        out.extend_from_slice(&c.to_be_bytes());
                    }
                }
            }
            O::Leaf(V::Int(v)) => int(&mut out, *v),
            O::Leaf(V::Real(v)) => {
                out.push(0x23);
                out.extend_from_slice(&v.to_be_bytes());
            }
            O::Leaf(V::Bool(b)) => out.push(if *b { 0x09 } else { 0x08 }),
            O::Leaf(V::Uid(u)) => {
                if *u < 256 {
                    out.extend_from_slice(&[0x80, *u as u8]);
                } else if *u < 65536 {
                    out.push(0x81);
                    out.extend_from_slice(&(*u as u16).to_be_bytes());
                } else {
                    out.push(0x83);
                    out.extend_from_slice(&u.to_be_bytes());
                }
            }
            O::Leaf(V::Data(d)) => {
                head(&mut out, 4, d.len());
                out.extend_from_slice(d);
            }
            O::Leaf(_) => unreachable!(),
            O::Arr(items) => {
                head(&mut out, 0xA, items.len());
                for i in items {
                    r(&mut out, *i);
                }
            }
            O::Dict(k, v) => {
                head(&mut out, 0xD, k.len());
                for i in k {
                    r(&mut out, *i);
                }
                for i in v {
                    r(&mut out, *i);
                }
            }
        }
    }
    let table = out.len();
    let os = if table < 256 {
        1
    } else if table < 65536 {
        2
    } else {
        4
    };
    for o in &offs {
        let b = (*o as u32).to_be_bytes();
        out.extend_from_slice(&b[4 - os..]);
    }
    out.extend_from_slice(&[0; 6]);
    out.push(os as u8);
    out.push(rs as u8);
    out.extend_from_slice(&(objs.len() as u64).to_be_bytes());
    out.extend_from_slice(&0u64.to_be_bytes());
    out.extend_from_slice(&(table as u64).to_be_bytes());
    out
}

pub fn xml(top: &V) -> String {
    use crate::util::text::xml_text as esc;
    fn go(v: &V, o: &mut String, ind: usize) {
        let pad = "\t".repeat(ind);
        match v {
            V::Str(t) => *o += &format!("{pad}<string>{}</string>\n", esc(t)),
            V::Int(i) => *o += &format!("{pad}<integer>{i}</integer>\n"),
            V::Real(r) => *o += &format!("{pad}<real>{r}</real>\n"),
            V::Bool(b) => *o += &format!("{pad}<{}/>\n", if *b { "true" } else { "false" }),
            V::Uid(u) => *o += &format!("{pad}<dict><key>CF$UID</key><integer>{u}</integer></dict>\n"),
            V::Data(_) => *o += &format!("{pad}<data></data>\n"),
            V::Arr(a) => {
                *o += &format!("{pad}<array>\n");
                for i in a {
                    go(i, o, ind + 1);
                }
                *o += &format!("{pad}</array>\n");
            }
            V::Dict(d) => {
                *o += &format!("{pad}<dict>\n");
                for (k, v) in d {
                    *o += &format!("{pad}\t<key>{}</key>\n", esc(k));
                    go(v, o, ind + 1);
                }
                *o += &format!("{pad}</dict>\n");
            }
        }
    }
    let mut o = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n".to_string();
    go(top, &mut o, 0);
    o + "</plist>\n"
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/brushes/tabs/brushes/bplist/tests.rs"]
mod tests;
