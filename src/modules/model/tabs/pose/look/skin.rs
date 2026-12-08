use super::*;
use std::sync::Arc;

type Picture = Arc<image::RgbaImage>;

static LOADED: std::sync::Mutex<Option<HashMap<String, Option<Picture>>>> = std::sync::Mutex::new(None);

pub fn picture(path: &str) -> Option<Picture> {
    if path.is_empty() {
        return None;
    }
    let mut held = LOADED.lock().ok()?;
    held.get_or_insert_with(HashMap::new)
        .entry(path.to_string())
        .or_insert_with(|| {
            let opened = image::open(path).ok()?.to_rgba8();
            let big = opened.width().max(opened.height()) > 2048;
            let kept = if big { image::imageops::resize(&opened, 2048, 2048, image::imageops::FilterType::Triangle) } else { opened };
            Some(Arc::new(kept))
        })
        .clone()
}

pub fn forget(path: &str) {
    if let Ok(mut held) = LOADED.lock()
        && let Some(all) = held.as_mut()
    {
        all.remove(path);
    }
}

pub fn wrap_point(v: Vec3, tall: f32) -> [f32; 2] {
    [v.x.atan2(v.z) / std::f32::consts::TAU + 0.5, (1.0 - v.y / tall.max(1e-4)).clamp(0.0, 1.0)]
}

pub fn unwrap_body(rest: &[Vec3], triangles: &[[u32; 3]], tall: f32) -> (Vec<usize>, Vec<[f32; 2]>, Vec<[u32; 3]>) {
    let mut source: Vec<usize> = (0..rest.len()).collect();
    let mut uv: Vec<[f32; 2]> = rest.iter().map(|v| wrap_point(*v, tall)).collect();
    let mut past: HashMap<u32, u32> = HashMap::new();
    let mut made = Vec::with_capacity(triangles.len());
    for t in triangles {
        let across = t.map(|i| uv[i as usize][0]);
        let wide = across.iter().fold(f32::MIN, |a, b| a.max(*b)) - across.iter().fold(f32::MAX, |a, b| a.min(*b));
        let mut out = *t;
        if wide > 0.5 {
            for (k, i) in t.iter().enumerate() {
                if across[k] < 0.5 {
                    out[k] = *past.entry(*i).or_insert_with(|| {
                        source.push(*i as usize);
                        uv.push([uv[*i as usize][0] + 1.0, uv[*i as usize][1]]);
                        source.len() as u32 - 1
                    });
                }
            }
        }
        made.push(out);
    }
    (source, uv, made)
}

pub fn colour_at(picture: &image::RgbaImage, uv: [f32; 2], under: [f32; 3]) -> [f32; 3] {
    let x = (uv[0].rem_euclid(1.0) * picture.width() as f32) as u32;
    let y = (uv[1].clamp(0.0, 1.0) * picture.height() as f32) as u32;
    let found = picture.get_pixel(x.min(picture.width() - 1), y.min(picture.height() - 1)).0;
    let cover = found[3] as f32 / 255.0;
    [0, 1, 2].map(|i| under[i] + (found[i] as f32 / 255.0 - under[i]) * cover)
}

pub fn flattened(picture: &image::RgbaImage, under: [u8; 3]) -> image::RgbaImage {
    let mut out = picture.clone();
    for pixel in out.pixels_mut() {
        let cover = pixel.0[3] as f32 / 255.0;
        for i in 0..3 {
            pixel.0[i] = (under[i] as f32 + (pixel.0[i] as f32 - under[i] as f32) * cover) as u8;
        }
        pixel.0[3] = 255;
    }
    out
}

pub fn template(rest: &[Vec3], triangles: &[[u32; 3]], tall: f32, side: u32) -> image::RgbaImage {
    let (_, uv, made) = unwrap_body(rest, triangles, tall);
    let mut out = image::RgbaImage::from_pixel(side, side, image::Rgba([0, 0, 0, 0]));
    for t in made {
        for k in 0..3 {
            let (a, b) = (uv[t[k] as usize], uv[t[(k + 1) % 3] as usize]);
            let steps = (((a[0] - b[0]).abs().max((a[1] - b[1]).abs())) * side as f32).ceil().max(1.0) as u32;
            for s in 0..=steps {
                let f = s as f32 / steps as f32;
                let x = ((a[0] + (b[0] - a[0]) * f).rem_euclid(1.0) * side as f32) as u32;
                let y = ((a[1] + (b[1] - a[1]) * f).clamp(0.0, 1.0) * side as f32) as u32;
                out.put_pixel(x.min(side - 1), y.min(side - 1), image::Rgba([60, 40, 30, 255]));
            }
        }
    }
    out
}
