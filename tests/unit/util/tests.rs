use super::{files::*, text::*, time::*};

#[test]
fn b64_matches_the_standard_vectors() {
    for (plain, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("foobar", "Zm9vYmFy")] {
        assert_eq!(b64(plain.as_bytes()), coded);
        assert_eq!(unb64_lossy(coded), plain.as_bytes());
    }
    let all: Vec<u8> = (0..=255).collect();
    assert_eq!(unb64_lossy(&b64(&all)), all);
    assert_eq!(unb64_lossy("Zm9v\n YmFy"), b"foobar");
}

#[test]
fn xml_escapes() {
    assert_eq!(xml_text("a<b>&\"c"), "a&lt;b&gt;&amp;\"c");
    assert_eq!(xml_attr("a<b>&\"c"), "a&lt;b&gt;&amp;&quot;c");
}

#[test]
fn save_file_replaces_in_place_and_leaves_no_temp_file() {
    let dir = std::env::temp_dir().join(format!("kiln-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("scene.tscn");
    save_file(&file, "one").unwrap();
    save_file(&file, "two").unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "two");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        let link = dir.join("link.tscn");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        save_file(&link, "three").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "three");
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o755);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unb64_is_strict_and_reads_url_safe() {
    assert_eq!(unb64("aGk=").as_deref(), Some(&b"hi"[..]));
    assert_eq!(unb64("-_8=").as_deref(), Some(&[0xfb, 0xff][..]));
    assert_eq!(unb64("aG k\n=").as_deref(), Some(&b"hi"[..]));
    assert!(unb64("aG*k").is_none());
    assert_eq!(unb64_lossy("aG*k"), b"hi");
}

#[test]
fn a_taken_name_gets_the_first_free_number() {
    let taken = |name: &str| ["Hero", "Hero 2", "Layer 1"].contains(&name);
    assert_eq!(numbered_name("Villain", " ", taken), "Villain");
    assert_eq!(numbered_name("Hero", " ", taken), "Hero 3");
    assert_eq!(numbered_name("Hero", "_", taken), "Hero_2");
    assert_eq!(free_name(1, |n| format!("Layer {n}"), taken), "Layer 2");
}

#[test]
fn the_next_name_goes_on_with_the_number_a_name_ends_in() {
    let next = |name: &str| next_name(name, |n| n == "Hero 2");
    assert_eq!(next("Hero"), "Hero 3");
    assert_eq!(next("Page 4"), "Page 5");
    assert_eq!(next("page_09"), "page_10");
    assert_eq!(next("hero_run"), "hero_run_2");
    assert_eq!(next("icon 32x32"), "icon 32x32 2");
    assert_eq!(next("7"), "7 2");
    assert_eq!((unnumbered("Page 4"), unnumbered("32x32")), ("Page", "32x32"));
}

#[test]
fn fuzzy_prefers_tight_matches_and_rejects_missing_letters() {
    assert!(fuzzy_score("d01", "Day01.cs").is_some());
    assert!(fuzzy_score("xyz", "Day01.cs").is_none());
    let tight = fuzzy_score("day", "src/Day01.cs").unwrap();
    let loose = fuzzy_score("day", "src/data/yesterday.txt").unwrap();
    assert!(tight > loose);
    assert_eq!(fuzzy_score("", "anything"), Some(0));
}

#[test]
fn wildcard_matches_like_a_shell() {
    assert!(wildcard("*.json", "save.json"));
    assert!(wildcard("level_??.tscn", "level_01.tscn"));
    assert!(!wildcard("*.json", "save.json.bak"));
    assert!(wildcard("a*b*", "aXbY"));
    assert!(!wildcard("A*", "abc"));
}

#[test]
fn dates() {
    assert_eq!(civil(0), (1970, 1, 1));
    assert_eq!(civil(19782), (2024, 2, 29));
    assert_eq!(civil(20770), (2026, 11, 13));
    assert!(is_date("2026-11-13") && !is_date("13/11/2026"));
}

#[test]
fn days_refuses_dates_that_do_not_exist() {
    assert_eq!(days("1970-01-01"), Some(0));
    assert_eq!(days("2024-02-29"), Some(19782));
    assert_eq!(days("2026-02-31"), None);
    assert_eq!(civil(days("2026-11-13").unwrap()), (2026, 11, 13));
}

#[test]
fn ago_reads_the_same_everywhere() {
    let day = 86_400;
    for (secs, said) in [
        (0, "just now"),
        (59, "just now"),
        (120, "2 min ago"),
        (7200, "2 h ago"),
        (day + 5, "yesterday"),
        (3 * day, "3 days ago"),
        (15 * day, "2 weeks ago"),
        (90 * day, "3 months ago"),
        (400 * day, "a year ago"),
        (800 * day, "2 years ago"),
    ] {
        assert_eq!(ago(1_000_000_000 - secs, 1_000_000_000), said, "{secs} s");
    }
    assert_eq!(ago(10, 5), "just now", "a time in the future reads as now");
}

#[test]
fn blend_spaces_round_trip_every_stored_code() {
    use super::color::BlendSpace;
    for space in [BlendSpace::Linear, BlendSpace::Gamma] {
        for v in 0..=255u8 {
            assert_eq!(space.encode(space.decode(v)), v, "{space:?} {v}");
        }
        assert_eq!(BlendSpace::from_key(space.key()), Some(space));
    }
}

#[test]
fn hex_colours_are_read_with_three_six_or_eight_digits() {
    use super::color::{parse_hex, parse_rgb};
    assert_eq!(parse_hex("#ff7a2e"), Some([255, 122, 46, 255]));
    assert_eq!(parse_hex(" FF7A2E80 "), Some([255, 122, 46, 128]));
    assert_eq!(parse_hex("#f80"), Some([255, 136, 0, 255]));
    assert_eq!(parse_rgb("#ff7a2e80"), Some([255, 122, 46]));
    for wrong in ["", "#", "red", "#12", "#12345", "#gggggg", "#+1+2+3", "é1234", "#1234567"] {
        assert_eq!(parse_hex(wrong), None, "{wrong}");
    }
}

#[test]
fn slugs_have_one_gap_per_run_and_none_at_the_ends() {
    assert_eq!(slug("  Laser (Big) 2!", "_", "x"), "laser_big_2");
    assert_eq!(slug("Door-key", "-", "x"), "door-key");
    assert_eq!(slug("été", "_", "x"), "t");
    assert_eq!(slug("??", "_", "untitled"), "untitled");
    assert_eq!(only("Été: Demo  2", "-", char::is_alphanumeric), "Été-Demo-2");
}

#[test]
fn a_title_stays_readable_as_a_file_name() {
    assert_eq!(file_name(" Été / Boss: 2_b-c ", "note"), "Été _ Boss_ 2_b-c");
    assert_eq!(file_name("  ", "note"), "note");
    assert_eq!(file_name("..", "note"), "__");
}

#[test]
fn sizes_reach_gigabytes_and_a_past_moment_never_panics() {
    assert_eq!(size_text(12), "12 bytes");
    assert_eq!(size_text(3 << 30), "3.0 GB");
    instant_ago(u64::MAX / 4);
    assert!(instant_ago(0).elapsed().as_secs() < 5);
}

#[test]
fn a_short_number_drops_only_zeros_after_the_dot() {
    let shown = [(1.5, 3), (2.0, 3), (100.0, 0), (-0.0004, 3), (0.1 + 0.2, 4)].map(|(v, places)| short_number(v, places));
    assert_eq!(shown, ["1.5", "2", "100", "0", "0.3"]);
}
