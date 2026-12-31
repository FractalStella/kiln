use super::settings::{Vals, find};
use super::tips::{Mask, Pic, resolve};
use crate::gfx::brush::settings::key;
use serde::{Deserialize, Serialize};
use std::io::Write;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Brush {
    pub name: String,
    pub author: String,
    pub uuid: String,
    pub vals: Vals,
    pub pics: [Pic; 3],
    /// Where Paint's Brushes panel files it, and one line on what it is for (Kiln's built-in brushes).
    pub group: String,
    pub note: String,
    /// The pack it comes with (`packs::PACKS`); empty for the user's own brushes.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pack: String,
}
impl Default for Brush {
    fn default() -> Self {
        Brush {
            name: "New brush".into(),
            author: String::new(),
            uuid: new_uuid(),
            vals: Vals::default(),
            pics: [
                Pic { builtin: "Round".into(), ..Pic::default() },
                Pic { builtin: "Paper".into(), ..Pic::default() },
                Pic { builtin: "Splatter".into(), ..Pic::default() },
            ],
            group: String::new(),
            note: String::new(),
            pack: String::new(),
        }
    }
}

pub fn new_uuid() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
        ^ (std::process::id() as u64) << 32
        ^ N.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    let mix = |mut z: u64| {
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    let (a, b) = (mix(t), mix(t.wrapping_add(0x1234_5678_9ABC_DEF1)));
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        a >> 32,
        (a >> 16) & 0xFFFF,
        a & 0xFFF,
        0x8000 | (b >> 48) & 0x3FFF,
        b & 0xFFFF_FFFF_FFFF
    )
}

impl Brush {
    /// Equal but for float noise: brushes saved before percents were rounded (about 1e-6 off) still count as the
    /// built-in they came from, so Paint shows no changed dot and Edit in Brushes finds the brush instead of copying it.
    pub fn same_as(&self, other: &Brush) -> bool {
        // Brushes saved before may hold settings Kiln no longer has (other programs'): they change nothing.
        let nums = |b: &Brush| b.vals.n.iter().filter(|(k, _)| find(k).is_some()).count();
        let dyns = |b: &Brush| b.vals.d.iter().filter(|(k, _)| find(k).is_some()).map(|(k, d)| (k.clone(), *d)).collect::<Vec<_>>();
        let close = nums(self) == nums(other)
            && self
                .vals
                .n
                .iter()
                .filter(|(k, _)| find(k).is_some())
                .all(|(k, v)| other.vals.n.get(k).is_some_and(|o| (o - v).abs() < 1e-3));
        close
            && dyns(self) == dyns(other)
            && (&self.name, &self.author, &self.uuid, &self.pics, &self.group, &self.note, &self.pack)
                == (&other.name, &other.author, &other.uuid, &other.pics, &other.group, &other.note, &other.pack)
    }
    pub fn num(&self, id: super::settings::Key) -> f32 {
        self.vals.num(id)
    }
    pub fn on(&self, id: super::settings::Key) -> bool {
        self.num(id) >= 0.5
    }
    pub fn pick(&self, id: super::settings::Key) -> usize {
        self.num(id).max(0.0) as usize
    }
    /// A dynamic, without pen inputs Kiln does not read (brushes saved before may name the airbrush wheel of another
    /// pen).
    pub fn dynm(&self, id: super::settings::Key) -> super::settings::Dyn {
        let mut d = self.vals.dynm(id);
        d.src &= super::settings::SOURCES.iter().fold(0, |m, s| m | s.0);
        d
    }
    /// Locked brush settings: takes the settings of the table sections `sections` (and the picture each shows) from
    /// `from`, so picking another brush leaves them as they were.
    pub fn keep_locked(&mut self, from: &Brush, sections: &[String]) {
        for s in super::settings::TABLE.iter().filter(|s| sections.iter().any(|x| x == s.sec)) {
            let id = s.id.0;
            match from.vals.n.get(id) {
                Some(v) => drop(self.vals.n.insert(id.to_string(), *v)),
                None => drop(self.vals.n.remove(id)),
            }
            match from.vals.d.get(id) {
                Some(d) => drop(self.vals.d.insert(id.to_string(), *d)),
                None => drop(self.vals.d.remove(id)),
            }
        }
        for (slot, sec) in [(0, "Tip shape"), (1, "Grain & texture"), (2, "Dual brush")] {
            if sections.iter().any(|x| x == sec) {
                self.pics[slot] = from.pics[slot].clone();
            }
        }
    }
    pub fn mask(&self, slot: u8) -> Mask {
        resolve(&self.pics[slot as usize], slot)
    }
    /// The tip's edge as points of the unit square (-1..1 both ways), before the brush's roundness and angle: what a
    /// cursor draws. Found by walking out from the middle along rays to the farthest painted point.
    pub fn tip_outline(&self) -> Vec<(f32, f32)> {
        let tip = self.tip_picture();
        let rays = 48;
        (0..rays)
            .map(|i| {
                let a = i as f32 / rays as f32 * std::f32::consts::TAU;
                let (sin, cos) = a.sin_cos();
                let reach = (0..=96)
                    .map(|k| k as f32 / 64.0)
                    .filter(|&t| {
                        let (x, y) = (cos * t, sin * t);
                        x.abs() <= 1.0 && y.abs() <= 1.0 && tip.sample(x * 0.5 + 0.5, y * 0.5 + 0.5, false) > 0.5
                    })
                    .fold(0.0_f32, f32::max);
                (cos * reach, sin * reach)
            })
            .collect()
    }
    pub fn tip_picture(&self) -> Mask {
        if self.vals.pick(key::TIP_KIND) != 1 {
            return self.mask(0);
        }
        let n = 128;
        let hard = self.vals.num(key::HARDNESS) / 100.0;
        let (spikes, gauss) = (self.vals.num(key::TIP_SPIKES).round(), self.vals.on(key::TIP_GAUSS));
        let a = (0..n * n)
            .map(|i| {
                let (x, y) = ((i % n) as f32 + 0.5 - n as f32 / 2.0, (i / n) as f32 + 0.5 - n as f32 / 2.0);
                let r = (x * x + y * y).sqrt() / (n as f32 / 2.0) / super::engine::spike_reach(x, y, spikes);
                let v = if gauss && hard < 0.99 {
                    super::engine::round_fall(r, hard, true)
                } else if hard >= 0.99 {
                    ((1.0 - r) * n as f32 / 2.0 + 0.5).clamp(0.0, 1.0)
                } else {
                    ((1.0 - r) / (1.0 - hard)).clamp(0.0, 1.0).powf(1.4)
                };
                (v * 255.0) as u8
            })
            .collect();
        Mask { w: n, h: n, a }
    }
    pub fn file_stem(&self) -> String {
        crate::util::text::file_name(&self.name, "brush")
    }

