use super::*;
use crate::gfx::lettering::Lettering;
use crate::gfx::lettering::panels::Panel;

#[test]
fn a_panel_folder_is_masked_to_its_panel_and_follows_it() {
    let mut live = PixBuf::new(64, 32, vec![0; 64 * 32 * 4]);
    let mut stack = Stack::default();
    stack.add(&mut live, None, None);
    let mut sheet = Sheet { panels: vec![Panel::rect([0.0, 0.0], [32.0, 32.0])], ..Sheet::default() };
    sheet.number();
    let t = Lettering { sheet: Some(sheet.clone()), ..Lettering::default() };
    stack.add_text(&mut live, t.clone());
    stack.add_panel_folders(&mut live, &[1]);
    let folder = stack.panel_folder(1).unwrap();
    assert!(folder < stack.active);
    let shows = |s: &Stack, live: &PixBuf, x: usize| s.mask_values(folder, live).unwrap()[16 * 64 + x];
    assert_eq!((shows(&stack, &live, 10), shows(&stack, &live, 50)), (255, 0));
    sheet.panels[0] = Panel { id: 1, ..Panel::rect([32.0, 0.0], [64.0, 32.0]) };
    stack.retext(&mut live, Lettering { sheet: Some(sheet), ..t }, true);
    stack.clip_panels(&mut live);
    assert_eq!((shows(&stack, &live, 10), shows(&stack, &live, 50)), (0, 255));
}
