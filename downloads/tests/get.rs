//! Tests of downloading a file, with a server on this computer.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use common::{names, serve, sha256};
use kiln_downloads::get::{Error, Progress, Source, get};

fn source(url: &str, sha256: Option<&str>, most: u64) -> Source {
    Source { url: url.into(), sha256: sha256.map(String::from), most }
}

/// Sends 64 KB five times in a second, `parts` times.
fn serve_steadily(parts: usize) -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/file", server.local_addr().unwrap());
    thread::spawn(move || {
        let (mut client, _) = server.accept().unwrap();
        let asked = BufReader::new(client.try_clone().unwrap());
        let _ = asked.lines().map_while(Result::ok).find(|line| line.is_empty());
        let _ = write!(client, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", parts << 16);
        for _ in 0..parts {
            if client.write_all(&[7; 1 << 16]).is_err() {
                return;
            }
            thread::sleep(Duration::from_millis(200));
        }
    });
    address
}

#[test]
fn a_file_arrives_whole_and_checked() {
    let folder = tempfile::tempdir().unwrap();
    let (to, bytes) = (folder.path().join("file"), vec![7; 300_000]);
    let (url, right) = (serve(bytes.clone(), false), sha256(&bytes).to_uppercase());
    let progress = Progress::default();
    assert_eq!(progress.fraction(), None);
    get(&source(&url, Some(&right), 300_000), &to, &progress).unwrap();
    assert_eq!((fs::read(&to).unwrap(), progress.fraction()), (bytes, Some(1.0)));
}

#[test]
fn a_file_that_is_wrong_or_too_big_is_not_kept() {
    let folder = tempfile::tempdir().unwrap();
    let to = folder.path().join("file");
    fs::write(&to, "the one from before").unwrap();
    let (url, right) = (serve(vec![7; 300_000], false), sha256(&[7; 300_000]));
    let wrong = source(&url, Some("00"), 1 << 20);
    assert_eq!(get(&wrong, &to, &Progress::default()), Err(Error::Damaged));
    let big = source(&url, Some(&right), 1000);
    assert!(matches!(get(&big, &to, &Progress::default()), Err(Error::Failed(_))));
    let unsafe_one = source(&url, None, 1 << 20);
    assert!(matches!(get(&unsafe_one, &to, &Progress::default()), Err(Error::Failed(_))), "no checksum and no https");
    assert_eq!((names(folder.path()), fs::read_to_string(&to).unwrap()), (vec!["file".into()], "the one from before".into()));
}

#[test]
fn a_download_stops_at_once_even_when_the_server_is_silent() {
    let folder = tempfile::tempdir().unwrap();
    let (url, to, progress) = (serve(vec![7; 300_000], true), folder.path().join("file"), Arc::new(Progress::default()));
    let window = progress.clone();
    let start = Instant::now();
    thread::spawn(move || {
        while window.fraction().is_none_or(|fraction| fraction < 0.4) {
            thread::sleep(Duration::from_millis(5));
        }
        window.stop();
    });
    assert_eq!(get(&source(&url, Some("00"), 1 << 20), &to, &progress), Err(Error::Stopped));
    assert!(start.elapsed() < Duration::from_secs(10));
    assert_eq!(names(folder.path()), Vec::<String>::new());
}

#[test]
fn one_bar_can_count_several_files() {
    let (folder, progress) = (tempfile::tempdir().unwrap(), Progress::default());
    progress.expect(400);
    for (file, fraction) in [("a", 0.25), ("b", 0.5)] {
        let bytes = vec![7; 100];
        get(&source(&serve(bytes.clone(), false), Some(&sha256(&bytes)), 1000), &folder.path().join(file), &progress).unwrap();
        assert_eq!(progress.fraction(), Some(fraction));
    }
}

#[test]
fn a_download_stops_before_the_server_has_answered() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", server.local_addr().unwrap());
    let (folder, progress) = (tempfile::tempdir().unwrap(), Arc::new(Progress::default()));
    let window = progress.clone();
    let start = Instant::now();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        window.stop();
    });
    assert_eq!(get(&source(&url, Some("00"), 10), &folder.path().join("file"), &progress), Err(Error::Stopped));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn the_time_left_is_told_once_the_speed_is_known() {
    let folder = tempfile::tempdir().unwrap();
    // 100 parts, 5 in a second: 20 seconds in all.
    let (url, to, progress) = (serve_steadily(100), folder.path().join("file"), Arc::new(Progress::default()));
    assert_eq!(progress.time_left(), None);
    let window = progress.clone();
    let seen = thread::spawn(move || {
        while window.fraction().is_none() {
            thread::sleep(Duration::from_millis(5));
        }
        let at_first = window.time_left();
        thread::sleep(Duration::from_secs(3));
        let later = window.time_left();
        window.stop();
        (at_first, later)
    });
    assert_eq!(get(&source(&url, Some("00"), 1 << 30), &to, &progress), Err(Error::Stopped));
    let (at_first, later) = seen.join().unwrap();
    assert_eq!(at_first, None, "too early to tell");
    let later = later.unwrap().as_secs_f32();
    assert!((12.0..26.0).contains(&later), "about 17 seconds, not {later}");
}
