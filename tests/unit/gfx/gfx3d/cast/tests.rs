use super::super::camera::ViewName;
use super::*;

/// Two triangles over the square from `lo` to `hi` at depth `z`, facing the front camera, on the part `uv` of the picture.
fn square(lo: Vec2, hi: Vec2, z: f32, uv: (Vec2, Vec2)) -> Vec<Tri> {
    let at = |x: f32, y: f32| lo.lerp(hi, 0.0) + (hi - lo) * Vec2::new(x, y);
    let corner = |x: f32, y: f32| (at(x, y).extend(z), Vec2::new(uv.0.x + (uv.1.x - uv.0.x) * x, uv.1.y - (uv.1.y - uv.0.y) * y));
    let tri = |c: [(f32, f32); 3]| {
        let c = c.map(|(x, y)| corner(x, y));
        Tri { at: c.map(|c| c.0), uv: c.map(|c| c.1) }
    };
    vec![tri([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)]), tri([(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)])]
}

fn front(flat: bool) -> Cam {
    if flat {
        Cam { view: ViewName::Front, target: Vec3::ZERO, ortho: 1.0, ..Cam::default() }
    } else {
        Cam { target: Vec3::ZERO, yaw: 0.0, pitch: 0.0, dist: 3.0, ..Cam::default() }
    }
}

const WHOLE: (Vec2, Vec2) = (Vec2::ZERO, Vec2::ONE);
const VIEW: (i32, i32) = (200, 200);

fn all(look: &Look, sheet: &Sheet) -> Vec<Texel> {
    look.texels(sheet, Vec2::ZERO, Vec2::splat(200.0))
}

#[test]
fn a_square_that_fills_the_view_takes_paint_where_it_is_seen() {
    let sheet = Sheet::new(square(Vec2::NEG_ONE, Vec2::ONE, 0.0, WHOLE), (64, 64));
    let look = Look::new(&sheet, &[], &front(true), VIEW, Mat4::IDENTITY);
    let texels = all(&look, &sheet);
    let mut seen = [false; 64 * 64];
    for t in &texels {
        let (x, y) = ((t.i % 64) as f32 + 0.5, (t.i / 64) as f32 + 0.5);
        assert!(t.at.distance(Vec2::new(x, y) * 200.0 / 64.0) < 0.01, "{t:?}");
        assert_eq!(t.takes, 1.0);
        seen[t.i as usize] = true;
    }
    assert!(seen.iter().all(|s| *s));
    let part = look.texels(&sheet, Vec2::splat(50.0), Vec2::splat(75.0));
    assert!(part.iter().all(|t| t.at.min_element() >= 50.0 && t.at.max_element() < 75.0));
    assert!((60..=90).contains(&part.len()), "{}", part.len());
}

#[test]
fn a_stroke_runs_on_across_a_seam() {
    // Side by side in the world, apart and swapped on the picture.
    let mut tris = square(Vec2::new(-1.0, -1.0), Vec2::new(0.0, 1.0), 0.0, (Vec2::new(0.6, 0.0), Vec2::new(0.9, 1.0)));
    tris.extend(square(Vec2::new(0.0, -1.0), Vec2::new(1.0, 1.0), 0.0, (Vec2::new(0.1, 0.0), Vec2::new(0.4, 1.0))));
    let sheet = Sheet::new(tris, (256, 256));
    for flat in [true, false] {
        let look = Look::new(&sheet, &[], &front(flat), VIEW, Mat4::IDENTITY);
        let near = look.texels(&sheet, Vec2::new(98.0, 90.0), Vec2::new(102.0, 110.0));
        let side = |right: bool| near.iter().filter(move |t| (t.i % 256 > 128) == right).map(|t| t.at.x);
        let (left, right) = (side(true).fold(0.0, f32::max), side(false).fold(200.0, f32::min));
        assert!(left > 98.9 && left < 100.01 && right < 101.1 && right > 99.99, "{flat}: {left} {right}");
    }
}

#[test]
fn what_stands_in_front_or_faces_away_takes_no_paint_behind_it() {
    let back = square(Vec2::NEG_ONE, Vec2::ONE, 0.0, WHOLE);
    let sheet = Sheet::new(back.clone(), (64, 64));
    let others: Vec<[Vec3; 3]> = square(Vec2::NEG_ONE, Vec2::new(0.0, 1.0), 0.5, WHOLE).iter().map(|t| t.at).collect();
    for flat in [true, false] {
        let look = Look::new(&sheet, &others, &front(flat), VIEW, Mat4::IDENTITY);
        let texels = all(&look, &sheet);
        assert!(texels.iter().all(|t| t.at.x > 98.0), "{flat}");
        assert!(texels.len() > 1500, "{flat} {}", texels.len());
    }
    let away = back.into_iter().map(|t| Tri { at: [t.at[0], t.at[2], t.at[1]], uv: [t.uv[0], t.uv[2], t.uv[1]] }).collect();
    let sheet = Sheet::new(away, (64, 64));
    assert!(all(&Look::new(&sheet, &[], &front(false), VIEW, Mat4::IDENTITY), &sheet).is_empty());
}

