use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex, mpsc},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Var {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Nums(u32, Vec<f64>),
    Arr(Vec<Var>),
    Dict(Vec<(Var, Var)>),
    Obj(u64),
    Path(String),
    Unknown(u32),
}

impl Var {
    pub fn show(&self) -> String {
        match self {
            Var::Nil => "null".into(),
            Var::Bool(b) => b.to_string(),
            Var::Int(i) => i.to_string(),
            Var::Float(f) => format!("{f}"),
            Var::Str(s) => format!("\"{s}\""),
            Var::Path(p) => format!("^\"{p}\""),
            Var::Obj(id) => {
                if *id == 0 {
                    "null".into()
                } else {
                    format!("<Object#{id}>")
                }
            }
            Var::Unknown(25) => "<function>".into(),
            Var::Unknown(26) => "<signal>".into(),
            Var::Unknown(29) => "<bytes>".into(),
            Var::Unknown(t) => format!("<type {t}>"),
            Var::Nums(t, v) => {
                let n: Vec<String> =
                    v.iter().map(|x| if x.fract() == 0.0 { format!("{}", *x as i64) } else { format!("{:.3}", x) }).collect();
                let name = match t {
                    5 => "Vector2",
                    6 => "Vector2i",
                    7 => "Rect2",
                    8 => "Rect2i",
                    9 => "Vector3",
                    10 => "Vector3i",
                    11 => "Transform2D",
                    12 => "Vector4",
                    13 => "Vector4i",
                    14 => "Plane",
                    15 => "Quaternion",
                    16 => "AABB",
                    17 => "Basis",
                    18 => "Transform3D",
                    19 => "Projection",
                    20 => "Color",
                    23 => "RID",
                    _ => "Packed",
                };
                format!("{name}({})", n.join(", "))
            }
            Var::Arr(a) => {
                let mut s: Vec<String> = a.iter().take(12).map(|x| x.show()).collect();
                if a.len() > 12 {
                    s.push(format!("… {} more", a.len() - 12));
                }
                format!("[{}]", s.join(", "))
            }
            Var::Dict(d) => {
                let mut s: Vec<String> = d.iter().take(8).map(|(k, v)| format!("{}: {}", k.show(), v.show())).collect();
                if d.len() > 8 {
                    s.push("…".into());
                }
                format!("{{{}}}", s.join(", "))
            }
        }
    }
    pub fn int(&self) -> i64 {
        match self {
            Var::Int(i) => *i,
            Var::Float(f) => *f as i64,
            Var::Bool(b) => *b as i64,
            _ => 0,
        }
    }
    /// As Godot's own `if` sees it.
    pub fn is_true(&self) -> bool {
        match self {
            Var::Nil => false,
            Var::Bool(b) => *b,
            Var::Int(i) => *i != 0,
            Var::Float(f) => *f != 0.0,
            Var::Str(s) | Var::Path(s) => !s.is_empty(),
            Var::Obj(id) => *id != 0,
            Var::Arr(list) => !list.is_empty(),
            _ => true,
        }
    }

    pub fn text(&self) -> String {
        match self {
            Var::Str(s) | Var::Path(s) => s.clone(),
            o => o.show(),
        }
    }
}

