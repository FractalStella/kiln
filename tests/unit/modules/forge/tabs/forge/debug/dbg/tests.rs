use super::*;
#[test]
fn roundtrip_and_decode() {
    let mut b = vec![];
    encode(
        &Var::Arr(vec![Var::Str("debug_enter".into()), Var::Int(7), Var::Bool(true), Var::Arr(vec![Var::Int(1 << 40), Var::Float(1.5)])]),
        &mut b,
    );
    assert_eq!(
        decode(&b),
        Some(Var::Arr(vec![
            Var::Str("debug_enter".into()),
            Var::Int(7),
            Var::Bool(true),
            Var::Arr(vec![Var::Int(1 << 40), Var::Float(1.5)])
        ]))
    );
    let mut v = vec![];
    v.extend_from_slice(&5u32.to_le_bytes());
    v.extend_from_slice(&1.5f32.to_le_bytes());
    v.extend_from_slice(&2.0f32.to_le_bytes());
    assert_eq!(decode(&v).map(|x| x.show()), Some("Vector2(1.500, 2)".to_string()));
    let mut o = vec![];
    o.extend_from_slice(&(24u32 | 1 << 16).to_le_bytes());
    o.extend_from_slice(&99u64.to_le_bytes());
    assert_eq!(decode(&o), Some(Var::Obj(99)));
}

#[test]
fn a_message_is_one_packet_with_its_length_first() {
    let p = frame("breakpoint", 1, vec![Var::Str("res://main.gd".into()), Var::Int(5), Var::Bool(true)]);
    let len = u32::from_le_bytes(p[..4].try_into().unwrap()) as usize;
    assert_eq!(len, p.len() - 4);
    assert_eq!(
        decode(&p[4..]),
        Some(Var::Arr(vec![
            Var::Str("breakpoint".into()),
            Var::Int(1),
            Var::Arr(vec![Var::Str("res://main.gd".into()), Var::Int(5), Var::Bool(true)])
        ]))
    );
}

#[test]
fn an_expression_gives_its_value_or_what_is_wrong() {
    let answer = |kind: i64, value: Var| evaluated(&[Var::Str("x".into()), Var::Int(kind), Var::Int(0), value]);
    assert_eq!(answer(3, Var::Nil), Ok(Var::Nil), "null is an answer too");
    assert_eq!(answer(3, Var::Int(4)), Ok(Var::Int(4)));
    assert_eq!(answer(4, Var::Str("Invalid named index".into())), Err("Invalid named index".into()));
}

#[test]
fn a_condition_is_true_as_in_godot() {
    for value in [Var::Bool(true), Var::Int(2), Var::Float(0.5), Var::Str("a".into()), Var::Obj(7)] {
        assert!(value.is_true(), "{value:?}");
    }
    for value in [Var::Nil, Var::Bool(false), Var::Int(0), Var::Str(String::new()), Var::Obj(0), Var::Arr(vec![])] {
        assert!(!value.is_true(), "{value:?}");
    }
}
