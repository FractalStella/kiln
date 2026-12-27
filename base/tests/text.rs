use kiln_base::text::*;

#[test]
fn an_empty_name_shows_as_untitled() {
    assert_eq!(or_untitled(""), "Untitled");
    assert_eq!(or_untitled("  "), "Untitled");
    assert_eq!(or_untitled("Hero"), "Hero");
}

#[test]
fn base64_matches_the_standard_vectors_both_ways() {
    for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("foobar", "Zm9vYmFy")] {
        assert_eq!(b64(plain.as_bytes()), coded);
        assert_eq!(unb64(coded).as_deref(), Some(plain.as_bytes()));
        assert_eq!(unb64_lossy(coded), plain.as_bytes());
    }
    let every_byte: Vec<u8> = (0..=255).collect();
    assert_eq!(unb64(&b64(&every_byte)), Some(every_byte));
}

#[test]
fn unb64_reads_every_common_spelling_and_refuses_damage() {
    assert_eq!(unb64("-_8=").as_deref(), Some(&[0xfb, 0xff][..]), "URL-safe");
    assert_eq!(unb64("-_8").as_deref(), Some(&[0xfb, 0xff][..]), "URL-safe without padding");
    assert_eq!(unb64("+/8").as_deref(), Some(&[0xfb, 0xff][..]), "standard without padding");
    assert_eq!(unb64("aG k\n=").as_deref(), Some(&b"hi"[..]), "spaces and line breaks");
    assert_eq!(unb64("aG*k"), None);
    assert_eq!(unb64("a"), None);
}

#[test]
fn unb64_lossy_saves_what_it_can() {
    assert_eq!(unb64_lossy("aG*k"), b"hi", "skips what is not base64");
    assert_eq!(unb64_lossy("Zm9v\n YmFy"), b"foobar");
    assert_eq!(unb64_lossy("Zm9vY"), b"foo", "cut off in the middle of a byte");
    assert_eq!(unb64_lossy("-_8"), [0xfb, 0xff]);
    assert_eq!(unb64_lossy("Zm9vYmFy-+")[..6], *b"foobar", "both alphabets in one text");
    assert_eq!(unb64_lossy("***"), b"");
}

#[test]
fn xml_is_safe_in_text_and_in_attributes() {
    assert_eq!(xml_text("a<b>&\"c"), "a&lt;b&gt;&amp;\"c");
    assert_eq!(xml_attr("a<b>&\"c"), "a&lt;b&gt;&amp;&quot;c");
    assert_eq!(xml_text("&lt;"), "&amp;lt;", "already escaped text is escaped again, so it reads back the same");
}

#[test]
fn hex_goes_both_ways_and_refuses_what_is_not_hex() {
    assert_eq!(hex_bytes(&[0, 10, 255]), "000aff");
    assert_eq!(unhex_bytes("000aff"), Some(vec![0, 10, 255]));
    assert_eq!(unhex_bytes("000AFF"), Some(vec![0, 10, 255]));
    assert_eq!(unhex_bytes(""), Some(vec![]));
    for wrong in ["0", "0g", "+f", "é", "0 "] {
        assert_eq!(unhex_bytes(wrong), None, "{wrong}");
    }
}

