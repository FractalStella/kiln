use super::*;
use crate::modules::sheet_link::{Lent, came_back};

fn sheet(lent: &mut Lent, stack: &layers::Stack, live: &PixBuf) -> ToPaint {
    ToPaint { from: lent.link(), name: "van".into(), layers: stack.copied(live, &mut lent.shares, true) }
}

#[test]
#[ignore = "slow: needs the headless GPU, run by tools/test.sh window"]
fn a_sheet_opens_with_its_layers_and_goes_back() {
    let (gpu, rs) = crate::shell::dogfood::headless_rs();
    let mut shared = Shared::default();
    let mut paint = Paint::new(&gpu, &rs);
    let mut cx = TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
    let (mut stack, mut live) = (layers::Stack::default(), PixBuf::new(4, 4, vec![9; 64]));
    stack.add(&mut live, None, None);
    let mut lent = Lent::default();
    paint.open_sheet(&mut cx, sheet(&mut lent, &stack, &live));
    let id = paint.canvases.cur.unwrap();
    assert_eq!(paint.canvases.docs[&id].stack.list.len(), 2);
    // Opened once more it is the same canvas.
    stack.add(&mut live, None, None);
    paint.open_sheet(&mut cx, sheet(&mut lent, &stack, &live));
    assert_eq!((paint.canvases.sheets.len(), paint.canvases.docs[&id].stack.list.len()), (1, 3));
    paint.canvases.docs.get_mut(&id).unwrap().stack.list[0].opacity = 0.5;
    paint.send_sheets();
    assert!(came_back(&lent.link()).is_some_and(|l| l.size() == (4, 4)));
    // It has all of it now.
    paint.send_sheets();
    assert!(came_back(&lent.link()).is_none());
    // Its model was closed.
    drop(lent);
    paint.take_sheets(&mut cx);
    assert!(paint.canvases.sheets.is_empty());
}
