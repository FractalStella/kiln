use super::*;
use crate::modules::sheet_link::FromPaint;

fn sheet(from: SheetLink, stack: &layers::Stack, live: &PixBuf, shares: &Shares) -> ToPaint {
    ToPaint { from, name: "van".into(), layers: stack.copied(live, shares) }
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
    // No open model has this number.
    let from = SheetLink { model: u64::MAX, sheet: 3 };
    let shares = Shares::default();
    paint.open_sheet(&mut cx, sheet(from, &stack, &live, &shares));
    let id = paint.canvases.cur.unwrap();
    assert_eq!(paint.canvases.docs[&id].stack.list.len(), 2);
    // Opened once more it is the same canvas.
    stack.add(&mut live, None, None);
    paint.open_sheet(&mut cx, sheet(from, &stack, &live, &shares));
    assert_eq!((paint.canvases.sheets.len(), paint.canvases.docs[&id].stack.list.len()), (1, 3));
    paint.canvases.sheets[&id].send(&paint.canvases.docs[&id]);
    paint.canvases.sheets[&id].send(&paint.canvases.docs[&id]);
    let back = mailbox::receive_if(|m: &FromPaint| m.to == from);
    assert_eq!((back.len(), back[0].layers.size()), (1, (4, 4)));
}
