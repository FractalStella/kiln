use super::*;
use std::process::Stdio;

pub(super) const FRAMES: usize = 8;
pub(super) const W: u32 = 96;
pub(super) const H: u32 = 54;

pub(super) fn sample(second: bool) -> image::RgbaImage {
    image::RgbaImage::from_fn(W, H, |x, y| {
        let (fx, fy) = (x as f32 / W as f32, y as f32 / H as f32);
        if second {
            let stripe = ((x + y) / 12) % 2 == 0;
            return image::Rgba(if (fx - 0.5).powi(2) * 3.2 + (fy - 0.5).powi(2) < 0.09 {
                [250, 236, 200, 255]
            } else if stripe {
                [38, 92, 120, 255]
            } else {
                [30, 70, 96, 255]
            });
        }
        let hill = 0.66 + 0.12 * (fx * 7.0).sin() * 0.5;
        let sun = ((fx - 0.72) * 1.78).powi(2) + (fy - 0.3).powi(2) < 0.022;
        let figure = (fx - 0.3).abs() < 0.07 && fy > 0.45 && fy < 0.86;
        let head = ((fx - 0.3) * 1.78).powi(2) + (fy - 0.38).powi(2) < 0.011;
        image::Rgba(if head {
            [240, 196, 160, 255]
        } else if figure {
            [196, 60, 54, 255]
        } else if fy > hill {
            [70, 128, 66, 255]
        } else if sun {
            [255, 214, 92, 255]
        } else {
            [(120.0 + 120.0 * fy) as u8, (170.0 + 40.0 * fy) as u8, 235, 255]
        })
    })
}

pub(super) fn ids() -> Vec<String> {
    FX.iter()
        .map(|f| format!("fx:{}", f.id))
        .chain(TRANSITIONS.iter().map(|t| format!("tr:{}", t.0)))
        .chain(ANIMS.iter().map(|a| format!("anim:{}", a.0)))
        .chain(["key:chroma", "key:luma", "mask:rectangle", "mask:ellipse", "mask:freehand"].map(String::from))
        .collect()
}

pub(super) fn command(id: &str, a: &str, b: &str) -> Option<Vec<String>> {
    let (kind, name) = id.split_once(':')?;
    let still = |path: &str| ["-loop", "1", "-framerate", "8", "-t", "1", "-i", path].map(String::from).to_vec();
    let mut args: Vec<String> = ["-v", "error"].map(String::from).to_vec();
    let tile = format!("tile={FRAMES}x1");
    let filter = match kind {
        "fx" => {
            args.extend(still(a));
            let fx = render::fx_filter(&Fx::new(name), H as f32 / 360.0, W, H).unwrap_or_else(|| "null".into());
            format!("[0:v]format=yuv420p,{fx},scale={W}:{H},{tile}[v]")
        }
        "tr" => {
            args.extend(still(a));
            args.extend(still(b));
            format!(
                "[0:v]fps=8,format=yuv420p,setsar=1[p];[1:v]fps=8,format=yuv420p,setsar=1[q];[p][q]xfade=transition={name}:duration=0.75:offset=0.125,{tile}[v]"
            )
        }
        "key" => {
            args.extend(still(a));
            args.extend(still(b));
            let key = if name == "luma" {
                "lumakey=threshold=0.9:tolerance=0.14:softness=0.05"
            } else {
                "chromakey=color=0x468042:similarity=0.2:blend=0.05"
            };
            format!("[0:v]format=yuva420p,{key}[k];[1:v][k]overlay,{tile}[v]")
        }
        _ => return None,
    };
    args.extend([
        "-filter_complex".into(),
        filter,
        "-map".into(),
        "[v]".into(),
        "-frames:v".into(),
        "1".into(),
        "-f".into(),
        "image2pipe".into(),
        "-vcodec".into(),
        "png".into(),
        "-".into(),
    ]);
    Some(args)
}

