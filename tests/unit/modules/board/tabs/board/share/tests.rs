use super::*;

/// A board with one of everything a card can hold.
fn full() -> Board {
    let mut b = Board::fresh();
    b.share_file(None);
    let id = b.new_card(0, 0, "Portrait for Amy", 0, None);
    b.add_image_to((0, id), 2, 2, vec![200; 16]);
    let c = card_mut(&mut b.doc.boards[0], id).unwrap();
    c.text = "paid by bank".into();
    c.labels = vec![2];
    c.who = "Stella".into();
    c.due = "2027-02-01".into();
    c.checks = vec![(true, "sketch".into())];
    c.comments = vec![Comment { date: "2027-01-01".into(), text: "she is late".into() }];
    c.log = vec![("2027-01-01".into(), "moved in secret".into())];
    c.files = vec!["/home/stella/amy.psd".into()];
    b.doc.boards[0].link = "/home/stella/board.kboard".into();
    b
}

fn page(b: &Board) -> Value {
    b.sending(0, Pics::new()).copy()
}

#[test]
fn only_what_is_switched_on_is_in_the_copy() {
    let mut b = full();
    let words = page(&b).to_string();
    for shown in ["Portrait for Amy", "Audio", "2027-02-01"] {
        assert!(words.contains(shown), "{shown}");
    }
    for private in ["paid by bank", "Stella", "sketch", "late", "secret", "/home", "Bug"] {
        assert!(!words.contains(private), "{private}");
    }
    assert_eq!(page(&b)["pictures"], json!({}));
    b.doc.boards[0].share.shows =
        Shows { titles: false, labels: false, dates: false, texts: true, steps: true, pictures: true, owners: true, comments: true };
    let words = page(&b).to_string();
    for shown in ["KLN-1", "paid by bank", "Stella", "sketch", "she is late"] {
        assert!(words.contains(shown), "{shown}");
    }
    for private in ["Amy", "Audio", "2027-02-01", "secret", "/home"] {
        assert!(!words.contains(private), "{private}");
    }
    let page = page(&b);
    let sha = page["columns"][0]["cards"][0]["pictures"][0].as_str().unwrap();
    assert!(page["pictures"][sha].as_u64().unwrap() > 0);
}

#[test]
fn hidden_and_archived_cards_leave_nothing_behind() {
    for hide in [|c: &mut Card| c.hidden = true, |c: &mut Card| c.archived = true] {
        let mut b = full();
        b.doc.boards[0].share.shows.pictures = true;
        hide(&mut b.doc.boards[0].columns[0].cards[0]);
        let page = page(&b);
        assert_eq!((&page["columns"][0]["cards"], &page["labels"], &page["pictures"]), (&json!([]), &json!([]), &json!({})));
    }
}

#[test]
fn labels_keep_their_cards_when_others_are_left_out() {
    let mut b = full();
    let id = b.new_card(0, 1, "Bugs", 0, None);
    card_mut(&mut b.doc.boards[0], id).unwrap().labels = vec![4, 2];
    let page = page(&b);
    let names: Vec<&str> = page["labels"].as_array().unwrap().iter().filter_map(|l| l[0].as_str()).collect();
    assert_eq!(names, ["Audio", "Bug"]);
    assert_eq!(page["columns"][1]["cards"][0]["labels"], json!([1, 0]));
}

#[test]
fn a_large_picture_is_made_smaller() {
    let (w, h) = (PICTURE_SIDE * 2, 10);
    let img = Img { png: Arc::default(), rgba: Arc::new(vec![90; (w * h * 4) as usize]), w, h, tex: None };
    assert_eq!(crate::imgfmt::size_of(&Pic::of(&img).unwrap().jpeg), Some((PICTURE_SIDE, 5)));
    assert!(Pic::of(&Img::read(b"not a picture")).is_none());
}

fn public(b: &mut Board, id: &str) {
    b.set_share(0, Share { id: id.into(), ..Share::default() });
    b.shares.book.insert(id.into(), Kept { key: "k".into(), name: "Board".into(), ..Kept::default() });
}

