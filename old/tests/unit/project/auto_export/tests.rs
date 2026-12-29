use super::*;
#[test]
fn background_work_reports_back_and_quitting_waits_for_it() {
    let mut slot = Some(start(|| {
        std::thread::sleep(std::time::Duration::from_millis(40));
        7
    }));
    assert!(waiting() > 0);
    assert!(done(&mut slot).is_none());
    wait();
    assert_eq!(done(&mut slot), Some(Some(7)));
    assert!(slot.is_none() && done(&mut slot).is_none());
    let mut broken: Option<Pending<u8>> = Some(start(|| panic!("on purpose")));
    wait();
    assert_eq!(done(&mut broken), Some(None));
}
