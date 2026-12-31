//! A new version of Kiln, from the button in the top bar to the restart.
use egui::vec2;
use egui_kittest::{Harness, kittest::Queryable};
use kiln_program::app::App;
use kiln_program::arguments::Arguments;
use kiln_program::updates::{Installed, program};
use kiln_settings::folders::Folders;
use kiln_updates::update;
use kiln_window::Request;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

const NEW: &[u8] = b"the new Kiln";

/// Answers every request with these bytes, and gives the address.
fn serve(bytes: Vec<u8>) -> String {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", server.local_addr().unwrap());
    thread::spawn(move || {
        for client in server.incoming() {
            let mut client = client.unwrap();
            let asked = BufReader::new(client.try_clone().unwrap());
            let _ = asked.lines().map_while(Result::ok).find(|line| line.is_empty());
            let _ = write!(client, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len());
            let _ = client.write_all(&bytes);
        }
    });
    address
}

/// A list with a finished version, a beta after it, and an old one. `sha256` is that of the finished one's program.
fn list(sha256: &str) -> String {
    let file = serde_json::json!({"url": serve(NEW.into()), "sha256": sha256, "size": NEW.len()});
    let version = |version: &str, notes: &str| serde_json::json!({"version": version, "date": "2027-01-02", "notes": notes, "files": {program(): file.clone()}});
    let all = [version("0.2.0", "## Paint\n- A new brush"), version("0.3.0-beta.1", "Tries"), version("0.1.0", "Old")];
    serve(serde_json::json!({"versions": all}).to_string().into_bytes())
}

type Kiln = Harness<'static, Option<App>>;

/// Kiln 0.1.0 that hears of new versions at `list`, and whether it wants to start again.
fn start(folder: &Path, version: &str, list: String) -> (Kiln, Arc<AtomicBool>) {
    let folders = Folders::inside(folder);
    let (tools, settings) = (folders.tools.clone(), folders.settings.clone());
    let kiln = update::Kiln { version: version.parse().unwrap(), program: folder.join("kiln.exe"), tools, settings };
    std::fs::write(&kiln.program, "the old Kiln").unwrap();
    // The program that is tested counts as a beta, whatever it says here.
    std::fs::create_dir_all(&folders.settings).unwrap();
    let choice = serde_json::json!({"betas": version.contains('-')});
    std::fs::write(folders.settings.join("interface.json"), choice.to_string()).unwrap();
    let restarts = Arc::new(AtomicBool::new(false));
    let told = restarts.clone();
    let mut harness = Harness::builder().with_size(vec2(1300.0, 800.0)).with_step_dt(0.05).build_ui_state(
        move |ui, app: &mut Option<App>| {
            let installed = Installed { kiln: kiln.clone(), list: list.clone() };
            let begin = || App::new(ui.ctx(), folders.clone(), &Arguments::default(), false, Some(installed)).restarts(told.clone());
            app.get_or_insert_with(begin).show(ui, None);
        },
        None,
    );
    harness.run_steps(4);
    (harness, restarts)
}

fn shows(kiln: &Kiln, words: &str) -> bool {
    kiln.query_all_by_label_contains(words).next().is_some()
}

/// Draws frames until these words show. False when they do not come.
fn comes(kiln: &mut Kiln, words: &str) -> bool {
    (0..200).any(|_| {
        kiln.run_steps(1);
        shows(kiln, words) || {
            thread::sleep(Duration::from_millis(20));
            false
        }
    })
}

fn click(kiln: &mut Kiln, name: &str) {
    kiln.get_by_label(name).click();
    kiln.run_steps(4);
}

#[test]
fn a_new_version_shows_what_is_new_and_waits_for_the_restart() {
    let folder = tempfile::tempdir().unwrap();
    let (mut kiln, restarts) = start(folder.path(), "0.1.0", list(&kiln_base::text::sha256_hex(NEW)));
    assert!(comes(&mut kiln, "Kiln 0.2.0 is here"), "the message");
    click(&mut kiln, "Update to 0.2.0");
    assert!(shows(&kiln, "Paint") && shows(&kiln, "• A new brush") && shows(&kiln, "You have 0.1.0"));
    assert!(!shows(&kiln, "Tries") && !shows(&kiln, "Old"), "no beta, and nothing old");
    click(&mut kiln, "Later");
    assert!(!shows(&kiln, "A new brush"));
    assert!(!folder.path().join(".kiln.exe-update").exists(), "nothing is downloaded yet");
    click(&mut kiln, "Update to 0.2.0");
    click(&mut kiln, "Install update");
    assert!(comes(&mut kiln, "Restart to update"));
    assert_eq!(std::fs::read(folder.path().join(".kiln.exe-update/new")).unwrap(), NEW);
    assert_eq!(std::fs::read(folder.path().join("kiln.exe")).unwrap(), b"the old Kiln", "this one goes on");
    assert!(!restarts.load(Ordering::Relaxed));
    click(&mut kiln, "Restart to update");
    assert!(restarts.load(Ordering::Relaxed));
}

#[test]
fn a_download_that_fails_can_be_tried_again() {
    let folder = tempfile::tempdir().unwrap();
    let (mut kiln, _) = start(folder.path(), "0.1.0", list(&"0".repeat(64)));
    assert!(comes(&mut kiln, "Update to 0.2.0"));
    click(&mut kiln, "Update to 0.2.0");
    click(&mut kiln, "Install update");
    assert!(comes(&mut kiln, "could not be downloaded"));
    click(&mut kiln, "Update to 0.2.0");
    assert!(shows(&kiln, "The last try failed") && shows(&kiln, "Open the downloads page") && shows(&kiln, "Try again"));
}

#[test]
fn nothing_shows_without_a_new_version_or_without_a_network() {
    for (version, list) in [("0.2.0", list("")), ("0.1.0", "http://127.0.0.1:1/".into())] {
        let folder = tempfile::tempdir().unwrap();
        let (mut kiln, _) = start(folder.path(), version, list);
        thread::sleep(Duration::from_millis(300));
        kiln.run_steps(4);
        assert!(!shows(&kiln, "Update to") && !shows(&kiln, "is here"), "{version}");
    }
}

#[test]
fn a_beta_also_hears_of_betas() {
    let folder = tempfile::tempdir().unwrap();
    let (mut kiln, _) = start(folder.path(), "0.2.0-beta.1", list(""));
    assert!(comes(&mut kiln, "Update to 0.3.0-beta.1"));
    click(&mut kiln, "Update to 0.3.0-beta.1");
    assert!(shows(&kiln, "Tries") && shows(&kiln, "A new brush"), "everything since this one");
}

#[test]
fn another_choice_in_the_settings_looks_again() {
    let folder = tempfile::tempdir().unwrap();
    let (mut kiln, _) = start(folder.path(), "0.1.0", list(""));
    assert!(comes(&mut kiln, "Update to 0.2.0"));
    let ctx = kiln.ctx.clone();
    kiln.state_mut().as_mut().unwrap().window().do_it(Request::Run("settings", "settings", "updates"), &ctx);
    kiln.run_steps(4);
    click(&mut kiln, "Betas too");
    assert!(comes(&mut kiln, "Update to 0.3.0-beta.1"));
    click(&mut kiln, "Finished");
    assert!(comes(&mut kiln, "Update to 0.2.0"));
}