#[test]
fn undo_never_changes_what_visitors_see_of_the_cards() {
    let mut b = full();
    public(&mut b, "one");
    b.doc.boards[0].columns[0].cards[0].text = "changed".into();
    let open = Share { id: "one".into(), shows: Shows { comments: true, ..Shows::default() } };
    b.set_share(0, open);
    b.commit_now();
    let shut = Share { id: "one".into(), ..Share::default() };
    b.set_share(0, shut.clone());
    b.step_board(false);
    assert_eq!(b.doc.boards[0].share, shut);
    b.step_board(true);
    assert_eq!(b.doc.boards[0].share, shut);
}

#[test]
fn a_board_that_goes_takes_its_page_along() {
    let mut b = full();
    b.new_board(None);
    b.commit_now();
    b.set_share(1, Share { id: "two".into(), ..Share::default() });
    b.shares.book.insert("two".into(), Kept::default());
    b.step_board(false);
    assert!(b.doc.boards.len() == 2 && !b.shares.book["two"].must_go(), "undo does not take a public board away");
    b.delete_board(1);
    assert!(b.shares.book["two"].must_go());
    b.step_board(false);
    assert_eq!((b.doc.boards.len(), b.doc.boards[1].share.id.as_str()), (2, ""), "it comes back, but not public");
}

/// Save as, or a copied folder: two files with the same page.
#[test]
fn a_copy_of_the_file_leaves_the_page_alone() {
    let dir = tempfile::tempdir().unwrap();
    let (first, copy) = (dir.path().join("first.kboard"), dir.path().join("copy.kboard"));
    let mut b = full();
    b.new_board(None);
    b.commit_now();
    b.set_share(1, Share { id: "page".into(), ..Share::default() });
    b.shares.book.insert("page".into(), Kept::default());
    std::fs::write(&first, "").unwrap();
    b.share_file(Some(first.clone()));
    assert!(b.shares.follows("page"), "saved for the first time, it takes its page along");
    b.share_file(Some(copy.clone()));
    assert!(b.shares.owns("page") && b.shares.elsewhere("page"));
    b.delete_board(1);
    assert!(!b.shares.book["page"].must_go(), "the first file still has it");
    b.share_file(Some(first.clone()));
    assert!(b.shares.follows("page"));
    std::fs::rename(&first, dir.path().join("renamed.kboard")).unwrap();
    b.share_file(Some(dir.path().join("renamed.kboard")));
    assert!(!b.shares.follows("page"), "no board here has that page any more");
}

#[test]
fn a_page_that_is_taken_back_is_sent_again() {
    let mut b = full();
    public(&mut b, "page");
    b.shares.states.insert("page".into(), State { sent: Some(b.doc.boards[0].clone()), ..State::default() });
    b.shares.book.get_mut("page").unwrap().file = Some("/copy.kboard".into());
    b.move_page(0);
    assert!(b.shares.follows("page") && b.shares.state("page").is_none());
}

#[test]
fn a_renamed_file_keeps_its_page() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = full();
    public(&mut b, "page");
    b.share_file(Some(dir.path().join("old.kboard")));
    b.share_file(Some(dir.path().join("new.kboard")));
    assert!(b.shares.follows("page"));
}

#[test]
fn a_file_with_several_boards_comes_in_one_step() {
    let mut b = full();
    b.commit_now();
    let boards = ["One", "Two"].map(|name| Bd { name: name.into(), ..Bd::default() }).into();
    b.import(files::Came { boards, pictures: HashMap::new() });
    b.commit_now();
    assert_eq!(b.doc.boards.len(), 3);
    b.step_board(false);
    assert_eq!(b.doc.boards.len(), 1);
}

#[test]
fn a_page_another_window_claimed_is_not_swept() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("board_pages.json");
    let mut b = full();
    b.shares = Shares::at(Some(store.clone()));
    // Seen while the other window was making it, long ago.
    b.shares.book.insert("page".into(), Kept { stop: true, ..Kept::default() });
    write(&store, |book| {
        book.insert("page".into(), Kept::default());
    })
    .unwrap();
    b.sweep(&egui::Context::default(), Instant::now());
    assert!(b.shares.stopping.is_none() && b.shares.owns("page"));
}

#[test]
fn a_copy_of_a_board_is_not_public() {
    let mut b = full();
    public(&mut b, "its page");
    b.new_board(Some(0));
    assert_eq!(b.doc.boards[1].share, Share::default());
    let file = files::own_file(b.doc.boards[0].clone(), 0, &b.imgs);
    assert!(!String::from_utf8_lossy(&file[0].1).contains("its page"));
}