#[test]
fn sha256_matches_the_published_vectors() {
    assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

#[test]
fn fuzzy_search_needs_every_letter_in_order() {
    assert!(fuzzy_score("d01", "Day01.cs").is_some());
    assert!(fuzzy_score("D 01", "day01.cs").is_some(), "case and spaces do not matter");
    assert_eq!(fuzzy_score("xyz", "Day01.cs"), None);
    assert_eq!(fuzzy_score("yad", "Day01.cs"), None);
    assert_eq!(fuzzy_score("", "anything"), Some(0));
}

#[test]
fn fuzzy_search_ranks_the_likely_one_first() {
    let score = |text| fuzzy_score("day", text).unwrap();
    assert!(score("src/Day01.cs") > score("src/data/yesterday.txt"), "the start of a name beats the middle");
    assert!(fuzzy_score("ab", "xabx") > fuzzy_score("ab", "xaxb"), "letters next to each other");
    assert!(fuzzy_score("b", "a_bc") > fuzzy_score("b", "abc_"), "a letter that starts a word");
    assert!(score("Day.cs") > score("Day01_old.cs"), "the shorter one wins a tie");
    assert!(score("src/day.cs") > score("day/src.cs"), "the file name beats its folder");
}

#[test]
fn wildcards_match_the_whole_text() {
    for (pattern, text) in
        [("*.json", "save.json"), ("level_??.tscn", "level_01.tscn"), ("a*b*", "aXbY"), ("*", ""), ("", ""), ("*é?", "caféx")]
    {
        assert!(wildcard(pattern, text), "{pattern} takes {text}");
    }
    for (pattern, text) in [("*.json", "save.json.bak"), ("A*", "abc"), ("?", ""), ("", "a"), ("a?", "a")] {
        assert!(!wildcard(pattern, text), "{pattern} refuses {text}");
    }
}

#[test]
fn sizes_read_well_at_every_step() {
    for (bytes, said) in [
        (0, "0 bytes"),
        (1023, "1023 bytes"),
        (1024, "1.0 KB"),
        (3482, "3.4 KB"),
        ((1 << 20) - 1, "1.0 MB"),
        (1 << 20, "1.0 MB"),
        ((1 << 30) - 1, "1.0 GB"),
        (3 << 30, "3.0 GB"),
        (5000 << 30, "5000.0 GB"),
    ] {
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
fn slugs_hold_only_small_ascii_letters_and_digits() {
    assert_eq!(slug("  Laser (Big) 2!", "_", "x"), "laser_big_2");
    assert_eq!(slug("Door-key", "-", "x"), "door-key");
    assert_eq!(slug("été", "_", "x"), "t");
    assert_eq!(slug("??", "_", "untitled"), "untitled");
}

#[test]
fn a_title_stays_readable_as_a_file_name() {
    assert_eq!(file_name(" Été / Boss: 2_b-c ", "note"), "Été _ Boss_ 2_b-c");
    assert_eq!(file_name("  ", "note"), "note");
    assert_eq!(file_name("../..", "note"), "_____", "never a way out of the folder");
}

#[test]
fn network_advice_names_the_likely_cause() {
    let clock = network_advice("invalid peer certificate: UnknownIssuer");
    let connection = network_advice("Dns Failed: resolve host");
    let other = network_advice("status code 500");
    assert!(clock.contains("clock"));
    assert!(connection.contains("internet connection"));
    for raw in ["Connection timed out", "bad proxy", "Timeout", "network unreachable"] {
        assert_eq!(network_advice(raw), connection, "{raw}");
    }
    assert_ne!(other, connection);
}

#[test]
fn plurals_follow_the_number_before_them() {
    for (written, read) in [
        ("1 key(s) selected", "1 key selected"),
        ("3 key(s)", "3 keys"),
        ("0 key(s)", "0 keys"),
        ("Imported 1 image(s) and 2 other file(s)", "Imported 1 image and 2 other files"),
        ("Mesh (1 layer(s)), 1 mesh(es), 2 match(es)", "Mesh (1 layer), 1 mesh, 2 matches"),
        ("1 option layer(s) to 11 bone(s)", "1 option layer to 11 bones"),
        ("tail (s)", "tail (s)"),
        ("No mark here", "No mark here"),
    ] {
        assert_eq!(pl(written.into()), read);
    }
}

#[test]
fn zero_has_no_minus_sign() {
    for (number, read) in [("-0.00", "0.00"), ("-0", "0"), ("−0,0", "0,0"), ("-0.01", "-0.01"), ("0.5", "0.5")] {
        assert_eq!(no_minus_zero(number.into()), read);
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
fn typed_names_are_split_at_commas() {
    assert_eq!(names(" Ann, Bob Lee ,,"), ["Ann", "Bob Lee"]);
    assert!(names(" , ").is_empty());
}