struct Rd<'a> {
    b: &'a [u8],
    p: usize,
}
impl Rd<'_> {
    fn u32(&mut self) -> Option<u32> {
        let v = u32::from_le_bytes(self.b.get(self.p..self.p + 4)?.try_into().ok()?);
        self.p += 4;
        Some(v)
    }
    fn i32(&mut self) -> Option<i32> {
        Some(self.u32()? as i32)
    }
    fn u64(&mut self) -> Option<u64> {
        let v = u64::from_le_bytes(self.b.get(self.p..self.p + 8)?.try_into().ok()?);
        self.p += 8;
        Some(v)
    }
    fn f32(&mut self) -> Option<f64> {
        Some(f32::from_bits(self.u32()?) as f64)
    }
    fn f64(&mut self) -> Option<f64> {
        Some(f64::from_bits(self.u64()?))
    }
    fn real(&mut self, wide: bool) -> Option<f64> {
        if wide { self.f64() } else { self.f32() }
    }
    fn string(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        let s = String::from_utf8_lossy(self.b.get(self.p..self.p + n)?).into_owned();
        self.p += (n + 3) & !3;
        Some(s)
    }
    /// Steps over the declared type that a list or a dictionary has in front of its values: `kind` 1 is a number, 2 and 3 a name.
    fn skip_declared_type(&mut self, kind: u32) -> Option<()> {
        match kind & 3 {
            0 => {}
            1 => drop(self.u32()?),
            _ => drop(self.string()?),
        }
        Some(())
    }
    fn var(&mut self) -> Option<Var> {
        let h = self.u32()?;
        let t = h & 0xFFFF;
        let wide = h & (1 << 16) != 0;
        Some(match t {
            0 => Var::Nil,
            1 => Var::Bool(self.u32()? != 0),
            2 => Var::Int(if wide { self.u64()? as i64 } else { self.i32()? as i64 }),
            3 => Var::Float(if wide { self.f64()? } else { self.f32()? }),
            4 | 21 => Var::Str(self.string()?),
            5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 | 19 | 20 => {
                let n = match t {
                    5 | 6 => 2,
                    9 | 10 => 3,
                    7 | 8 | 12 | 13 | 14 | 15 | 20 => 4,
                    11 | 16 => 6,
                    17 => 9,
                    18 => 12,
                    _ => 16,
                };
                let int = matches!(t, 6 | 8 | 10 | 13);
                let mut v = vec![];
                for _ in 0..n {
                    v.push(if int { self.i32()? as f64 } else { self.real(wide)? });
                }
                Var::Nums(t, v)
            }
            22 => {
                let c = self.u32()?;
                if c & 0x8000_0000 == 0 {
                    return Some(Var::Unknown(22));
                }
                let names = (c & 0x7FFF_FFFF) as usize;
                let subs = self.u32()? as usize;
                let flags = self.u32()?;
                let mut parts = vec![];
                for _ in 0..names {
                    parts.push(self.string()?);
                }
                let mut sub = vec![];
                for _ in 0..subs {
                    sub.push(self.string()?);
                }
                let mut s = String::new();
                if flags & 1 != 0 {
                    s.push('/');
                }
                s.push_str(&parts.join("/"));
                if !sub.is_empty() {
                    s.push(':');
                    s.push_str(&sub.join(":"));
                }
                Var::Path(s)
            }
            23 => Var::Nums(23, vec![self.u64()? as f64]),
            24 => {
                if !wide {
                    return Some(Var::Unknown(24));
                }
                Var::Obj(self.u64()?)
            }
            26 => {
                self.string()?;
                self.u64()?;
                Var::Unknown(26)
            }
            27 => {
                self.skip_declared_type(h >> 16)?;
                self.skip_declared_type(h >> 18)?;
                let n = (self.u32()? & 0x7FFF_FFFF) as usize;
                let mut d = vec![];
                for _ in 0..n {
                    let k = self.var()?;
                    let v = self.var()?;
                    d.push((k, v));
                }
                Var::Dict(d)
            }
            28 => {
                self.skip_declared_type(h >> 16)?;
                let n = (self.u32()? & 0x7FFF_FFFF) as usize;
                let mut a = vec![];
                for _ in 0..n {
                    a.push(self.var()?);
                }
                Var::Arr(a)
            }
            29 => {
                let n = self.u32()? as usize;
                self.p += (n + 3) & !3;
                Var::Unknown(29)
            }
            30 | 32 => {
                let n = self.u32()? as usize;
                let mut v = vec![];
                for _ in 0..n {
                    v.push(Var::Float(if t == 30 { self.i32()? as f64 } else { self.f32()? }));
                }
                Var::Arr(v)
            }
            31 | 33 => {
                let n = self.u32()? as usize;
                let mut v = vec![];
                for _ in 0..n {
                    v.push(if t == 31 { Var::Int(self.u64()? as i64) } else { Var::Float(self.f64()?) });
                }
                Var::Arr(v)
            }
            34 => {
                let n = self.u32()? as usize;
                let mut v = vec![];
                for _ in 0..n {
                    v.push(Var::Str(self.string()?));
                }
                Var::Arr(v)
            }
            35 | 36 | 37 | 38 => {
                let n = self.u32()? as usize;
                let k = match t {
                    35 => 2,
                    36 => 3,
                    _ => 4,
                };
                let mut v = vec![];
                for _ in 0..n {
                    let mut c = vec![];
                    for _ in 0..k {
                        c.push(self.f32()?);
                    }
                    v.push(Var::Nums(
                        if t == 35 {
                            5
                        } else if t == 36 {
                            9
                        } else if t == 37 {
                            20
                        } else {
                            12
                        },
                        c,
                    ));
                }
                Var::Arr(v)
            }
            o => Var::Unknown(o),
        })
    }
}

pub fn decode(b: &[u8]) -> Option<Var> {
    Rd { b, p: 0 }.var()
}

