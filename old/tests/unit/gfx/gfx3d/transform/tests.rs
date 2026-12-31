use super::*;
#[test]
fn typed_maths_works_like_a_calculator() {
    for (text, want) in
        [("2*1.5", 3.0), ("1/3", 1.0 / 3.0), ("-2+5*2", 8.0), ("(1+2)*4", 12.0), ("3*", 3.0), ("-(2)", -2.0), ("7.5", 7.5), ("(2+2", 4.0)]
    {
        assert!((typed_value(text).unwrap() - want).abs() < 1e-5, "{text}");
    }
    assert_eq!(typed_value(""), None);
    assert_eq!(typed_value("-"), None);
    assert_eq!(typed_value("1/0"), None);
    let mut t = String::from("12");
    push_operator(&mut t, "*");
    push_operator(&mut t, "/");
    assert_eq!(t, "12*");
    t.push('1');
    push_dot(&mut t);
    push_dot(&mut t);
    assert_eq!(t, "12*1.");
}
#[test]
fn every_falloff_starts_whole_and_ends_at_nothing() {
    for (shape, name) in PropShape::ALL {
        assert!(shape.weight(2.0, 1.0, 0) == 0.0, "{name}");
        if shape != PropShape::Random {
            assert!((shape.weight(0.0, 1.0, 0) - 1.0).abs() < 1e-5, "{name}");
        }
    }
}
#[test]
fn a_basis_keeps_its_up_and_stays_square() {
    let b = basis_from_up(Vec3::new(1.0, 1.0, 0.0), Vec3::new(1.0, 1.0, 0.0));
    assert!(
        b[1].distance(Vec3::new(1.0, 1.0, 0.0).normalize()) < 1e-5 && b[0].dot(b[1]).abs() < 1e-5 && b[0].cross(b[1]).distance(b[2]) < 1e-5
    );
}
#[test]
fn keys_type_a_number() {
    let mut t = String::new();
    for k in [egui::Key::Num1, egui::Key::Num0, egui::Key::Period, egui::Key::Period, egui::Key::Num5, egui::Key::Minus, egui::Key::A] {
        type_number(&mut t, k);
    }
    assert_eq!(t, "-10.5");
    type_number(&mut t, egui::Key::Backspace);
    type_number(&mut t, egui::Key::Minus);
    assert_eq!(t, "10.");
}
