use super::*;
fn clip(n: usize, alpha: bool, many: bool) -> Clip {
    let (w, h) = (24usize, 16usize);
    let frames = (0..n)
        .map(|f| {
            (0..w * h)
                .flat_map(|i| {
                    let (x, y) = (i % w, i / w);
                    let a = if alpha && x < 4 { 0 } else { 255 };
                    if many {
                        [(x * 10 + f * 3) as u8, (y * 15) as u8, ((x + y) * 5) as u8, a]
                    } else {
                        [if (x + f) % 2 == 0 { 255 } else { 20 }, (y * 8) as u8, 40, a]
                    }
                })
                .collect()
        })
        .collect();
    Clip::fixed_fps(w as u32, h as u32, frames, 12.0)
}
#[test]
fn delays_track_timeline() {
    let d = gif_delays_cs(&vec![1000.0 / 12.0; 12]);
    assert_eq!(d.iter().map(|x| *x as u32).sum::<u32>(), 100);
    assert!(d.iter().all(|x| *x == 8 || *x == 9));
}
#[test]
fn gif_roundtrip_exact_palette_with_alpha() {
    let c = clip(4, true, false);
    let g = gif(&c).unwrap();
    assert_eq!(&g[..6], b"GIF89a");
    assert_eq!(*g.last().unwrap(), 0x3B);
    let q = quantize(&c, true);
    assert_eq!(q.transparent, Some(255));
    for (f, px) in q.frames.iter().zip(&c.frames) {
        for (i, p) in px.chunks_exact(4).enumerate() {
            if p[3] == 0 {
                assert_eq!(f[i], 255);
            } else {
                assert_eq!(q.palette[f[i] as usize], [p[0], p[1], p[2]]);
            }
        }
    }
    let enc = lzw(&q.frames[0]).unwrap();
    let dec = weezl::decode::Decoder::new(weezl::BitOrder::Lsb, 8).decode(&enc).unwrap();
    assert_eq!(dec, q.frames[0]);
}
#[test]
fn gif_many_colours_close() {
    let c = clip(3, false, true);
    let q = quantize(&c, false);
    assert!(q.transparent.is_none());
    let mut err = 0u64;
    let mut n = 0u64;
    for (f, px) in q.frames.iter().zip(&c.frames) {
        for (i, p) in px.chunks_exact(4).enumerate() {
            let pc = q.palette[f[i] as usize];
            for k in 0..3 {
                err += (pc[k] as i32 - p[k] as i32).unsigned_abs() as u64;
                n += 1;
            }
        }
    }
    assert!((err as f64 / n as f64) < 12.0, "mean abs error {}", err as f64 / n as f64);
    gif(&c).unwrap();
}
#[test]
fn apng_first_frame_decodes_and_structure() {
    let c = clip(3, true, true);
    let b = apng(&c).unwrap();
    let im = image::load_from_memory(&b).unwrap().to_rgba8();
    assert_eq!((im.width(), im.height()), (24, 16));
    for (a, b) in im.pixels().zip(c.frames[0].chunks_exact(4)) {
        assert_eq!(a.0[3], b[3]);
        if b[3] > 0 {
            assert_eq!(&a.0[..3], &b[..3]);
        }
    }
    let s = String::from_utf8_lossy(&b);
    assert_eq!(s.matches("fcTL").count(), 3);
    assert_eq!(s.matches("fdAT").count(), 2);
    assert!(s.contains("acTL"));
}