pub(super) fn drawn(id: &str) -> Option<image::RgbaImage> {
    let (kind, name) = id.split_once(':')?;
    let base = sample(false);
    let mut strip = image::RgbaImage::new(W * FRAMES as u32, H);
    for n in 0..FRAMES {
        let t = n as f32 / (FRAMES - 1) as f32;
        let frame = match kind {
            "anim" => {
                let (from, to): ([f32; 4], [f32; 4]) = match name {
                    "zoomin" => ([0.0, 0.0, 1.0, 1.0], [0.18, 0.18, 0.64, 0.64]),
                    "zoomout" => ([0.18, 0.18, 0.64, 0.64], [0.0, 0.0, 1.0, 1.0]),
                    "panright" => ([0.0, 0.1, 0.75, 0.75], [0.25, 0.1, 0.75, 0.75]),
                    "panleft" => ([0.25, 0.1, 0.75, 0.75], [0.0, 0.1, 0.75, 0.75]),
                    _ => ([0.0, 0.0, 1.0, 1.0], [0.1, 0.12, 0.45, 0.45]),
                };
                let r: [f32; 4] = std::array::from_fn(|k| from[k] + (to[k] - from[k]) * t);
                let part = image::imageops::crop_imm(
                    &base,
                    (r[0] * W as f32) as u32,
                    (r[1] * H as f32) as u32,
                    ((r[2] * W as f32) as u32).max(2),
                    ((r[3] * H as f32) as u32).max(2),
                )
                .to_image();
                image::imageops::resize(&part, W, H, image::imageops::FilterType::Triangle)
            }
            "mask" => {
                let shape = SHAPES.iter().position(|s| s.to_lowercase() == name)? as u8;
                let pts = if shape == 2 {
                    vec![[0.2, 0.2], [0.7, 0.15], [0.85, 0.6], [0.45, 0.9], [0.12, 0.62]]
                } else {
                    vec![[0.18, 0.14], [0.82, 0.86]]
                };
                let clip = Clip { masks: vec![Mask { shape, pts, feather: 0.04, ..Mask::default() }], ..Clip::default() };
                let alpha = render::mask_alpha(&clip, 0.0, W, H, true);
                image::RgbaImage::from_fn(W, H, |x, y| {
                    let a = alpha[(y * W + x) as usize] as f32 / 255.0;
                    let p = base.get_pixel(x, y).0;
                    image::Rgba([(p[0] as f32 * a) as u8, (p[1] as f32 * a) as u8, (p[2] as f32 * a) as u8, 255])
                })
            }
            _ => return None,
        };
        image::imageops::replace(&mut strip, &frame, (n as u32 * W) as i64, 0);
    }
    Some(strip)
}

fn make(id: &str, a: &str, b: &str) -> Option<image::RgbaImage> {
    if let Some(strip) = drawn(id) {
        return Some(strip);
    }
    let out =
        crate::ffmpeg::command("ffmpeg").args(command(id, a, b)?).stderr(Stdio::null()).output().ok().filter(|o| o.status.success())?;
    Some(crate::imgfmt::load(&out.stdout).ok()?.to_rgba8())
}

#[derive(Default)]
pub(super) struct Thumbs {
    rx: Option<mpsc::Receiver<(String, Option<image::RgbaImage>)>>,
    done: HashMap<String, Option<egui::TextureHandle>>,
}

impl Thumbs {
    pub(super) fn tick(&mut self, ctx: &egui::Context) {
        if self.rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            let wake = ctx.clone();
            std::thread::spawn(move || {
                let dir = std::env::temp_dir().join(format!("kiln-cut-thumbs-{}", std::process::id()));
                let _ = std::fs::create_dir_all(&dir);
                let (a, b) = (dir.join("a.png"), dir.join("b.png"));
                let _ = sample(false).save(&a);
                let _ = sample(true).save(&b);
                for id in ids() {
                    let made = make(&id, &a.display().to_string(), &b.display().to_string());
                    if tx.send((id, made)).is_err() {
                        break;
                    }
                    wake.request_repaint();
                }
                let _ = std::fs::remove_dir_all(dir);
            });
        }
        if let Some(rx) = &self.rx {
            while let Ok((id, img)) = rx.try_recv() {
                let tex = img.map(|i| {
                    crate::ui::texture::upload(
                        ctx,
                        format!("cut_thumb_{id}"),
                        [i.width() as usize, i.height() as usize],
                        i.as_raw(),
                        egui::TextureOptions::LINEAR,
                    )
                });
                self.done.insert(id, tex);
            }
        }
    }
    pub(super) fn paint(&self, ui: &egui::Ui, rect: Rect, id: &str, moving: bool) {
        let p = ui.painter();
        let Some(Some(t)) = self.done.get(id) else {
            p.rect_filled(rect, 3.0, theme::BACKGROUND);
            p.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                if self.done.contains_key(id) { "no preview" } else { "…" },
                egui::FontId::proportional(crate::theme::text::SMALL),
                theme::TEXT_MUTED,
            );
            return;
        };
        let frame = if moving {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
            (ui.input(|i| i.time) * 8.0) as usize % FRAMES
        } else {
            FRAMES / 2
        };
        let w = 1.0 / FRAMES as f32;
        p.image(t.id(), rect, Rect::from_min_max(pos2(frame as f32 * w, 0.0), pos2((frame + 1) as f32 * w, 1.0)), crate::theme::NO_TINT);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/cut/tabs/cut/thumbs/tests.rs"]
mod tests;
