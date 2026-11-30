use super::*;
#[test]
fn packbits_round_trips_and_file_is_well_formed() {
    let row = [0u8, 0, 0, 0, 5, 6, 7, 7, 7, 9];
    let p = packbits(&row);
    let mut out = vec![];
    let mut i = 0;
    while i < p.len() {
        let n = p[i] as i8;
        i += 1;
        if n >= 0 {
            out.extend_from_slice(&p[i..i + n as usize + 1]);
            i += n as usize + 1;
        } else if n != -128 {
            for _ in 0..(1 - n as i32) {
                out.push(p[i]);
            }
            i += 1;
        }
    }
    assert_eq!(out, row);
    let bs = vec![super::super::model::preset("Pencil"), super::super::model::preset("Splatter")];
    let f = write(&bs);
    assert_eq!(&f[..4], &[0, 6, 0, 2]);
    assert_eq!(&f[4..12], b"8BIMsamp");
    let mut at = 4;
    let mut tags = vec![];
    while at + 12 <= f.len() {
        tags.push(String::from_utf8_lossy(&f[at + 4..at + 8]).to_string());
        let n = u32::from_be_bytes(f[at + 8..at + 12].try_into().unwrap()) as usize;
        at += 12 + n;
        at = (at + 3) & !3;
    }
    assert_eq!(tags, ["samp", "patt", "desc", "phry"]);
}