#[test]
fn a_leaning_surface_does_not_shadow_itself() {
    let lean = |p: Vec3| Vec3::new(p.x, p.y * 0.34, p.y * -0.94);
    let tris = square(Vec2::NEG_ONE, Vec2::ONE, 0.0, WHOLE).into_iter().map(|t| Tri { at: t.at.map(lean), uv: t.uv }).collect();
    let sheet = Sheet::new(tris, (64, 64));
    for flat in [true, false] {
        let look = Look::new(&sheet, &[], &front(flat), VIEW, Mat4::IDENTITY);
        let seen: std::collections::HashSet<u32> = all(&look, &sheet).iter().map(|t| t.i).collect();
        assert_eq!(seen.len(), 64 * 64, "{flat}");
    }
}

#[test]
fn paint_goes_a_little_past_the_edge_of_an_island() {
    let sheet = Sheet::new(square(Vec2::splat(-0.9), Vec2::splat(0.9), 0.0, (Vec2::splat(0.25), Vec2::splat(0.75))), (64, 64));
    let look = Look::new(&sheet, &[], &front(true), VIEW, Mat4::IDENTITY);
    let xs: Vec<u32> = all(&look, &sheet).iter().filter(|t| t.i / 64 == 32).map(|t| t.i % 64).collect();
    assert_eq!((xs.iter().min(), xs.iter().max()), (Some(&14), Some(&49)));
}

#[test]
fn a_surface_that_passes_the_eye_and_a_map_without_sense_are_no_trouble() {
    let mut tris = square(Vec2::splat(-50.0), Vec2::splat(50.0), 0.0, WHOLE);
    // A floor that runs under the camera and on behind it.
    for t in &mut tris {
        t.at = t.at.map(|p| Vec3::new(p.x, -1.0, -p.y));
    }
    tris.push(Tri { at: [Vec3::ZERO; 3], uv: [Vec2::ZERO, Vec2::splat(1e9), Vec2::X] });
    tris.push(Tri { at: [Vec3::NAN; 3], uv: [Vec2::NAN; 3] });
    let sheet = Sheet::new(tris, (512, 512));
    let look = Look::new(&sheet, &[], &front(false), VIEW, Mat4::IDENTITY);
    let texels = all(&look, &sheet);
    assert!(texels.len() > 1000 && texels.iter().all(|t| t.at.y > 100.0), "{}", texels.len());
}

#[test]
fn a_mirrored_look_paints_the_other_side() {
    let right = square(Vec2::new(0.2, -1.0), Vec2::new(1.0, 1.0), 0.0, WHOLE);
    let sheet = Sheet::new(right, (64, 64));
    let look = Look::new(&sheet, &[], &front(true), VIEW, Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)));
    let texels = all(&look, &sheet);
    assert!(texels.len() >= 64 * 64 && texels.iter().all(|t| t.at.x < 81.0 && t.takes == 1.0));
}

#[test]
fn halves_that_share_a_map_are_told_from_neighbours() {
    let half = (Vec2::ZERO, Vec2::new(0.5, 1.0));
    let mut tris = square(Vec2::NEG_ONE, Vec2::new(0.0, 1.0), 0.0, half);
    assert!(!(0..64 * 64).any(|i| Sheet::new(tris.clone(), (64, 64)).is_shared(i)));
    tris.extend(square(Vec2::new(0.0, -1.0), Vec2::ONE, 0.0, half));
    let sheet = Sheet::new(tris, (64, 64));
    assert!(sheet.is_shared(64 * 9 + 20) && !sheet.is_shared(64 * 9 + 40));
}

#[test]
fn a_floor_under_the_camera_hides_nothing_above_its_edge() {
    let wall = Sheet::new(square(Vec2::splat(-30.0), Vec2::splat(30.0), -20.0, WHOLE), (512, 512));
    let corner = |x: f32, z: f32| Vec3::new(x, -1.0, z);
    let (a, b, c, d) = (corner(-50.0, 50.0), corner(50.0, 50.0), corner(50.0, -9.0), corner(-50.0, -9.0));
    let look = |others: &[[Vec3; 3]]| all(&Look::new(&wall, others, &front(false), VIEW, Mat4::IDENTITY), &wall);
    // The floor ends 12 away from the camera, well below the middle of the view.
    let (with, without) = (look(&[[a, b, c], [a, c, d]]), look(&[]));
    let edge = without.iter().filter(|t| t.at.y < 105.0).count();
    assert!(edge > 1000);
    assert_eq!(with.iter().filter(|t| t.at.y < 105.0).count(), edge);
    assert!(with.len() < without.len());
}