pub fn encode(v: &Var, out: &mut Vec<u8>) {
    let pad = |o: &mut Vec<u8>| {
        while o.len() % 4 != 0 {
            o.push(0);
        }
    };
    match v {
        Var::Nil => out.extend_from_slice(&0u32.to_le_bytes()),
        Var::Bool(b) => {
            out.extend_from_slice(&1u32.to_le_bytes());
            out.extend_from_slice(&(*b as u32).to_le_bytes());
        }
        Var::Int(i) => {
            if *i > i32::MAX as i64 || *i < i32::MIN as i64 {
                out.extend_from_slice(&(2u32 | 1 << 16).to_le_bytes());
                out.extend_from_slice(&i.to_le_bytes());
            } else {
                out.extend_from_slice(&2u32.to_le_bytes());
                out.extend_from_slice(&(*i as i32).to_le_bytes());
            }
        }
        Var::Float(f) => {
            out.extend_from_slice(&(3u32 | 1 << 16).to_le_bytes());
            out.extend_from_slice(&f.to_le_bytes());
        }
        Var::Str(s) => {
            out.extend_from_slice(&4u32.to_le_bytes());
            out.extend_from_slice(&(s.len() as u32).to_le_bytes());
            out.extend_from_slice(s.as_bytes());
            pad(out);
        }
        Var::Arr(a) => {
            out.extend_from_slice(&28u32.to_le_bytes());
            out.extend_from_slice(&(a.len() as u32).to_le_bytes());
            for x in a {
                encode(x, out);
            }
        }
        Var::Dict(d) => {
            out.extend_from_slice(&27u32.to_le_bytes());
            out.extend_from_slice(&(d.len() as u32).to_le_bytes());
            for (k, v) in d {
                encode(k, out);
                encode(v, out);
            }
        }
        Var::Nums(t, v) if matches!(*t, 5 | 9 | 20) => {
            out.extend_from_slice(&t.to_le_bytes());
            for x in v {
                out.extend_from_slice(&(*x as f32).to_le_bytes());
            }
        }
        _ => out.extend_from_slice(&0u32.to_le_bytes()),
    }
}

pub fn parse_value(text: &str) -> Var {
    let t: &str = text.trim();
    if t == "true" {
        return Var::Bool(true);
    }
    if t == "false" {
        return Var::Bool(false);
    }
    if t == "null" {
        return Var::Nil;
    }
    if let Ok(i) = t.parse::<i64>() {
        return Var::Int(i);
    }
    if let Ok(f) = t.parse::<f64>() {
        return Var::Float(f);
    }
    if let (Some(open), true) = (t.find('('), t.ends_with(')')) {
        let nums: Vec<f64> = t[open + 1..t.len() - 1].split(',').filter_map(|x| x.trim().parse().ok()).collect();
        match (&t[..open], nums.len()) {
            ("Vector2", 2) => return Var::Nums(5, nums),
            ("Vector3", 3) => return Var::Nums(9, nums),
            ("Color", 4) => return Var::Nums(20, nums),
            ("Color", 3) => return Var::Nums(20, vec![nums[0], nums[1], nums[2], 1.0]),
            _ => {}
        }
    }
    Var::Str(t.trim_matches('"').to_string())
}

pub struct Msg {
    pub name: String,
    pub data: Vec<Var>,
}

pub struct Dbg {
    pub port: u16,
    pub rx: mpsc::Receiver<Msg>,
    stream: Arc<Mutex<Option<TcpStream>>>,
    pub connected: Arc<Mutex<bool>>,
    thread: Arc<std::sync::atomic::AtomicI64>,
}

