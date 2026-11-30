use super::*;
fn grid() -> EMesh {
    emesh::make_plane(2.0, 2.0, 8, 8)
}
#[test]
fn blend_modes_do_what_their_names_say() {
    let a = [0.5, 0.25, 1.0];
    assert_eq!(Blend::Multiply.apply(a, [0.5; 3], 1.0), [0.25, 0.125, 0.5]);
    assert_eq!(Blend::Add.apply(a, [0.5; 3], 1.0), [1.0, 0.75, 1.0]);
    assert_eq!(Blend::Subtract.apply(a, [0.5; 3], 1.0), [0.0, 0.0, 0.5]);
    assert_eq!(Blend::Mix.apply(a, [0.0; 3], 0.0), a);
    for (b, name) in Blend::ALL {
        assert!(b.apply(a, [0.7, 0.2, 0.9], 0.6).iter().all(|c| (0.0..=1.0).contains(c)), "{name}");
    }
}
#[test]
fn paint_blur_smear_fill_and_gradient() {
    let mut m = grid();
    let dot = Dab { centre: Vec3::ZERO, radius: 0.4, strength: 1.0, colour: [1.0, 0.0, 0.0], travel: Vec3::X * 0.2 };
    assert!(dab(&mut m, Brush::Paint, Blend::Mix, &dot, None) > 0);
    let middle = sample(&m, Vec3::ZERO).unwrap();
    assert!(middle[1] < 0.05);
    let mut blurred = m.clone();
    for _ in 0..3 {
        dab(&mut blurred, Brush::Blur, Blend::Mix, &dot, None);
    }
    assert!(sample(&blurred, Vec3::ZERO).unwrap()[1] > middle[1]);
    let mut smeared = m.clone();
    let right = Vec3::new(0.25, 0.0, 0.0);
    let before = sample(&smeared, right).unwrap()[1];
    for _ in 0..3 {
        dab(&mut smeared, Brush::Smear, Blend::Mix, &dot, None);
    }
    assert!(sample(&smeared, right).unwrap()[1] < before);
    let mut even = m.clone();
    dab(&mut even, Brush::Average, Blend::Mix, &dot, None);
    assert!(sample(&even, Vec3::ZERO).unwrap()[1] > 0.1);
    let only: HashSet<usize> = [0].into();
    let mut one = grid();
    assert_eq!(fill(&mut one, Blend::Mix, [0.0; 3], 1.0, Some(&only)), 4);
    let mut ramp = grid();
    let xs: Vec<f32> = ramp.verts.iter().map(|p| (p[0] + 1.0) / 2.0).collect();
    gradient(&mut ramp, Blend::Mix, ([0.0; 3], [1.0; 3]), 1.0, |v| xs[v as usize], None);
    assert!(sample(&ramp, Vec3::new(-1.0, 0.0, 0.0)).unwrap()[0] < 0.01 && sample(&ramp, Vec3::new(1.0, 0.0, 0.0)).unwrap()[0] > 0.99);
    assert_eq!(along_line([5.0, 3.0], [0.0, 0.0], [10.0, 0.0]), 0.5);
}
