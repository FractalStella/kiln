//! Tests of several downloads at once. Their work is only pretended, and ends when the test says so.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use kiln_downloads::get::{Error, Progress, Result, Source, get};
use kiln_downloads::list::{Downloads, State};

/// Waits until something is so.
fn wait_until(what: &str, so: impl Fn() -> bool) {
    let start = Instant::now();
    while !so() {
        assert!(start.elapsed() < Duration::from_secs(20), "never came: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

fn states(all: &Downloads) -> Vec<(String, State)> {
    all.all().into_iter().map(|download| (download.name, download.state)).collect()
}

/// Work that ends the way that is sent to it.
fn work() -> (Sender<Result<()>>, impl Fn(&Progress) -> Result<()> + Send + Sync + 'static) {
    let (end, ends): (_, Receiver<Result<()>>) = channel();
    let ends = Mutex::new(ends);
    (end, move |_: &Progress| ends.lock().unwrap().recv().unwrap())
}

#[test]
fn two_run_and_the_others_wait() {
    let changes = Arc::new(AtomicUsize::new(0));
    let count = changes.clone();
    let all = Downloads::new(move || {
        count.fetch_add(1, Relaxed);
    });
    assert_eq!(all.fraction(), None);
    let mut ends = vec![];
    for name in ["a", "b", "c", "d"] {
        let (end, work) = work();
        all.add(name, work);
        ends.push(end);
    }
    let is = |expected: [State; 4]| states(&all).into_iter().map(|(_, state)| state).eq(expected);
    assert!(is([State::Running, State::Running, State::Waiting, State::Waiting]));
    assert_eq!(all.fraction(), Some(0.0));

    ends[1].send(Ok(())).unwrap();
    wait_until("c runs", || is([State::Running, State::Done, State::Running, State::Waiting]));
    assert_eq!(all.fraction(), Some(0.25));
    ends[0].send(Err(Error::Damaged)).unwrap();
    wait_until("d runs, though a failed", || is([State::Failed(Error::Damaged.to_string()), State::Done, State::Running, State::Running]));
    ends[2].send(Ok(())).unwrap();
    ends[3].send(Ok(())).unwrap();
    wait_until("all ended", || all.fraction().is_none());
    assert!(changes.load(Relaxed) >= 8, "the window heard of each start and end");
}

#[test]
fn a_failed_one_is_tried_again() {
    let all = Downloads::new(|| {});
    let (end, work) = work();
    let id = all.add("a", work);
    end.send(Err(Error::Damaged)).unwrap();
    wait_until("failed", || matches!(all.all()[0].state, State::Failed(_)));
    all.retry(id);
    assert_eq!(all.all()[0].state, State::Running);
    all.retry(id);
    end.send(Ok(())).unwrap();
    wait_until("done", || all.all()[0].state == State::Done);
}

#[test]
fn the_same_one_is_not_added_twice() {
    let all = Downloads::new(|| {});
    let (end, first) = work();
    let id = all.add("a", first);
    assert_eq!(all.add("a", |_| Ok(())), id);
    end.send(Ok(())).unwrap();
    wait_until("done", || all.all()[0].state == State::Done);
    assert_ne!(all.add("a", |_| Ok(())), id, "once it has ended, it can be asked for again");
    assert_eq!(all.all().len(), 1);
}

#[test]
fn a_removed_one_stops_and_makes_place() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", server.local_addr().unwrap());
    // It takes the question, and never sends the file.
    thread::spawn(move || {
        let mut clients = vec![];
        for client in server.incoming() {
            let mut client = client.unwrap();
            std::io::Write::write_all(&mut client, b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n").unwrap();
            clients.push(client);
        }
    });
    let folder = tempfile::tempdir().unwrap();
    let to = folder.path().join("file");
    let all = Downloads::new(|| {});
    let silent = move |progress: &Progress| get(&Source { url: url.clone(), sha256: Some("00".into()), most: 10 }, &to, progress);
    let ids = ["a", "b", "c"].map(|name| all.add(name, silent.clone()));
    all.remove(ids[2]);
    assert_eq!(all.all().len(), 2, "one that waits is gone at once");
    wait_until("the server answered", || all.all()[0].progress.fraction().is_some());
    all.add("d", |_| Ok(()));
    all.remove(ids[0]);
    assert_eq!(states(&all)[0].0, "b", "it is gone at once");
    wait_until("d had its turn", || states(&all) == [("b".into(), State::Running), ("d".into(), State::Done)]);
}

#[test]
fn one_that_was_removed_can_be_asked_for_again_at_once() {
    let all = Downloads::new(|| {});
    let (end, first) = work();
    let id = all.add("a", first);
    all.remove(id);
    let again = all.add("a", |_| Ok(()));
    assert_ne!(again, id);
    wait_until("the new one is done", || states(&all) == [("a".into(), State::Done)]);
    end.send(Ok(())).unwrap();
    let (end, next) = work();
    all.add("b", next);
    assert_eq!(all.fraction(), Some(0.0), "what was done before does not count");
    end.send(Ok(())).unwrap();
    wait_until("b is done", || states(&all) == [("a".into(), State::Done), ("b".into(), State::Done)]);
}

#[test]
fn a_mistake_in_the_work_is_a_failure() {
    let all = Downloads::new(|| {});
    all.add("a", |_| panic!("on purpose"));
    wait_until("failed", || matches!(all.all()[0].state, State::Failed(_)));
}
