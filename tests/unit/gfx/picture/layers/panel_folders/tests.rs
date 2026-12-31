use super::*;
use crate::gfx::lettering::Lettering;
use crate::gfx::lettering::panels::Panel;

#[test]
fn a_panel_folder_is_masked_to_its_panel_and_follows_it() {
    let mut live = PixBuf::new(64, 32, vec![0; 64 * 32 * 4]);
    let mut stack = Stack::default();
    stack.add(&mut live, None, None);
    let mut sheet = Sheet { panels: vec![Panel::rect([0.0, 0.0], [32.0, 32.0])], ..Sheet::default() };
    sheet.number(0);
    let t = Lettering { sheet: Some(sheet.clone()), ..Lettering::default() };
    stack.add_text(&mut live, t.clone());
    stack.add_panel_folders(&mut live, &[1]);
    let folder = stack.panel_folder(1).unwrap();
    assert!(folder < stack.active);
    assert!(stack.panel_mask(folder));
    let shows = |s: &Stack, live: &PixBuf, x: usize| s.mask_values(folder, live).unwrap()[16 * 64 + x];
    assert_eq!((shows(&stack, &live, 10), shows(&stack, &live, 50)), (255, 0));
    sheet.panels[0] = Panel { id: 1, ..Panel::rect([32.0, 0.0], [64.0, 32.0]) };
    stack.retext(&mut live, Lettering { sheet: Some(sheet), ..t }, true);
    assert!(stack.clip_panels(&mut live));
    assert_eq!((shows(&stack, &live, 10), shows(&stack, &live, 50)), (0, 255));
}

#[test]
fn a_cut_and_its_folder_are_one_undo_and_numbers_are_not_reused() {
    let mut live = PixBuf::new(64, 32, vec![0; 64 * 32 * 4]);
    let mut stack = Stack::default();
    stack.add(&mut live, None, None);
    let mut sheet = Sheet { panels: vec![Panel::rect([0.0, 0.0], [64.0, 32.0])], ..Sheet::default() };
    sheet.number(0);
    let t = Lettering { sheet: Some(sheet.clone()), ..Lettering::default() };
    stack.add_text(&mut live, t.clone());
    stack.add_panel_folders(&mut live, &[1]);
    stack.track(true);
    sheet.panels.push(Panel::rect([0.0, 0.0], [8.0, 8.0]));
    sheet.number(stack.last_panel_id());
    assert_eq!(sheet.panels[1].id, 2);
    stack.retext(&mut live, Lettering { sheet: Some(sheet), ..t }, true);
    stack.add_panel_folders(&mut live, &[2]);
    stack.join_step();
    assert!(stack.panel_folder(2).is_some());
    assert!(stack.undo(&mut live));
    assert!(stack.panel_folder(2).is_none() && stack.panel_folder(1).is_some());
    assert_eq!(stack.list[stack.active].text.as_ref().unwrap().sheet.as_ref().unwrap().panels.len(), 1);
    assert!(stack.redo(&mut live));
    assert!(stack.panel_folder(2).is_some());
}