#[test]
fn the_paint_past_an_edge_is_that_of_the_edge_beside_it() {
    // Almost the whole picture: past its right edge lies the left one, of the same triangle.
    let sheet = Sheet::new(square(Vec2::NEG_ONE, Vec2::ONE, 0.0, (Vec2::new(0.05, 0.0), Vec2::new(0.95, 1.0))), (128, 128));
    let look = Look::new(&sheet, &[], &front(true), VIEW, Mat4::IDENTITY);
    for t in all(&look, &sheet).iter().filter(|t| (20..108).contains(&(t.i / 128))) {
        match t.i % 128 {
            ..5 => assert!(t.at.x < 1.0, "{t:?}"),
            123.. => assert!(t.at.x > 199.0, "{t:?}"),
            _ => {}
        }
    }
}

#[test]
fn a_shirt_close_over_the_skin_keeps_paint_off_it() {
    let lean = |p: Vec3| Vec3::new(p.x, p.y * 0.5, p.y * -0.866 + p.z);
    let skin = square(Vec2::NEG_ONE, Vec2::ONE, 0.0, WHOLE).into_iter().map(|t| Tri { at: t.at.map(lean), uv: t.uv }).collect();
    let sheet = Sheet::new(skin, (64, 64));
    // Two and a half pixels in front of it.
    let shirt: Vec<[Vec3; 3]> = square(Vec2::splat(-1.1), Vec2::splat(1.1), 0.025, WHOLE).iter().map(|t| t.at.map(lean)).collect();
    assert!(all(&Look::new(&sheet, &shirt, &front(true), VIEW, Mat4::IDENTITY), &sheet).is_empty());
}

