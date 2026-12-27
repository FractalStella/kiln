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

/// Each is `[value, 7]` as Godot 4.8 writes it: a value that is read wrongly also loses the 7.
#[test]
fn what_comes_after_a_list_or_dictionary_with_a_declared_type_is_read_too() {
    const OBJECT: &str = "11000000456e636f6465644f626a65637441734944000000";
    let read = |text: String| {
        let bytes: Vec<u8> = (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect();
        let Some(Var::Arr(both)) = decode(&bytes) else { panic!("{text}") };
        assert_eq!(both[1], Var::Int(7), "{text}");
        both[0].show()
    };
    let list = |value: &str| read(format!("1c00000002000000{value}0200000007000000"));
    assert_eq!(list("1c000100020000000200000002000000010000000200000002000000"), "[1, 2]", "int[]");
    assert_eq!(list(&format!("1c000200{OBJECT}00000000")), "[]", "Node[]");
    assert_eq!(list(&format!("1c000200{OBJECT}0100000018000100f905005906000080")), "[<Object#9223372064117753337>]", "Weapon[]");
    assert_eq!(list("1b0005000200000003000000010000000200000003000000030000000000003f"), "{3: 0.5}", "Dictionary<int, float>");
    let weapons = format!("1b00090004000000{OBJECT}01000000040000000100000061000000180001000700000000000000");
    assert_eq!(list(&weapons), "{\"a\": <Object#7>}", "Dictionary<string, Weapon>");
    assert_eq!(list("1a0000000300000068697400eb05004d06000000"), "<signal>");
    assert_eq!(list("19000000"), "<function>");
}
