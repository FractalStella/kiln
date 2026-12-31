use super::*;

#[test]
fn a_copy_is_whole_whatever_its_length() {
    for len in [0, 1, PART - 1, PART, 2 * PART + 5] {
        let from: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
        assert!(copied(&from) == from, "{len} bytes");
    }
}