    pub fn to_zip(&self) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        let _ = z.start_file("brush.json", o);
        let _ = z.write_all(&serde_json::to_vec_pretty(self).unwrap_or_default());
        for (i, p) in self.pics.iter().enumerate() {
            if !p.png.is_empty() {
                let _ = z.start_file(format!("pic{i}.png"), o);
                let _ = z.write_all(&p.png);
            }
            // An animated tip's later frames: pic0_1.png, pic0_2.png...
            for (n, f) in p.frames.iter().enumerate() {
                let _ = z.start_file(format!("pic{i}_{}.png", n + 1), o);
                let _ = z.write_all(f);
            }
        }
        z.finish().map(|c| c.into_inner()).unwrap_or_default()
    }
    pub fn from_zip(b: &[u8]) -> Option<Brush> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).ok()?;
        // One budget for the whole brush.
        let mut room = 512 << 20;
        let mut read = |z: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, name: &str| -> Option<Vec<u8>> {
            let bytes = crate::util::files::read_up_to(z.by_name(name).ok()?, room).ok()?;
            room -= bytes.len() as u64;
            Some(bytes)
        };
        let mut br: Brush = serde_json::from_slice(&read(&mut z, "brush.json")?).ok()?;
        for i in 0..3 {
            if let Some(png) = read(&mut z, &format!("pic{i}.png")) {
                br.pics[i].png = png;
            }
            br.pics[i].frames.clear();
            let mut n = 1;
            while let Some(png) = read(&mut z, &format!("pic{i}_{n}.png")) {
                br.pics[i].frames.push(png);
                n += 1;
            }
        }
        Some(br)
    }
}

