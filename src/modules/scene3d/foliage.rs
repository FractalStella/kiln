fn hash(x: u32, y: u32, s: u32) -> f32 {
    let mut h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)).wrapping_add(s.wrapping_mul(2147483647));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}
fn put(px: &mut [u8], w: u32, x: i32, y: i32, c: [u8; 4]) {
    if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < w {
        let i = ((y as u32 * w + x as u32) * 4) as usize;
        px[i..i + 4].copy_from_slice(&c);
    }
}
fn shade(c: [u8; 3], k: f32) -> [u8; 4] {
    [(c[0] as f32 * k).min(255.0) as u8, (c[1] as f32 * k).min(255.0) as u8, (c[2] as f32 * k).min(255.0) as u8, 255]
}

pub fn generate(tag: &str, w: u32) -> (Vec<u8>, bool) {
    let mut px = vec![0u8; (w * w * 4) as usize];
    let wi = w as i32;
    let alpha;
    match tag {
        "grass" => {
            alpha = true;
            for b in 0..9u32 {
                let x0 = (b as f32 + hash(b, 1, 7) * 0.8) * w as f32 / 9.0;
                let h = (0.45 + hash(b, 2, 7) * 0.5) * w as f32;
                let lean = (hash(b, 3, 7) - 0.5) * 8.0;
                let col = [60 + (hash(b, 4, 7) * 50.0) as u8, 130 + (hash(b, 5, 7) * 70.0) as u8, 40];
                for y in 0..h as i32 {
                    let t = y as f32 / h;
                    let cx = x0 + lean * t * t;
                    let half = (1.0 - t) * 2.2 + 0.4;
                    for dx in (-half.ceil() as i32)..=(half.ceil() as i32) {
                        if (dx as f32).abs() <= half {
                            put(&mut px, w, cx as i32 + dx, wi - 1 - y, shade(col, 0.7 + 0.5 * t));
                        }
                    }
                }
            }
        }
        "leaves" => {
            alpha = true;
            for y in 0..wi {
                for x in 0..wi {
                    let n = hash((x / 3) as u32, (y / 3) as u32, 11) * 0.6 + hash(x as u32, y as u32, 12) * 0.4;
                    if n > 0.28 {
                        let k = 0.6 + hash(x as u32, y as u32, 13) * 0.6;
                        put(&mut px, w, x, y, shade([50, 135, 55], k));
                    }
                }
            }
        }
        "fern" => {
            alpha = true;
            let cx = wi / 2;
            for y in 0..wi {
                put(&mut px, w, cx, wi - 1 - y, shade([40, 110, 45], 0.8));
                let t = y as f32 / wi as f32;
                let span = ((1.0 - t) * 0.5 * w as f32 * 0.9) as i32;
                if y % 3 == 0 {
                    for dx in 1..=span {
                        let yy = wi - 1 - y + dx / 3;
                        for s in [-1, 1] {
                            put(&mut px, w, cx + s * dx, yy, shade([60, 150, 60], 0.7 + hash(dx as u32, y as u32, 3) * 0.5));
                        }
                    }
                }
            }
        }
        "flowers" => {
            alpha = true;
            let cols = [[240, 90, 110], [250, 220, 80], [160, 120, 240], [250, 250, 250]];
            for f in 0..5u32 {
                let x = (6 + (hash(f, 1, 21) * (w as f32 - 12.0)) as i32).min(wi - 4);
                let top = (w as f32 * (0.35 + hash(f, 2, 21) * 0.4)) as i32;
                let c = cols[(f % 4) as usize];
                for y in top..wi {
                    put(&mut px, w, x, y, shade([45, 120, 50], 0.9));
                }
                for dy in -3..=3 {
                    for dx in -3..=3 {
                        if dx * dx + dy * dy <= 9 {
                            put(&mut px, w, x + dx, top + dy, shade(c, 0.85 + hash((x + dx) as u32, (top + dy) as u32, 5) * 0.3));
                        }
                    }
                }
                put(&mut px, w, x, top, [255, 210, 60, 255]);
            }
        }
        "vine" => {
            alpha = true;
            for s in 0..3u32 {
                let x0 = w as f32 * (0.2 + 0.3 * s as f32);
                for y in 0..wi {
                    let x = (x0 + ((y as f32) * 0.2 + s as f32 * 2.0).sin() * 3.0) as i32;
                    put(&mut px, w, x, y, shade([40, 95, 40], 0.9));
                    if y % 6 == (s * 2) as i32 % 6 {
                        for dx in 1..4 {
                            for sg in [-1, 1] {
                                put(&mut px, w, x + sg * dx, y + dx / 2, shade([60, 150, 55], 0.8 + hash(dx as u32, y as u32, 8) * 0.4));
                            }
                        }
                    }
                }
            }
        }
        _ => {
            alpha = false;
            for y in 0..wi {
                for x in 0..wi {
                    let streak = hash((x / 2) as u32, 0, 31);
                    let n = hash(x as u32, (y / 4) as u32, 32);
                    let k = 0.55 + streak * 0.35 + n * 0.2;
                    put(&mut px, w, x, y, shade([110, 78, 48], k));
                }
            }
        }
    }
    (px, alpha)
}
pub fn label(tag: &str) -> &'static str {
    match tag {
        "grass" => "grass",
        "leaves" => "leaves",
        "fern" => "fern",
        "flowers" => "flowers",
        "vine" => "vine",
        _ => "bark",
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/foliage/tests.rs"]
mod tests;
