use super::*;
use std::{thread::sleep, time::Duration};

impl Commit {
    /// Waits for everything that is on its way and takes it in. Whether the task among it, if any, ended well.
    pub(in crate::modules::git::tabs::projects) fn wait(&mut self) -> bool {
        let mut well = true;
        if let Some(task) = self.task.take() {
            let end = task.end.and_then(|end| end.recv().ok());
            well = end.as_ref().is_some_and(|end| end.0);
            self.ended(end, task.message);
        }
        if let Some(look) = self.reading.take() {
            self.take(look.recv().unwrap());
        }
        if let Some(preview) = self.shown.reading.take() {
            self.shown.arrived(preview.recv().ok());
        }
        well
    }

    /// Lets `go` start a task and waits for it. Whether it ended well.
    pub(in crate::modules::git::tabs::projects) fn done(&mut self, go: impl Fn(&mut Commit)) -> bool {
        // The tests beside this one hold the lock on projects now and then, and nothing starts meanwhile.
        while self.task.is_none() {
            go(self);
            sleep(Duration::from_millis(5));
        }
        self.wait()
    }
}

/// A repository with one commit and one changed file, open in the form.
fn opened(tag: &str) -> (PathBuf, Commit) {
    let dir = std::env::temp_dir().join(format!("kiln-commit-work-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git::init(&dir).unwrap();
    for (key, value) in [("user.name", "t"), ("user.email", "t@example.com")] {
        git::run(&dir, &["config", key, value]).unwrap();
    }
    std::fs::write(dir.join("a.txt"), "one").unwrap();
    vcs::stage_all(&dir).unwrap();
    vcs::commit_staged(&dir, "first", false).unwrap();
    std::fs::write(dir.join("a.txt"), "two").unwrap();
    let mut form = Commit::default();
    form.open(&dir);
    assert!(form.count().is_none(), "nothing is known before the project was read");
    form.wait();
    assert_eq!(form.count(), Some(1));
    (dir, form)
}

#[test]
fn a_task_keeps_others_out_and_its_end_shows_the_project_as_it_left_it() {
    let (dir, mut form) = opened("task");
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let wait = std::sync::Arc::new(std::sync::Mutex::new(wait));
    while form.task.is_none() {
        let wait = wait.clone();
        form.run("Discarding", move |p| {
            wait.lock().unwrap().recv()?;
            vcs::discard_all(p).map(|_| "Discarded".into())
        });
    }
    let ctx = egui::Context::default();
    // It never waits for the task: that would stop the window.
    assert!(!form.keep_up(&ctx) && form.busy());
    assert_eq!(form.doing(), Some("Discarding"));
    form.run("Resetting", |_| panic!("a second task started"));
    form.open(&dir);
    assert_eq!((form.doing(), form.count()), (Some("Discarding"), Some(1)));
    go.send(()).unwrap();
    let ended = (0..500).any(|_| {
        sleep(Duration::from_millis(10));
        form.keep_up(&ctx)
    });
    assert!(ended && form.doing().is_none() && form.count() == Some(0));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_task_that_fails_or_breaks_off_leaves_the_message_and_reads_the_project_again() {
    let (dir, mut form) = opened("fails");
    form.summary = "Work".into();
    let sent = || Some(("Work".to_string(), String::new()));
    assert!(!form.done(|form| form.start("Committing", sent(), |_| bail!("no"))));
    assert_eq!((form.summary.as_str(), form.count()), ("Work", Some(1)));
    std::fs::write(dir.join("b.txt"), "new").unwrap();
    assert!(!form.done(|form| form.start("Committing", sent(), |_| panic!("on purpose"))));
    assert_eq!((form.summary.as_str(), form.count()), ("Work", Some(2)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn another_project_leaves_what_was_typed_here_and_the_task_that_runs() {
    let ((dir, mut form), (other, _)) = (opened("here"), opened("there"));
    form.summary = "Work".into();
    let sent = || Some(("Work".to_string(), String::new()));
    while form.task.is_none() {
        form.start("Committing", sent(), |_| bail!("no"));
    }
    form.open(&other);
    assert!(form.summary.is_empty() && form.doing().is_none());
    form.wait();
    form.open(&dir);
    assert_eq!((form.summary.as_str(), form.doing()), ("Work", Some("Committing")));
    assert!(!form.wait());
    assert_eq!((form.summary.as_str(), form.count(), form.others.len()), ("Work", Some(1), 0));
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(other);
}

#[test]
fn a_project_read_during_a_task_elsewhere_is_put_in_order_after_it() {
    let (dir, mut form) = opened("later");
    let held = shelf::hold();
    form.open(&dir);
    form.wait();
    assert!(form.look.unsettled);
    drop(held);
    let ctx = egui::Context::default();
    // The shelf is one for the whole process: other tests can have it for many seconds where git is slow (Windows).
    let settled = (0..6000).any(|_| {
        sleep(Duration::from_millis(10));
        form.looked = None;
        form.keep_up(&ctx);
        !form.look.unsettled
    });
    assert!(settled);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn what_is_typed_while_a_commit_runs_stays() {
    let (dir, mut form) = opened("typed");
    let commit = |form: &mut Commit| form.commit_now(&crate::team::Team::default());
    form.summary = "Second".into();
    while form.task.is_none() {
        commit(&mut form);
    }
    form.summary = "Third".into();
    assert!(form.wait());
    assert_eq!((form.summary.as_str(), form.count()), ("Third", Some(0)));
    std::fs::write(dir.join("a.txt"), "three").unwrap();
    form.open(&dir);
    form.wait();
    assert!(form.done(commit) && form.summary.is_empty());
    assert_eq!(git::run(&dir, &["log", "--format=%s"]).unwrap().lines().collect::<Vec<_>>(), ["Third", "Second", "first"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_diff_is_read_beside_the_window_and_again_after_a_change() {
    let (dir, mut form) = opened("diff");
    let ctx = egui::Context::default();
    ctx.set_fonts(crate::theme::fonts(true));
    let seen = |form: &mut Commit| {
        // The first pass asks for it, the second draws it.
        let mut text = vec![];
        for _ in 0..2 {
            let out = ctx.run_ui(egui::RawInput::default(), |ui| form.look_at(ui));
            text = crate::theme::long_text(&out, 0);
            form.wait();
        }
        text.join("\n")
    };
    assert!(seen(&mut form).contains("two"));
    std::fs::write(dir.join("a.txt"), "two, and more").unwrap();
    form.open(&dir);
    form.wait();
    assert!(seen(&mut form).contains("two, and more"));
    let _ = std::fs::remove_dir_all(dir);
}
