use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use kiln_system::background::{Job, start, stay_open, take, wait};

const LONG: Duration = Duration::from_secs(20);

/// Waits for the answer of a job.
fn answer<T>(job: &mut Option<Job<T>>) -> Option<T> {
    let since = Instant::now();
    loop {
        if let Some(answer) = take(job) {
            return answer;
        }
        assert!(since.elapsed() < LONG, "no answer");
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn an_answer_comes_once_and_only_when_it_is_there() {
    let (go, gate) = mpsc::channel::<()>();
    let mut job = Some(start(
        || {},
        move || {
            gate.recv().unwrap();
            7
        },
    ));
    assert!(take(&mut job).is_none() && job.is_some(), "still working");
    go.send(()).unwrap();
    assert_eq!(answer(&mut job), Some(7));
    assert!(job.is_none() && take(&mut job).is_none());
}

#[test]
fn work_that_breaks_off_says_so() {
    let mut job = Some(start(|| {}, || std::panic::resume_unwind(Box::new("on purpose")) as u8));
    assert_eq!(answer(&mut job), None);
    assert!(job.is_none());
}

#[test]
fn the_window_wakes_up_when_the_answer_can_be_taken() {
    for breaks in [false, true] {
        let (woken, waking) = mpsc::channel();
        let work = move || if breaks { std::panic::resume_unwind(Box::new("on purpose")) } else { 1 };
        let mut job = Some(start(move || woken.send(()).unwrap(), work));
        waking.recv_timeout(LONG).unwrap();
        assert_eq!(take(&mut job), Some((!breaks).then_some(1)));
    }
}

#[test]
fn closing_waits_for_what_must_end_but_not_for_ever() {
    let held = stay_open();
    assert!(!wait(Duration::from_millis(30)), "it gave up");
    let ended = Arc::new(AtomicUsize::new(0));
    let mine = ended.clone();
    let _job = start(
        || {},
        move || {
            let _held = held;
            thread::sleep(Duration::from_millis(60));
            mine.fetch_add(1, Ordering::SeqCst);
        },
    );
    assert!(wait(LONG));
    assert_eq!(ended.load(Ordering::SeqCst), 1);
}
