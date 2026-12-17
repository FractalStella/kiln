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
