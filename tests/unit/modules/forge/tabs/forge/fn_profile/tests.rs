use super::*;

#[test]
fn frames_add_up_time_per_function() {
    let mut found = Functions::default();
    found.take_name(&[Var::Str("res://player.gd::12::_process".into()), Var::Int(0)]);
    let frame = |own: f64| {
        let mut data = vec![Var::Int(1), Var::Float(0.0), Var::Float(0.0), Var::Float(0.0), Var::Float(0.0), Var::Float(0.0), Var::Int(1)];
        data.extend([Var::Str("physics".into()), Var::Int(2), Var::Str("step".into()), Var::Float(0.1)]);
        data.extend([Var::Int(5), Var::Int(0), Var::Int(3), Var::Float(own), Var::Float(own * 2.0), Var::Float(0.0)]);
        data
    };
    assert!(found.take_frame(&frame(0.25)));
    assert!(found.take_frame(&frame(0.5)));
    let rows = found.rows();
    assert_eq!(rows[0].0, "_process  (player.gd:12)");
    assert_eq!(rows[0].1, Spent { calls: 6, own: 0.75, whole: 1.5 });
    assert!(!found.take_frame(&frame(1.0)[..9]));
    found.restart();
    assert!(found.rows().is_empty());
}
