use super::super::pages::{Role, faces};
use super::super::paper::Booklet;
use super::*;

/// Every size down to one pixel, over white where the picture is clear.
#[test]
fn a_page_is_made_at_every_size() {
    let p = Printed::new(300, 200, &[0; 300 * 200 * 4], 100).unwrap();
    let sizes: Vec<(u32, u32)> = p.levels.iter().map(|l| (l.0, l.1)).collect();
    assert_eq!(sizes, [(100, 67), (50, 33), (25, 16), (12, 8), (6, 4), (3, 2), (1, 1)]);
    assert!(p.levels.iter().all(|(w, h, px)| px.len() == (w * h * 4) as usize && px.iter().all(|v| *v == 255)));
    assert!(Printed::new(0, 0, &[], 100).is_none());
}

/// Seen from straight above, a flat page keeps the colours of its picture and an open booklet shows both pages.
#[test]
fn an_open_booklet_shows_its_pages_in_their_own_colours() {
    let (gpu, rs) = crate::test_support::gpu::headless();
    let mut r = Renderer::new(&gpu);
    let colours = [[200u8, 40, 40], [40, 160, 60], [50, 70, 210], [240, 200, 30]];
    let skins: Vec<Skin> =
        colours.iter().map(|c| r.skin(&gpu, &Printed::new(8, 8, &[c[0], c[1], c[2], 255].repeat(64), 8).unwrap())).collect();
    let faces = faces(&[Role::Page; 4]);
    let mesh = Booklet { faces: &faces, turns: &[1.0, 0.0], shape: 0.7, right_to_left: false }.mesh();
    let cam = Cam::orbit_about(glam::Vec3::ZERO, 0.0, 1.54, 4.0, 40f32.to_radians(), 0.05, 100.0);
    let size = (256, 256);
    r.draw(&gpu, &rs, size, &cam, &mesh, Look { table: egui::Color32::BLACK, gloss: 0.0 }, |k| skins.get(k));
    let px = gpu.read_texture(&r.target.as_ref().unwrap().color, size, 4);
    let at = |x: u32, y: u32| {
        let i = ((y * size.0 + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2]]
    };
    for (x, want) in [(75, colours[1]), (181, colours[2])] {
        let got = at(x, 128);
        assert!(got.iter().zip(want).all(|(a, b)| a.abs_diff(b) < 14), "at {x}: {got:?}, the picture has {want:?}");
    }
    assert!(at(128, 4).iter().all(|c| *c < 12), "the table is around it");
}
