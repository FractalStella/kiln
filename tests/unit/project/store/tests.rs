use super::*;
use crate::project::doc::hash_of;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kiln-store-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn blob(n: u8) -> (Hash, Vec<u8>) {
    let b = vec![n; 1000 + n as usize];
    (hash_of("raw", b.len() as u32, 0, &b), b)
}

#[test]
fn records_are_found_again_after_reopening() {
    let d = temp("reopen");
    let mut s = Store::open(&d).unwrap();
    for n in 1..5 {
        let (h, b) = blob(n);
        s.put(h, 2, &b).unwrap();
    }
    s.flush().unwrap();
    drop(s);
    let s = Store::open(&d).unwrap();
    assert_eq!(s.len(), 4);
    let (h, b) = blob(3);
    assert_eq!(s.get(&h), Some((2, b)));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_damaged_tail_of_our_own_pack_is_cut_off() {
    let d = temp("tail");
    let mut s = Store::open(&d).unwrap();
    let (h1, b1) = blob(1);
    let (h2, b2) = blob(2);
    s.put(h1, 2, &b1).unwrap();
    s.put(h2, 2, &b2).unwrap();
    s.flush().unwrap();
    let pack = s.packs[0].clone();
    drop(s);
    // A power loss can leave the right length filled with zeros.
    let len = std::fs::metadata(&pack).unwrap().len();
    let f = std::fs::OpenOptions::new().write(true).open(&pack).unwrap();
    let keep = len - b2.len() as u64 - REC_HEAD;
    f.set_len(keep).unwrap();
    f.set_len(len).unwrap();
    drop(f);
    let mut s = Store::open(&d).unwrap();
    // A child process another test is starting can hold a copy of the first store's lock until it runs its
    // program; the pack is then left for a later open to cut, so a few opens are allowed.
    for _ in 0..50 {
        if std::fs::metadata(&pack).unwrap().len() == keep {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        s = Store::open(&d).unwrap();
    }
    assert!(s.has(&h1));
    assert!(!s.has(&h2));
    assert_eq!(std::fs::metadata(&pack).unwrap().len(), keep);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn two_kilns_on_one_project_write_to_different_packs() {
    let d = temp("two");
    let mut a = Store::open(&d).unwrap();
    let mut b = Store::open(&d).unwrap();
    let (h1, b1) = blob(1);
    let (h2, b2) = blob(2);
    a.put(h1, 2, &b1).unwrap();
    b.put(h2, 2, &b2).unwrap();
    assert_ne!(a.packs.last(), b.packs.last());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn sealing_with_compaction_keeps_only_what_documents_use() {
    let d = temp("seal");
    std::fs::write(d.join(crate::project::workspace::MARK), "{\"name\": \"P\"}").unwrap();
    let px: Vec<u8> = (0..64 * 64 * 4).map(|i| (i % 200) as u8 + 1).collect();
    let png = crate::imgfmt::png(64, 64, &px, image::ExtendedColorType::Rgba8).unwrap();
    crate::project::pack::save(&d.join("a.kpaint"), "paint", &[("p.png".into(), png)]).unwrap();
    let store = Store::shared(&d).unwrap();
    let mut s = store.lock().unwrap();
    let (h, b) = blob(9);
    s.put(h, 2, &b).unwrap();
    assert_eq!(s.len(), 2);
    assert_eq!(s.unsealed().len(), 1);
    s.seal_all(true).unwrap();
    assert_eq!(s.len(), 1);
    assert!(!s.has(&h));
    assert!(s.unsealed().is_empty());
    // A sealed pack is never written again: the next record starts a new one.
    let before = s.packs.len();
    s.put(h, 2, &b).unwrap();
    assert_eq!(s.packs.len(), before + 1);
    drop(s);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_document_this_kiln_no_longer_opens_keeps_its_data() {
    let d = temp("retired");
    std::fs::write(d.join(crate::project::workspace::MARK), "{\"name\": \"P\"}").unwrap();
    let px: Vec<u8> = (0..64 * 64 * 4).map(|i| (i % 200) as u8 + 1).collect();
    let png = crate::imgfmt::png(64, 64, &px, image::ExtendedColorType::Rgba8).unwrap();
    crate::project::pack::save(&d.join("a.kroom"), "rooms", &[("p.png".into(), png)]).unwrap();
    let store = Store::shared(&d).unwrap();
    let mut s = store.lock().unwrap();
    let kept = s.len();
    assert!(kept > 0);
    s.seal_all(true).unwrap();
    assert_eq!(s.len(), kept);
    drop(s);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn records_read_from_bytes_stop_at_damage() {
    let mut bytes = pack::header(KIND).to_vec();
    bytes.extend_from_slice(&[0u8; WRITER_LEN as usize]);
    let (h, b) = blob(4);
    push_record(&mut bytes, &h, 2, &b);
    let good = bytes.len();
    push_record(&mut bytes, &h, 2, &b);
    bytes[good + 30] ^= 1;
    assert_eq!(records(&bytes).len(), 1);
}

#[test]
fn a_commit_carries_the_store_and_lost_data_comes_back_from_history() {
    let d = temp("git");
    let git = |args: &[&str]| crate::platform::git::run(&d, args).unwrap();
    git(&["init", "-q"]);
    git(&["config", "user.email", "t@example.com"]);
    git(&["config", "user.name", "T"]);
    std::fs::write(d.join(crate::project::workspace::MARK), "{\"name\": \"P\"}").unwrap();
    let px: Vec<u8> = (0..64 * 64 * 4).map(|i| (i % 199) as u8 + 1).collect();
    let png = crate::imgfmt::png(64, 64, &px, image::ExtendedColorType::Rgba8).unwrap();
    let doc = d.join("a.kpaint");
    crate::project::pack::save(&doc, "paint", &[("p.png".into(), png)]).unwrap();
    assert!(std::fs::read_to_string(d.join(".gitattributes")).unwrap().contains("*.kpaint merge=kiln"));
    git(&["add", "--", "a.kpaint", ".gitattributes", crate::project::workspace::MARK]);
    before_git(&d, true).unwrap();
    git(&["commit", "-q", "-m", "art"]);
    let tracked = git(&["ls-files", DIR]);
    assert!(tracked.contains(".kblob"), "{tracked}");
    // The pack is lost from the working tree (a bad copy, a clean): opening reads it back from git.
    let store = Store::shared(&d).unwrap();
    let packs = store.lock().unwrap().packs.clone();
    for p in &packs {
        std::fs::remove_file(p).unwrap();
    }
    {
        let mut s = store.lock().unwrap();
        s.packs.clear();
        s.sizes.clear();
        s.index.clear();
    }
    let _ = crate::project::take_damage();
    let l = crate::project::pack::load(&doc).unwrap();
    assert!(crate::project::take_damage().is_empty());
    assert_eq!(crate::imgfmt::decode_rgba(&l.entries["p.png"]).unwrap().2, px);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_staged_document_keeps_its_data_and_a_stash_leaves_packs_alone() {
    let d = temp("staged");
    let git = |args: &[&str]| crate::platform::git::run(&d, args).unwrap();
    git(&["init", "-q"]);
    git(&["config", "user.email", "t@example.com"]);
    git(&["config", "user.name", "T"]);
    std::fs::write(d.join(crate::project::workspace::MARK), "{\"name\": \"P\"}").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "start"]);
    let pic = |seed: u8| {
        let px: Vec<u8> = (0..64 * 64 * 4).map(|i| (i % 97) as u8 + seed).collect();
        crate::imgfmt::png(64, 64, &px, image::ExtendedColorType::Rgba8).unwrap()
    };
    let doc = d.join("a.kpaint");
    crate::project::pack::save(&doc, "paint", &[("p.png".into(), pic(1))]).unwrap();
    git(&["add", "--", "a.kpaint"]);
    let staged = referenced_for_commit(&d);
    // The working copy moves on; the staged version's tiles must survive compaction.
    crate::project::pack::save(&doc, "paint", &[("p.png".into(), pic(2))]).unwrap();
    let all = referenced_for_commit(&d);
    assert!(staged.iter().all(|h| all.contains(h)), "staged tiles are still referenced");
    // Before a stash, packs leave the index: the stash never takes them away.
    stage_with(&d);
    before_git(&d, false).unwrap();
    assert!(!git(&["diff", "--cached", "--name-only"]).contains(DIR));
    let packs: Vec<_> = Store::shared(&d).unwrap().lock().unwrap().packs.clone();
    assert!(packs.iter().all(|p| p.is_file()));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_stash_leaves_the_store_in_place() {
    let d = temp("stash");
    let git = |args: &[&str]| crate::platform::git::run(&d, args).unwrap();
    git(&["init", "-q"]);
    git(&["config", "user.email", "t@example.com"]);
    git(&["config", "user.name", "T"]);
    std::fs::write(d.join(crate::project::workspace::MARK), "{\"name\": \"P\"}").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "start"]);
    let px: Vec<u8> = (0..64 * 64 * 4).map(|i| (i % 89) as u8 + 3).collect();
    let png = crate::imgfmt::png(64, 64, &px, image::ExtendedColorType::Rgba8).unwrap();
    crate::project::pack::save(&d.join("a.kpaint"), "paint", &[("p.png".into(), png)]).unwrap();
    before_git(&d, false).unwrap();
    // As the git module's stash does: pathspec magic on, the store left out.
    let mut c = crate::platform::git::command(&d);
    c.env("GIT_LITERAL_PATHSPECS", "0").args(["stash", "push", "-q", "--include-untracked", "--"]).args(stash_pathspecs(&d));
    crate::platform::git::run_command(&mut c).unwrap();
    assert!(!d.join("a.kpaint").exists());
    let packs: Vec<_> = Store::shared(&d).unwrap().lock().unwrap().packs.clone();
    assert!(!packs.is_empty() && packs.iter().all(|p| p.is_file()));
    git(&["stash", "pop", "-q"]);
    assert!(crate::project::pack::load(&d.join("a.kpaint")).is_ok());
    let _ = std::fs::remove_dir_all(&d);
}
