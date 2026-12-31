use super::*;
use anyhow::Context as _;

pub struct StillState {
    pub open: bool,
    pub width: u32,
    pub height: u32,
    pub transparent: bool,
    pub directions: u32,
    pub fit: bool,
    pub status: String,
}
impl Default for StillState {
    fn default() -> Self {
        StillState { open: false, width: 1024, height: 1024, transparent: true, directions: 1, fit: true, status: String::new() }
    }
}

pub const DIRECTIONS: [u32; 4] = [1, 4, 8, 16];
pub fn sheet_cells(directions: u32) -> (u32, u32) {
    if directions > 8 { (8, directions.div_ceil(8)) } else { (directions.max(1), 1) }
}

pub fn straighten(px: &mut [u8]) {
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a == 0 {
            p[0] = 0;
            p[1] = 0;
            p[2] = 0;
        } else if a < 255 {
            for c in 0..3 {
                p[c] = ((p[c] as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

pub fn place(sheet: &mut [u8], sheet_width: u32, tile: &[u8], size: (u32, u32), at: (u32, u32)) {
    let (w, h) = size;
    for y in 0..h {
        let from = (y * w * 4) as usize;
        let to = (((at.1 * h + y) * sheet_width + at.0 * w) * 4) as usize;
        sheet[to..to + (w * 4) as usize].copy_from_slice(&tile[from..from + (w * 4) as usize]);
    }
}

pub fn framed(scene: &BuildScene, chosen: &[ObjId]) -> Option<(Vec3, Vec3)> {
    let (worlds, shown) = (scene.world_matrices(), scene.effective_visible());
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (i, o) in scene.objects.iter().enumerate() {
        if !o.is_mesh()
            || o.mesh.verts.is_empty()
            || !shown.get(i).copied().unwrap_or(false)
            || o.reference
            || (!chosen.is_empty() && !chosen.contains(&o.id))
        {
            continue;
        }
        for p in &o.mesh.verts {
            let q = worlds[i].transform_point3(Vec3::from(*p));
            lo = lo.min(q);
            hi = hi.max(q);
        }
    }
    (lo.x <= hi.x).then_some((lo, hi))
}

pub fn fill(cam: &camera::Cam, bounds: (Vec3, Vec3), aspect: f32) -> camera::Cam {
    let mut out = cam.clone();
    out.through = None;
    let centre = (bounds.0 + bounds.1) * 0.5;
    out.target = centre;
    let corners: Vec<Vec3> = (0..8)
        .map(|k| {
            Vec3::new(
                if k & 1 == 0 { bounds.0.x } else { bounds.1.x },
                if k & 2 == 0 { bounds.0.y } else { bounds.1.y },
                if k & 4 == 0 { bounds.0.z } else { bounds.1.z },
            )
        })
        .collect();
    let flat_radius = corners
        .iter()
        .map(|c| {
            let d = *c - centre;
            d.x.hypot(d.z)
        })
        .fold(0.0f32, f32::max);
    let tall = (bounds.1.y - bounds.0.y) * 0.5;
    let reach = flat_radius.hypot(tall).max(0.05);
    let need = reach.max(reach / aspect.max(0.05)) * 1.06;
    out.ortho = need;
    let lens = out.fov * 0.5;
    out.dist = if out.flat { need / lens.tan() } else { (need / lens.sin()).max(need * 1.05) };
    out
}

impl BuildTab {
    pub fn still_pixels(
        &mut self,
        scene: &BuildScene,
        shared: &Shared,
        size: (u32, u32),
        transparent: bool,
        directions: u32,
        fit: bool,
    ) -> anyhow::Result<(u32, u32, Vec<u8>)> {
        let (w, h) = (size.0.clamp(16, 4096), size.1.clamp(16, 4096));
        let (cols, rows) = sheet_cells(directions);
        let limit = self.gpu.device.limits().max_texture_dimension_2d;
        if w.max(h) > limit {
            return Err(anyhow::anyhow!("This graphics card draws at most {limit} px"));
        }
        if u64::from(w * cols) * u64::from(h * rows) > 8192 * 8192 {
            return Err(anyhow::anyhow!("That sheet is too big. Pick a smaller size or fewer directions"));
        }
        let chosen: Vec<ObjId> = if self.sel.mode == Mode::Object { self.sel.objs.clone() } else { vec![] };
        let bounds = framed(scene, &chosen).or_else(|| framed(scene, &[]));
        let base = match (fit, bounds) {
            (true, Some(b)) => fill(&self.cam, b, w as f32 / h as f32),
            _ => self.cam.clone(),
        };
        let view = render::ViewOpts {
            grid: false,
            helpers: false,
            wire: false,
            game: true,
            xray: false,
            shading: 0,
            transparent,
            checker: false,
            side_light: false,
            psx: self.view.psx,
            psx_res: self.view.psx_res,
            colors_on: self.view.colors_on,
            colliders: false,
            filter: self.view.filter.clone(),
            filter_on: self.view.filter_on && !transparent,
        };
        let mut round = base.clone();
        if directions > 1 && round.view != camera::ViewName::Persp {
            let height = round.ortho;
            round.free();
            round.flat = true;
            round.dist = height / (round.fov * 0.5).tan();
        }
        let turned: Vec<camera::Cam> = (0..directions.max(1))
            .map(|k| {
                let mut c = round.clone();
                if directions > 1 {
                    c.through = None;
                    c.yaw = round.yaw + k as f32 / directions as f32 * std::f32::consts::TAU;
                }
                c
            })
            .collect();
        let mut sheet = vec![0u8; (w * cols * h * rows * 4) as usize];
        let nothing = Sel::default();
        let empty = helpers::HelperGeo::default();
        for (k, cam) in turned.iter().enumerate() {
            let params = render::FrameParams {
                scene,
                shared,
                cam,
                px: (w, h),
                view: &view,
                sel: &nothing,
                work_y: 0.0,
                hover: Default::default(),
                transient: &empty,
                aside: None,
            };
            self.r.forget_frame();
            self.r.render(&params);
            let (rw, rh, mut px) = self.r.read_pixels().context("Nothing was drawn")?;
            if (rw, rh) != (w, h) {
                let img = image::RgbaImage::from_raw(rw, rh, px).context("Nothing was drawn")?;
                px = image::imageops::resize(&img, w, h, image::imageops::FilterType::Nearest).into_raw();
            }
            if transparent {
                straighten(&mut px);
            } else {
                for p in px.chunks_exact_mut(4) {
                    p[3] = 255;
                }
            }
            place(&mut sheet, w * cols, &px, (w, h), (k as u32 % cols, k as u32 / cols));
        }
        self.r.forget_frame();
        Ok((w * cols, h * rows, sheet))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/gfx/scene3d/render_image/tests.rs"]
mod tests;
