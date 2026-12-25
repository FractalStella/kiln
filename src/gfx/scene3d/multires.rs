use super::*;
use super::{emesh::EMesh, meshplus, meshtools};
use anyhow::Context as _;
use glam::{Mat3, Mat4, Vec3};
use serde::{Deserialize, Serialize};

pub const MOST_FACES: usize = 400_000;
pub const MOST_LEVELS: u8 = 6;

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
pub fn pack(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= c.len() {
                out.push(ABC[((n >> (18 - 6 * k)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}
pub fn unpack(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0u32);
    for ch in text.bytes().filter(|c| *c != b'=') {
        let v = ABC.iter().position(|a| *a == ch)? as u32;
        held = (held << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bytes(pub Arc<Vec<u8>>);
impl Serialize for Bytes {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&pack(&self.0))
    }
}
impl<'de> Deserialize<'de> for Bytes {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        unpack(&text).map(|b| Bytes(Arc::new(b))).ok_or_else(|| serde::de::Error::custom("damaged multiresolution data"))
    }
}

fn floats(v: &[[f32; 3]]) -> Bytes {
    Bytes(Arc::new(v.iter().flat_map(|p| p.iter().flat_map(|c| c.to_le_bytes())).collect()))
}
fn points(b: &Bytes) -> Vec<[f32; 3]> {
    b.0.chunks_exact(12).map(|c| [0, 1, 2].map(|k| f32::from_le_bytes([c[k * 4], c[k * 4 + 1], c[k * 4 + 2], c[k * 4 + 3]]))).collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Multires {
    pub current: u8,
    pub base: Bytes,
    pub offsets: Vec<Bytes>,
}

fn frames(m: &EMesh) -> Vec<Mat3> {
    let normals = meshplus::vertex_normals(m);
    let mut next = vec![u32::MAX; m.verts.len()];
    for f in &m.faces {
        for k in 0..f.v.len() {
            let (a, b) = (f.v[k] as usize, f.v[(k + 1) % f.v.len()]);
            next[a] = next[a].min(b);
            let b = b as usize;
            next[b] = next[b].min(a as u32);
        }
    }
    (0..m.verts.len())
        .map(|i| {
            let n = if normals[i] == Vec3::ZERO { Vec3::Y } else { normals[i] };
            let toward =
                next.get(i).and_then(|&j| m.verts.get(j as usize)).map(|p| Vec3::from(*p) - Vec3::from(m.verts[i])).unwrap_or(Vec3::X);
            let t = (toward - n * toward.dot(n)).try_normalize().unwrap_or_else(|| n.any_orthonormal_vector());
            Mat3::from_cols(t, n.cross(t), n)
        })
        .collect()
}

fn moved(under: &EMesh, offsets: &[[f32; 3]]) -> EMesh {
    let mut out = under.clone();
    if offsets.len() == out.verts.len() {
        let f = frames(under);
        for (i, p) in out.verts.iter_mut().enumerate() {
            *p = (Vec3::from(*p) + f[i] * Vec3::from(offsets[i])).to_array();
        }
    }
    out
}

fn differences(under: &EMesh, over: &EMesh) -> Vec<[f32; 3]> {
    let f = frames(under);
    under
        .verts
        .iter()
        .zip(&over.verts)
        .enumerate()
        .map(|(i, (a, b))| (f[i].transpose() * (Vec3::from(*b) - Vec3::from(*a))).to_array())
        .collect()
}

impl Multires {
    pub fn new(mesh: &EMesh) -> Multires {
        Multires { current: 0, base: Bytes(Arc::new(model::encode_mesh(mesh, &[]))), offsets: vec![] }
    }
    pub fn top(&self) -> u8 {
        self.offsets.len() as u8
    }
    fn base_mesh(&self) -> Option<EMesh> {
        model::decode_mesh(&self.base.0, &mut [])
    }
    pub fn build(&self, level: u8) -> Option<EMesh> {
        let mut m = self.base_mesh()?;
        for k in 0..usize::from(level.min(self.top())) {
            let under = meshtools::catmull_clark(&m);
            m = moved(&under, &points(&self.offsets[k]));
        }
        Some(m)
    }
    pub fn capture(&mut self, mesh: &EMesh) -> anyhow::Result<()> {
        if self.current == 0 {
            let had = self.base_mesh();
            let reshaped = had.as_ref().is_some_and(|b| {
                b.verts.len() != mesh.verts.len()
                    || b.faces.len() != mesh.faces.len()
                    || b.faces.iter().zip(&mesh.faces).any(|(a, b)| a.v != b.v)
            });
            if reshaped {
                self.offsets.clear();
            }
            self.base = Bytes(Arc::new(model::encode_mesh(mesh, &[])));
            return Ok(());
        }
        let below = self.build(self.current - 1).context("The lower levels are damaged")?;
        let under = meshtools::catmull_clark(&below);
        if under.verts.len() != mesh.verts.len() {
            return Err(anyhow::anyhow!(
                "Vertices were added or removed at level {}. Undo that, or use Apply to keep this mesh and drop the levels",
                self.current
            ));
        }
        let k = usize::from(self.current - 1);
        let fresh = differences(&under, mesh);
        let old = points(&self.offsets[k]);
        if old.len() != fresh.len() || old.iter().zip(&fresh).any(|(a, b)| Vec3::from(*a).distance(Vec3::from(*b)) > 1e-6) {
            self.offsets[k] = floats(&fresh);
        }
        Ok(())
    }
    pub fn add_level(&mut self, mesh: &EMesh) -> anyhow::Result<EMesh> {
        self.capture(mesh)?;
        if self.top() >= MOST_LEVELS {
            return Err(anyhow::anyhow!("{MOST_LEVELS} levels is the most"));
        }
        let highest = self.build(self.top()).context("The levels are damaged")?;
        let corners: usize = highest.faces.iter().map(|f| f.v.len()).sum();
        if corners > MOST_FACES {
            return Err(anyhow::anyhow!("The next level would have {corners} faces: too many to sculpt smoothly"));
        }
        let count = meshtools::catmull_clark(&highest).verts.len();
        self.offsets.push(floats(&vec![[0.0; 3]; count]));
        self.current = self.top();
        self.build(self.current).ok_or_else(|| anyhow::anyhow!("The levels are damaged"))
    }
    pub fn switch(&mut self, mesh: &EMesh, level: u8) -> anyhow::Result<EMesh> {
        self.capture(mesh)?;
        self.current = level.min(self.top());
        self.build(self.current).ok_or_else(|| anyhow::anyhow!("The levels are damaged"))
    }
    pub fn delete_higher(&mut self, mesh: &EMesh) -> anyhow::Result<()> {
        self.capture(mesh)?;
        self.offsets.truncate(usize::from(self.current));
        Ok(())
    }
    /// Moves every level the same way, with the detail on it. Not for a mirroring `by`: that turns the faces round, and with
    /// them the order of the finer points.
    pub fn move_points(&mut self, by: Mat4) {
        let Some(mut levels) = (0..=self.top()).map(|k| self.build(k)).collect::<Option<Vec<_>>>() else { return };
        for p in levels.iter_mut().flat_map(|m| &mut m.verts) {
            *p = by.transform_point3(Vec3::from(*p)).to_array();
        }
        self.base = Bytes(Arc::new(model::encode_mesh(&levels[0], &[])));
        self.offsets = levels.windows(2).map(|w| floats(&differences(&meshtools::catmull_clark(&w[0]), &w[1]))).collect();
    }
    pub fn reshape_below(&mut self, mesh: &EMesh) -> anyhow::Result<EMesh> {
        self.capture(mesh)?;
        for level in (1..=self.current).rev() {
            let above = self.build(level).context("The levels are damaged")?;
            let mut below = self.build(level - 1).context("The levels are damaged")?;
            for _ in 0..6 {
                let smooth = meshtools::catmull_clark(&below);
                for (i, p) in below.verts.iter_mut().enumerate() {
                    if let (Some(want), Some(got)) = (above.verts.get(i), smooth.verts.get(i)) {
                        *p = (Vec3::from(*p) + Vec3::from(*want) - Vec3::from(*got)).to_array();
                    }
                }
            }
            if level == 1 {
                self.base = Bytes(Arc::new(model::encode_mesh(&below, &[])));
            } else {
                let under = meshtools::catmull_clark(&self.build(level - 2).context("The levels are damaged")?);
                self.offsets[usize::from(level - 2)] = floats(&differences(&under, &below));
            }
            let under = meshtools::catmull_clark(&self.build(level - 1).context("The levels are damaged")?);
            self.offsets[usize::from(level - 1)] = floats(&differences(&under, &above));
        }
        self.build(self.current).ok_or_else(|| anyhow::anyhow!("The levels are damaged"))
    }
}

fn give(scene: &mut BuildScene, id: ObjId, mesh: EMesh, levels: Option<Multires>) {
    let Some(o) = scene.obj_mut(id) else { return };
    if let Some(skin) = o.skin.as_mut() {
        if skin.j.len() == o.mesh.verts.len() && mesh.verts.len() != o.mesh.verts.len() {
            let (j, w) = model::transfer_weights_ex(&o.mesh.verts, &skin.j, &skin.w, &mesh.verts, false);
            skin.j = j;
            skin.w = w;
        }
    }
    o.mesh = Arc::new(mesh);
    o.rev = model::next_gen();
    o.multires = levels.map(Box::new);
    scene.touch();
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Add,
    To(u8),
    DeleteHigher,
    ReshapeBelow,
    Apply,
}

pub fn act(scene: &mut BuildScene, id: ObjId, step: Step) -> anyhow::Result<String> {
    let o = scene.obj(id).filter(|o| o.is_mesh() && !o.mesh.faces.is_empty()).context("Select a mesh")?;
    if !o.morphs.is_empty() {
        return Err(anyhow::anyhow!("Remove the shape keys first: they cannot follow a change of level"));
    }
    let mesh = (*o.mesh).clone();
    let had = o.multires.as_deref().cloned();
    if step == Step::Apply {
        if had.is_none() {
            return Err(anyhow::anyhow!("There are no levels to apply"));
        }
        give(scene, id, mesh, None);
        return Ok("Kept the shown level and removed the others".into());
    }
    let mut levels = had.unwrap_or_else(|| Multires::new(&mesh));
    let (mesh, told) = match step {
        Step::Add => {
            let m = levels.add_level(&mesh)?;
            (m, format!("Level {} of {}", levels.current, levels.top()))
        }
        Step::To(l) => {
            if l > levels.top() {
                return Err(anyhow::anyhow!("That level does not exist yet"));
            }
            let before = levels.top();
            let m = levels.switch(&mesh, l)?;
            let told = if levels.top() < before {
                "The simple form gained or lost faces, so the finer levels were dropped (Ctrl+Z brings them back)".to_string()
            } else {
                format!("Level {} of {}", levels.current, levels.top())
            };
            (m, told)
        }
        Step::DeleteHigher => {
            levels.delete_higher(&mesh)?;
            (mesh, "Removed the higher levels".to_string())
        }
        Step::ReshapeBelow => {
            let m = levels.reshape_below(&mesh)?;
            (m, "The lower levels now follow the sculpted form".to_string())
        }
        Step::Apply => unreachable!(),
    };
    give(scene, id, mesh, Some(levels));
    Ok(told)
}

impl BuildTab {
    pub(super) fn multires_step(&mut self, scene: &mut BuildScene, step: Step) {
        let Some(id) = self.sel.active() else {
            crate::modules::notify_brief("Select a mesh");
            return;
        };
        match act(scene, id, step) {
            Ok(told) => {
                self.sel.clear_sub();
                self.sel.touch();
                self.commit(scene, "multiresolution");
                crate::modules::notify_brief(told);
            }
            Err(e) => crate::modules::notify_brief(format!("{e:#}")),
        }
    }

    pub(super) fn multires_rows(&mut self, ui: &mut egui::Ui, scene: &mut BuildScene) {
        let Some(o) = self.sel.active().and_then(|i| scene.obj(i)).filter(|o| o.is_mesh()) else {
            ui.small("Select a mesh");
            return;
        };
        let state = o.multires.as_ref().map(|m| (m.current, m.top()));
        let faces = o.mesh.faces.len();
        let mut step = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Levels");
            if let Some((current, top)) = state {
                for l in 0..=top {
                    if crate::theme::kit::selectable_label(ui, current == l, l.to_string())
                        .on_hover_text(if l == 0 { "The simple form" } else { "Finer detail" })
                        .clicked()
                        && l != current
                    {
                        step = Some(Step::To(l));
                    }
                }
            }
            if crate::theme::btn_any(ui, "Add level")
                .on_hover_text("Splits every face again. Detail sculpted on a high level is kept while you work on a lower one")
                .clicked()
            {
                step = Some(Step::Add);
            }
        });
        if let Some((current, top)) = state {
            ui.horizontal_wrapped(|ui| {
                if crate::theme::btn_if(ui, current < top, crate::theme::danger("Delete higher"))
                    .on_disabled_hover_text("You are already on the highest level")
                    .clicked()
                {
                    step = Some(Step::DeleteHigher);
                }
                if ui
                    .add_enabled(current > 0, crate::theme::kit::Button::new("Reshape lower levels"))
                    .on_disabled_hover_text("There is no lower level to reshape")
                    .on_hover_text("Moves the simpler levels to match what you sculpted")
                    .clicked()
                {
                    step = Some(Step::ReshapeBelow);
                }
                if crate::theme::btn(ui, "Apply").on_hover_text("Keeps the shown level as the real mesh").clicked() {
                    step = Some(Step::Apply);
                }
            });
            ui.small(crate::util::text::pl(format!(
                "{faces} face(s) at level {current}. Page Up and Page Down change level while sculpting"
            )));
        }
        if let Some(s) = step {
            self.multires_step(scene, s);
        }
    }

    pub(super) fn multires_key(&mut self, scene: &mut BuildScene, up: bool) -> bool {
        let Some((current, top)) =
            self.sel.active().and_then(|i| scene.obj(i)).and_then(|o| o.multires.as_ref().map(|m| (m.current, m.top())))
        else {
            return false;
        };
        let to = if up { current.saturating_add(1).min(top) } else { current.saturating_sub(1) };
        if to != current {
            self.multires_step(scene, Step::To(to));
        } else {
            crate::modules::notify_brief(if up { "Already at the highest level" } else { "Already at the lowest level" });
        }
        true
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/multires/tests.rs"]
mod tests;