#[test]
fn a_change_is_sent_once_the_board_rests() {
    let (mut state, mut bd, t) = (State::default(), Bd::default(), Instant::now());
    assert!(state.due(&bd, t), "a page is looked at once when the file opens");
    let sent = |bd: &Bd, said| Sent { board: bd.clone(), pics: Pics::new(), body: Value::Null, said };
    state.take(sent(&bd, Ok(Taken::default())), t);
    assert!(!state.due(&bd, t + TRY_AGAIN));
    bd.name = "C".into();
    assert!(!state.due(&bd, t));
    bd.name = "Co".into();
    assert!(!state.due(&bd, t + REST), "still typing");
    assert!(state.due(&bd, t + REST + REST));
    state.take(sent(&bd, Err(Refusal::Later("offline".into()))), t);
    assert!(!state.due(&bd, t + REST));
    assert!(state.due(&bd, t + TRY_AGAIN));
    state.take(sent(&bd, Err(Refusal::TooLarge { bytes: 9, limit: 5 })), t);
    assert!(!state.due(&bd, t + TRY_AGAIN * 10), "too large until it changes");
    state.take(sent(&bd, Err(Refusal::TakenDown)), t);
    assert!(!state.due(&bd, t + TRY_AGAIN * 10));
}

/// The server may hold what a failed try sent, a picture for example, so going back must be sent too.
#[test]
fn a_board_that_goes_back_after_a_failed_try_is_sent() {
    let (mut state, first, t) = (State::default(), Bd::default(), Instant::now());
    let sent = |bd: &Bd, said| Sent { board: bd.clone(), pics: Pics::new(), body: json!("copy"), said };
    state.due(&first, t);
    state.take(sent(&first, Ok(Taken::default())), t);
    let mut open = first.clone();
    open.share.shows.pictures = true;
    state.due(&open, t);
    state.take(sent(&open, Err(Refusal::Later("a picture broke off".into()))), t);
    assert!(!state.due(&first, t + TRY_AGAIN) && state.due(&first, t + TRY_AGAIN + REST));
    assert_eq!(state.body, Value::Null, "the same copy as before is not taken for sent");
}

#[test]
fn undo_leaves_hidden_cards_hidden() {
    let mut b = full();
    b.commit_now();
    b.doc.boards[0].columns[0].cards[0].title = "New".into();
    b.commit_now();
    let id = b.doc.boards[0].columns[0].cards[0].id;
    b.hide_cards(0, &[id], true);
    b.step_board(false);
    let first = |b: &Board| b.doc.boards[0].columns[0].cards.first().map(|c| (c.title.clone(), c.hidden));
    assert_eq!(first(&b), Some(("Portrait for Amy".into(), true)), "the title goes back, the card stays hidden");
    b.step_board(false);
    assert_eq!(first(&b), None);
    b.step_board(true);
    assert_eq!(first(&b), Some(("Portrait for Amy".into(), true)), "also after it was gone");
}

#[test]
fn an_older_file_shows_visitors_no_more_than_they_saw() {
    let mut b = full();
    public(&mut b, "one");
    let id = b.doc.boards[0].columns[0].cards[0].id;
    let kept = b.shares.book.get_mut("one").unwrap();
    (kept.shows, kept.hidden) = (Some(Shows::default()), HashSet::from([id]));
    b.doc.boards[0].share.shows.comments = true;
    b.hold_back(0);
    assert!(!b.doc.boards[0].share.shows.comments && b.doc.boards[0].columns[0].cards[0].hidden);
}

#[test]
fn an_old_sending_does_not_arrive_last() {
    let (old, new) = (Turn::next("page"), Turn::next("page"));
    assert_eq!(new.take(|| Ok(1)), Ok(1));
    assert!(old.take(|| Ok(1)).is_err());
    assert_eq!(Turn::next("other").take(|| Ok(2)), Ok(2));
}

#[test]
fn a_page_that_is_being_made_is_not_swept() {
    let kept = Kept { stop: true, made: seconds(), ..Kept::default() };
    assert!(!kept.must_go());
    assert!(Kept { made: seconds() - MAKING_MOST - 1, ..kept }.must_go());
}