impl Dbg {
    pub fn listen(ctx: Option<eframe::egui::Context>) -> Option<Dbg> {
        let l = TcpListener::bind("127.0.0.1:0").ok()?;
        let port = l.local_addr().ok()?.port();
        let (tx, rx) = mpsc::channel();
        let stream: Arc<Mutex<Option<TcpStream>>> = Arc::default();
        let connected = Arc::new(Mutex::new(false));
        let (s2, c2) = (stream.clone(), connected.clone());
        std::thread::spawn(move || {
            loop {
                let Ok((mut conn, _)) = l.accept() else { return };
                let _ = conn.set_nodelay(true);
                if let Ok(w) = conn.try_clone() {
                    if let Ok(mut g) = s2.lock() {
                        *g = Some(w);
                    }
                }
                if let Ok(mut c) = c2.lock() {
                    *c = true;
                }
                if let Some(c) = &ctx {
                    c.request_repaint();
                }
                loop {
                    let mut head = [0u8; 4];
                    if conn.read_exact(&mut head).is_err() {
                        break;
                    }
                    let n = u32::from_le_bytes(head) as usize;
                    if n > 64 << 20 {
                        break;
                    }
                    let mut buf = vec![0u8; n];
                    if conn.read_exact(&mut buf).is_err() {
                        break;
                    }
                    if let Some(Var::Arr(a)) = decode(&buf) {
                        if a.len() >= 3 {
                            let name = a[0].text();
                            let data = if let Var::Arr(d) = &a[2] { d.clone() } else { vec![] };
                            if tx.send(Msg { name, data }).is_err() {
                                break;
                            }
                        } else if a.len() == 2 {
                            let name = a[0].text();
                            let data = if let Var::Arr(d) = &a[1] { d.clone() } else { vec![] };
                            if tx.send(Msg { name, data }).is_err() {
                                break;
                            }
                        }
                    }
                    if let Some(c) = &ctx {
                        c.request_repaint();
                    }
                }
                if let Ok(mut c) = c2.lock() {
                    *c = false;
                }
                if let Ok(mut g) = s2.lock() {
                    *g = None;
                }
            }
        });
        Some(Dbg { port, rx, stream, connected, thread: Arc::new(std::sync::atomic::AtomicI64::new(1)) })
    }
    pub fn is_connected(&self) -> bool {
        self.connected.lock().map(|c| *c).unwrap_or(false)
    }
    pub fn set_thread(&self, id: i64) {
        self.thread.store(id, std::sync::atomic::Ordering::Release);
    }
    pub fn send(&self, cmd: &str, data: Vec<Var>) {
        let thread = self.thread.load(std::sync::atomic::Ordering::Acquire);
        let packet = frame(cmd, thread, data);
        if let Ok(mut g) = self.stream.lock() {
            if let Some(s) = g.as_mut() {
                let _ = s.write_all(&packet);
                let _ = s.flush();
            }
        }
    }
}

/// One debugger message: its length, then the encoded [command, thread, data].
// Sent in one write: with no-delay on, a separate length write can reach the game before the body, and Godot 4.7's
// RemoteDebuggerPeerTCP::_read_in drops the connection when the body is not there yet ("Connection lost while reading
// packet payload"), so the game then stops at a breakpoint with no debugger.
pub fn frame(cmd: &str, thread: i64, data: Vec<Var>) -> Vec<u8> {
    let mut packet = vec![0u8; 4];
    encode(&Var::Arr(vec![Var::Str(cmd.into()), Var::Int(thread), Var::Arr(data)]), &mut packet);
    let len = (packet.len() - 4) as u32;
    packet[..4].copy_from_slice(&len.to_le_bytes());
    packet
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/debug/dbg/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/debug/dbg/live.rs"]
mod live;

/// The type of an answer to `evaluate` that is a mistake's message (godot/patches/evaluate.patch).
const MISTAKE: i64 = 4;

/// What the game answered to `evaluate`: the value, or why it could not be worked out.
pub fn evaluated(data: &[Var]) -> Result<Var, String> {
    let value = data.get(3).cloned().unwrap_or(Var::Nil);
    if data.get(1).map(Var::int) == Some(MISTAKE) { Err(value.text()) } else { Ok(value) }
}

pub fn object_fields(data: &[Var]) -> Vec<(u64, Vec<(String, Var)>)> {
    let one = |entry: &[Var]| -> Option<(u64, Vec<(String, Var)>)> {
        let id = match entry.first()? {
            Var::Int(i) => *i as u64,
            Var::Obj(i) => *i,
            _ => return None,
        };
        let Var::Arr(props) = entry.get(2)? else { return None };
        let fields = props
            .iter()
            .filter_map(|p| match p {
                Var::Arr(parts) if parts.len() >= 6 => {
                    let usage = parts[4].int();
                    let shown = usage & (2 | 4 | 4096) != 0 && usage & (64 | 128 | 256) == 0;
                    (shown && !parts[0].text().is_empty())
                        .then(|| (parts[0].text().trim_start_matches("Members/").to_string(), parts[5].clone()))
                }
                _ => None,
            })
            .collect();
        Some((id, fields))
    };
    match data.first() {
        Some(Var::Arr(first)) if matches!(first.first(), Some(Var::Arr(_))) => {
            first.iter().filter_map(|e| if let Var::Arr(entry) = e { one(entry) } else { None }).collect()
        }
        Some(Var::Arr(_)) => data.iter().filter_map(|e| if let Var::Arr(entry) = e { one(entry) } else { None }).collect(),
        _ => one(data).into_iter().collect(),
    }
}
