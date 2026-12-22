use super::*;
#[test]
fn machines_limit_colours_and_sizes() {
    let gba = &MACHINES[5];
    assert_eq!(on_machine([255, 0, 128, 255], gba), [255, 0, 132, 255]);
    assert_eq!(on_machine(on_machine([13, 200, 99, 255], gba), gba), on_machine([13, 200, 99, 255], gba));
    assert_eq!(on_machine([10, 50, 12, 255], &MACHINES[0]), [15, 56, 15, 255]);
    let many: Vec<(Rgba, usize)> = (0..20u8).map(|k| ([k * 8, 0, 0, 255], 20 - k as usize)).collect();
    let few = reduce(&many, 3);
    assert_eq!(few.len(), 3);
    assert!(few.iter().all(|c| many.iter().any(|m| m.0 == *c)), "only colours that were there");
    let reds: Vec<u8> = few.iter().map(|c| c[0]).collect();
    assert!(reds.iter().max().unwrap() - reds.iter().min().unwrap() >= 64, "they stay spread over the range: {reds:?}");
    let found = problems(&MACHINES[2], (20, 16), &many);
    assert!(found.iter().any(|p| p.contains("limit is 3")) && found.iter().any(|p| p.contains("8 × 8")), "{found:?}");
    assert!(problems(gba, (16, 16), &[([0, 0, 0, 255], 4)]).is_empty());
}
#[test]
fn indexed_snapping_and_swapping() {
    let palette = [[0, 0, 0, 255], [255, 0, 0, 255]];
    let mut cel = vec![200, 10, 10, 255, 9, 9, 9, 255, 77, 77, 77, 0];
    snap_cel(&mut cel, &palette);
    assert_eq!(cel, vec![255, 0, 0, 255, 0, 0, 0, 255, 77, 77, 77, 0]);
    swap_colour(&mut cel, [255, 0, 0, 255], [0, 255, 0, 255]);
    assert_eq!(&cel[..4], &[0, 255, 0, 255]);
}
#[test]
fn a_fitted_palette_keeps_to_the_machine() {
    let used: Vec<(Rgba, usize)> = (0..40u8).map(|k| ([k * 6, 90, 255 - k * 6, 255], 5)).collect();
    let snes = machine("SNES").unwrap();
    let palette = fitted(&used, snes);
    assert!(palette.len() <= snes.colours && !palette.is_empty());
    assert!(palette.iter().all(|c| on_machine(*c, snes) == *c), "every colour is one the machine shows");
    assert_eq!(palette, fitted(&used, snes), "the same picture gives the same palette");
    assert!(machine("Nothing").is_none());
}
