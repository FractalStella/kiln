use super::*;

#[test]
fn an_answer_comes_once_and_work_that_breaks_off_says_so() {
    let take = |mut slot: Option<Pending<u8>>| {
        loop {
            if let Some(end) = done(&mut slot) {
                assert!(slot.is_none() && done(&mut slot).is_none());
                return end;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    assert_eq!(take(Some(start(|| 7))), Some(7));
    assert_eq!(take(Some(start(|| panic!("on purpose")))), None);
}

#[test]
fn closing_waits_for_what_is_being_saved_but_not_for_ever() {
    let (go, saved) = channel::<()>();
    let guard = saving();
    let mut work = Some(start(move || {
        let _saving = guard;
        saved.recv().is_ok()
    }));
    let since = Instant::now();
    wait_while(Duration::from_millis(60), || SAVING.load(Ordering::SeqCst) > 0);
    assert!(since.elapsed() >= Duration::from_millis(60) && done(&mut work).is_none());
    go.send(()).unwrap();
    wait();
    assert_eq!(work.unwrap().recv(), Ok(true));
}
