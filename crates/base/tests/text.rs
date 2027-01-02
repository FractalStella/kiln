use kiln_base::text::*;

#[test]
fn sha256_matches_the_published_vectors() {
    assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

#[test]
fn search_needs_every_letter_in_order() {
    let files = ["Day01.cs", "night.cs"];
    assert_eq!(search("d01", &files), [0]);
    assert_eq!(search("DAY 01", &files), [0], "case and spaces do not matter");
    assert!(search("yad", &files).is_empty());
    assert!(search("nihgt", &files).is_empty(), "no guessing at typos");
    assert_eq!(search("", &files), [0, 1], "nothing typed shows the whole list, in its own order");
    assert_eq!(search("été", &["été.png", "ete.png"]), [0]);
}

#[test]
fn search_puts_the_likely_one_first() {
    let best = |typed, list: &[&str]| list[search(typed, list)[0]].to_string();
    assert_eq!(best("day", &["src/data/yesterday.txt", "src/Day01.cs"]), "src/Day01.cs", "the start of a word");
    assert_eq!(best("ab", &["xaxb", "xabx"]), "xabx", "letters next to each other");
    assert_eq!(best("docx", &["docs/old/Gfx3d.md", "scribe/rich/docx.rs"]), "scribe/rich/docx.rs");
}

#[test]
fn sizes_read_like_in_windows_explorer() {
    for (bytes, said) in
        [(0, "0 B"), (1023, "1023 B"), (1024, "1 kB"), (3482, "3.4 kB"), (34_812_723, "33.2 MB"), (3 << 30, "3 GB"), (5 << 40, "5 TB")]
    {
        assert_eq!(size_text(bytes), said);
    }
}

#[test]
fn letters_that_are_not_kept_become_one_gap() {
    assert_eq!(keep_letters("Été: Demo  2", "-", char::is_alphanumeric), "Été-Demo-2");
    assert_eq!(keep_letters("  a  ", "-", char::is_alphanumeric), "a", "no gap at the ends");
    assert_eq!(keep_letters("??", "-", char::is_alphanumeric), "");
}

#[test]
fn slugs_hold_only_small_plain_letters_and_digits() {
    assert_eq!(slug("  Laser (Big) 2!", "_", "x"), "laser_big_2");
    assert_eq!(slug("Door-key", "-", "x"), "door-key");
    assert_eq!(slug("Été à Paris", "_", "x"), "ete_a_paris", "accents become plain letters");
    assert_eq!(slug("🎵 tune", "_", "x"), "musical_note_tune");
    assert_eq!(slug("??", "_", "untitled"), "untitled");
}

#[test]
fn a_title_becomes_a_safe_file_name() {
    for (title, name) in [
        (" Été / Boss: 2_b-c ", "Été _ Boss_ 2_b-c"),
        ("🎵 v1.2", "🎵 v1.2"),
        ("  ", "note"),
        ("con", "_"),
        ("COM1.txt", "_"),
        ("end.", "end_"),
        ("..", "_"),
    ] {
        assert_eq!(file_name(title, "note"), name, "{title}");
    }
    assert!(!file_name("../../etc", "note").contains('/'), "never a way out of the folder");
    assert_eq!(file_name(&("a".repeat(199) + " b"), "note"), "a".repeat(199), "no space left at the cut");
    let long = file_name(&"é".repeat(400), "note");
    assert!(format!("{long} 12.kpaint").len() <= 255, "a disk accepts it, with a number and an ending too");
}

#[test]
fn words_follow_their_number() {
    for (n, word, said) in [
        (0, "key", "0 keys"),
        (1, "key", "1 key"),
        (2, "key", "2 keys"),
        (2, "mesh", "2 meshes"),
        (2, "brush", "2 brushes"),
        (2, "vertex", "2 vertices"),
        (2, "copy", "2 copies"),
        (3, "new item", "3 new items"),
        (2, "LOD", "2 LODs"),
        (1, "axis", "1 axis"),
        (2, "axis", "2 axes"),
    ] {
        assert_eq!(count(n, word), said);
    }
}

#[test]
fn a_taken_name_gets_the_first_free_number() {
    let taken = |name: &str| ["Hero", "Hero 2", "Layer 1"].contains(&name);
    assert_eq!(numbered_name("Villain", " ", taken), "Villain");
    assert_eq!(numbered_name("Hero", " ", taken), "Hero 3");
    assert_eq!(numbered_name("Hero", "_", taken), "Hero_2");
    assert_eq!(free_name(1, |n| format!("Layer {n}"), taken), "Layer 2");
    assert_eq!(free_name(5, |n| format!("Layer {n}"), taken), "Layer 5");
}

#[test]
fn lines_are_added_once() {
    assert_eq!(with_lines("", &["a", "b"]), "a\nb\n");
    assert_eq!(with_lines("x\r\n a \r\ny", &["a", "b"]), "x\r\n a \r\ny\nb\n");
    assert_eq!(with_lines("a", &["a"]), "a");
}
