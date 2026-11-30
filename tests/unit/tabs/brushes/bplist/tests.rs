    use super::*;
    #[test] fn writes_a_readable_trailer() {
        let b = write(&V::Dict(vec![("a".into(), V::Int(300)), ("b".into(), V::Arr(vec![V::Real(1.5), V::Bool(true), V::Uid(3), s("é")]))]));
        assert!(b.starts_with(b"bplist00")); let t = &b[b.len() - 32..]; let n = u64::from_be_bytes(t[8..16].try_into().unwrap()); assert_eq!(n, 9);
        let table = u64::from_be_bytes(t[24..32].try_into().unwrap()) as usize; assert_eq!(b[b[table] as usize], 0xD2);
    }
