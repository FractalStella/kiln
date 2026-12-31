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

#[test]
fn files_are_written_beside_the_window_in_the_order_they_came() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("counts.json");
    for n in 0..20 {
        write(file.clone(), format!("{n}").into_bytes(), |e| panic!("{e}"));
    }
    let (tx, rx) = channel();
    // A folder cannot be written as a file.
    write(dir.path().to_path_buf(), vec![1], move |e| tx.send(e.to_string()).unwrap());
    assert!(!rx.recv().unwrap().is_empty(), "the failure is told");
    assert_eq!(std::fs::read(&file).unwrap(), b"19");
}

#[test]
fn work_aside_does_not_use_the_threads_the_window_draws_with() {
    use rayon::prelude::*;
    let names = aside(|| (0..64).into_par_iter().map(|_| std::thread::current().name().map(str::to_string)).collect::<Vec<_>>());
    assert!(names.iter().all(|n| n.as_deref().is_some_and(|n| n.starts_with("kiln-aside-"))), "{names:?}");
}