/// What a stroke on a model costs: `cargo test --release --lib cast_speed -- --ignored --nocapture`
#[test]
#[ignore]
fn cast_speed() {
    let n = 160;
    let step = 2.0 / n as f32;
    let tris: Vec<Tri> = (0..n * n)
        .flat_map(|k| {
            let (x, y) = ((k % n) as f32, (k / n) as f32);
            let lo = Vec2::new(x, y) * step - 1.0;
            let uv = Vec2::new(x, n as f32 - 1.0 - y) / n as f32;
            square(lo, lo + step, 0.0, (uv, uv + 1.0 / n as f32))
        })
        .collect();
    let time = |what: &str, t: std::time::Instant| println!("{what}: {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
    let t = std::time::Instant::now();
    let sheet = Sheet::new(tris, (2048, 2048));
    time("sheet of 51,200 triangles at 2048", t);
    let t = std::time::Instant::now();
    let look = Look::new(&sheet, &[], &front(false), (1200, 800), Mat4::IDENTITY);
    time("look at 1200 x 800", t);
    for r in [10.0, 40.0, 150.0] {
        let t = std::time::Instant::now();
        let found = look.texels(&sheet, Vec2::new(600.0 - r, 400.0 - r), Vec2::new(600.0 + r, 400.0 + r)).len();
        time(&format!("{found} texels under {} pixels", 2.0 * r), t);
    }
}

#[test]
fn every_pixel_knows_the_place_on_the_picture_that_shows_there() {
    // Leaning away, so that the picture does not run evenly over the view.
    let mut tris = square(Vec2::NEG_ONE, Vec2::ONE, 0.0, WHOLE);
    tris.iter_mut().for_each(|t| t.at.iter_mut().for_each(|p| p.z = -0.6 * p.x));
    let sheet = Sheet::new(tris, (64, 64));
    let hides = [[Vec3::new(-1.0, -1.0, 1.0), Vec3::new(0.0, -1.0, 1.0), Vec3::new(-1.0, 0.0, 1.0)]];
    for flat in [true, false] {
        let look = Look::new(&sheet, &hides, &front(flat), VIEW, Mat4::IDENTITY);
        let places = look.places(&sheet);
        let mut met = 0;
        for t in all(&look, &sheet) {
            let place = places[t.at.y as usize * 200 + t.at.x as usize];
            if place.is_finite() {
                let own = Vec2::new((t.i % 64) as f32 + 0.5, (t.i / 64) as f32 + 0.5);
                // Half a pixel off at most, and no texel is smaller than a pixel here.
                assert!(place.distance(own) < 1.0, "{flat}: {place} {own}");
                met += 1;
            }
        }
        assert!(met > 1500, "{met}");
        assert!(places[190 * 200 + 40].is_nan(), "what stands in front hides it");
    }
}

#[test]
fn of_a_thin_plate_only_the_side_in_front_shows() {
    let side = |z: f32, u: f32, turns: bool| {
        let c = [(-1.0, -1.0), (1.0, -1.0), (0.0, 1.0)].map(|(x, y)| (Vec3::new(x, y, z), Vec2::new(u + (x + 1.0) * 0.2, 0.5 - y * 0.4)));
        let c = if turns { [c[0], c[2], c[1]] } else { c };
        Tri { at: c.map(|c| c.0), uv: c.map(|c| c.1) }
    };
    let (ahead, behind, inner) = (side(0.0, 0.0, false), side(-0.004, 0.5, true), side(-0.002, 0.5, false));
    for tris in [vec![ahead.clone(), behind.clone(), inner.clone()], vec![inner, behind, ahead]] {
        let sheet = Sheet::new(tris, (64, 64));
        for flat in [true, false] {
            let places = Look::new(&sheet, &[], &front(flat), VIEW, Mat4::IDENTITY).places(&sheet);
            let met: Vec<_> = places.iter().filter(|p| p.is_finite()).collect();
            assert!(met.len() > 1000 && met.iter().all(|p| p.x < 28.0), "{flat}");
        }
    }
}

#[test]
fn spots_are_all_texels_of_a_part_also_what_is_hidden() {
    let sheet = Sheet::new(square(Vec2::NEG_ONE, Vec2::ONE, 0.0, WHOLE), (64, 64));
    let look = Look::new(&sheet, &[], &front(true), VIEW, Mat4::IDENTITY);
    let spots = look.spots(&sheet, |_| true);
    assert_eq!(spots.iter().map(|s| s.0).collect::<Vec<_>>(), sheet.texels_of(|_| true));
    let at: std::collections::HashMap<u32, Vec2> = spots.into_iter().collect();
    for t in all(&look, &sheet).iter().filter(|t| !sheet.is_shared(t.i)) {
        assert!(at[&t.i].distance(t.at) < 1.0);
    }
    let turned = Look::new(&sheet, &[], &front(true), VIEW, Mat4::from_rotation_y(std::f32::consts::PI));
    assert_eq!(turned.spots(&sheet, |_| true).len(), at.len(), "its back is seen");
}

#[test]
fn a_place_of_the_picture_is_found_on_the_mesh_in_any_repeat() {
    for uv in [WHOLE, (Vec2::splat(2.0), Vec2::splat(3.0)), (Vec2::splat(-1.0), Vec2::ZERO)] {
        let sheet = Sheet::new(square(Vec2::NEG_ONE, Vec2::ONE, 0.0, uv), (64, 64));
        // The picture's top is the mesh's.
        for (place, on) in [(Vec2::new(6.4, 3.2), Vec3::new(-0.8, 0.9, 0.0)), (Vec2::new(48.0, 48.0), Vec3::new(0.5, -0.5, 0.0))] {
            assert!(sheet.on_mesh(place).unwrap().distance(on) < 1e-4, "{uv:?} {place}");
        }
    }
    let half = Sheet::new(square(Vec2::NEG_ONE, Vec2::ONE, 0.0, (Vec2::ZERO, Vec2::splat(0.5))), (64, 64));
    assert_eq!(half.on_mesh(Vec2::splat(48.0)), None, "nothing lies there");
}

#[test]
fn a_flat_look_sees_only_what_is_near_its_plane() {
    let sheet = Sheet::new(square(Vec2::NEG_ONE, Vec2::ONE, 0.0, WHOLE), (64, 64));
    let look = |z: f32| Look::flat(&sheet, Mat4::from_translation(Vec3::Z * z), Vec2::splat(0.5), 0.1, (16, 16), Mat4::IDENTITY);
    let sees = |look: &Look| look.front.iter().any(|f| f.is_finite());
    assert!(sees(&look(0.0)) && !sees(&look(5.0)));
}
#[test]
fn the_density_is_texels_to_a_metre() {
    let sheet = Sheet::new(square(Vec2::NEG_ONE, Vec2::ONE, 0.0, WHOLE), (64, 64));
    assert!((sheet.density(|_| true) - 32.0).abs() < 0.01);
    assert_eq!([sheet.density(|_| false), Sheet::new(vec![], (64, 64)).density(|_| true)], [0.0; 2]);
}