pub fn preset(name: &str) -> Brush {
    let mut b = Brush { name: name.into(), ..Brush::default() };
    let v = &mut b.vals;
    let dynp = |src, min| super::settings::Dyn { src, min, ..Default::default() };
    match name {
        "Inking pen" => {
            v.set(key::SIZE, 10.0);
            v.set(key::SPACING, 5.0);
            v.set(key::TAPER_START, 15.0);
            v.set(key::TAPER_END, 20.0);
            v.set(key::STABILIZE, 30.0);
            v.d.insert("size_dyn".into(), dynp(1, 0.05));
        }
        "Pencil" => {
            v.set(key::SIZE, 8.0);
            b.pics[0].builtin = "Pencil".into();
            v.set(key::TIP_KIND, 0.0);
            v.set(key::SPACING, 8.0);
            v.set(key::GRAIN_ON, 1.0);
            v.set(key::GRAIN_DEPTH, 70.0);
            v.d.insert("size_dyn".into(), dynp(1, 0.6));
            v.d.insert("opacity_dyn".into(), dynp(1 | 2, 0.15));
        }
        "Soft airbrush" => {
            v.set(key::SIZE, 60.0);
            v.set(key::TIP_KIND, 1.0);
            v.set(key::HARDNESS, 0.0);
            v.set(key::FLOW, 12.0);
            v.set(key::SPACING, 6.0);
            v.d.insert("size_dyn".into(), dynp(1, super::kiln::PRESSURE_SIZE_MIN));
            v.d.insert("flow_dyn".into(), dynp(1, 0.0));
        }
        "Chalk" => {
            v.set(key::SIZE, 30.0);
            b.pics[0].builtin = "Chalk".into();
            v.set(key::SPACING, 12.0);
            v.set(key::GRAIN_ON, 1.0);
            b.pics[1].builtin = "Rough".into();
            v.d.insert("angle_dyn".into(), super::settings::Dyn { src: 8, jitter: 1.0, ..Default::default() });
            v.d.insert("opacity_dyn".into(), dynp(1, 0.3));
        }
        "Splatter" => {
            v.set(key::SIZE, 40.0);
            b.pics[0].builtin = "Splatter".into();
            v.set(key::SPACING, 60.0);
            v.set(key::SCATTER, 120.0);
            v.set(key::COUNT, 2.0);
            v.set(key::COUNT_JITTER, 50.0);
            v.set(key::SPRAY_ON, 1.0);
            v.d.insert("angle_dyn".into(), super::settings::Dyn { src: 8, jitter: 1.0, ..Default::default() });
            v.d.insert("size_dyn".into(), super::settings::Dyn { src: 1 | 8, min: 0.3, jitter: 0.6, ..Default::default() });
        }
        "Watercolour" => {
            v.set(key::SIZE, 50.0);
            v.set(key::TIP_KIND, 1.0);
            v.set(key::HARDNESS, 30.0);
            v.set(key::FLOW, 35.0);
            v.set(key::OPACITY, 70.0);
            v.set(key::WC_ON, 1.0);
            v.set(key::MIX_ON, 1.0);
            v.set(key::GRAIN_ON, 1.0);
            v.set(key::GRAIN_DEPTH, 40.0);
        }
        "Flat paint" => {
            v.set(key::SIZE, 36.0);
            b.pics[0].builtin = "Flat bristle".into();
            v.set(key::SPACING, 4.0);
            v.d.insert("angle_dyn".into(), dynp(32, 0.0));
            v.set(key::MIX_ON, 1.0);
            v.set(key::PAINT_AMOUNT, 70.0);
            v.d.insert("size_dyn".into(), dynp(1, 0.5));
        }
        "Calligraphy" => {
            v.set(key::SIZE, 26.0);
            v.set(key::TIP_KIND, 1.0);
            v.set(key::ROUNDNESS, 22.0);
            v.set(key::ANGLE, 40.0);
            v.set(key::SPACING, 3.0);
            v.d.insert("size_dyn".into(), dynp(1, 0.3));
        }
        _ => {}
    }
    b
}
pub const PRESETS: &[&str] = &["Inking pen", "Pencil", "Soft airbrush", "Chalk", "Splatter", "Watercolour", "Flat paint", "Calligraphy"];