#[test]
fn the_book_keeps_what_another_window_added() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("board_pages.json");
    let mut shares = Shares::at(Some(store.clone()));
    write(&store, |b| {
        b.insert("theirs".into(), Kept::default());
    })
    .unwrap();
    shares.note(|b| {
        b.insert("mine".into(), Kept { name: "Mine".into(), ..Kept::default() });
    });
    assert_eq!((read(&store).unwrap().len(), shares.book.len()), (2, 2));
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&store).unwrap().permissions()) & 0o777, 0o600);
    std::fs::write(&store, b"").unwrap();
    assert!(read(&store).unwrap().is_empty(), "Kiln broke off while it made the file");
    std::fs::write(&store, b"broken").unwrap();
    assert!(write(&store, |_| {}).is_err(), "a file that cannot be read is not written over");
}

/// Kiln against the real server on this machine: tools/boards_server_test.sh.
#[test]
#[ignore = "needs KILN_BOARDS_SERVER, a boards server"]
fn a_board_goes_to_a_real_server_and_away() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = egui::Context::default();
    let mut b = full();
    b.shares = Shares::at(Some(dir.path().join("board_pages.json")));
    b.share_file(None);
    b.doc.boards[0].share.shows.pictures = true;
    let until = |b: &mut Board, done: &dyn Fn(&Board) -> bool| {
        let from = Instant::now();
        while !done(b) {
            assert!(from.elapsed() < Duration::from_secs(20), "it takes too long");
            b.share_sync(&ctx);
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let get = |path: &str| {
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut said = agent.get(path).call().unwrap();
        (said.status().as_u16(), said.body_mut().read_to_vec().unwrap())
    };
    b.make_page(0);
    until(&mut b, &|b| !b.doc.boards[0].share.id.is_empty());
    let id = b.doc.boards[0].share.id.clone();
    let at = server::link(&id);
    let shown = || serde_json::from_slice::<Value>(&get(&format!("{at}/data.json")).1).unwrap();
    let sha = shown()["there"][0].as_str().unwrap().to_string();
    assert!(get(&format!("{at}/img/{sha}.jpg")).1.starts_with(b"\xff\xd8"));
    b.doc.boards[0].columns[0].cards[0].title = "Finished".into();
    until(&mut b, &|b| b.shares.states[&id].shows(&b.doc.boards[0]));
    assert_eq!(shown()["columns"][0]["cards"][0]["title"], "Finished");
    b.stop_page(&id);
    until(&mut b, &|b| b.shares.book.is_empty());
    assert_eq!(get(&at).0, 404);
    assert!(b.doc.boards[0].share.id.is_empty());
}

fn shot(name: &str, set: impl Fn(&mut Board) + 'static) {
    crate::test_support::shots::window(name, move |_, _| {
        let mut board = full();
        set(&mut board);
        board.shares.open(0);
        let mut shared = crate::modules::Shared::default();
        move |ui, gpu, rs| board.ui(ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 })
    });
}

#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_share_window() {
    shot("board_share_new", |b| {
        b.shares.book.insert("other".into(), Kept { name: "Old commissions".into(), ..Kept::default() });
    });
    shot("board_share_own", |b| {
        public(b, "x7Kq29aBcDeF0123");
        let sent = Some(b.doc.boards[0].clone());
        let taken = Taken { bytes: 1_300_000, limit: 5 << 20, ..Taken::default() };
        b.shares.states.insert("x7Kq29aBcDeF0123".into(), State { sent, taken, ..State::default() });
    });
    shot("board_share_large", |b| {
        public(b, "x7Kq29aBcDeF0123");
        let trouble = Some(Refusal::TooLarge { bytes: 7 << 20, limit: 5 << 20 });
        let again = Some(Instant::now() + TRY_AGAIN * 10);
        b.shares.states.insert("x7Kq29aBcDeF0123".into(), State { trouble, again, ..State::default() });
    });
    shot("board_share_copied", |b| {
        public(b, "x7Kq29aBcDeF0123");
        b.shares.book.values_mut().for_each(|k| k.file = Some("/elsewhere/Commissions.kboard".into()));
    });
    shot("board_share_offline", |b| {
        public(b, "x7Kq29aBcDeF0123");
        let trouble = Some(Refusal::Later("reaching the server: io: failed to lookup address information".into()));
        let again = Some(Instant::now() + TRY_AGAIN * 10);
        b.shares.states.insert("x7Kq29aBcDeF0123".into(), State { trouble, again, ..State::default() });
    });
    shot("board_share_far", |b| b.set_share(0, Share { id: "x7Kq29aBcDeF0123".into(), ..Share::default() }));
}
