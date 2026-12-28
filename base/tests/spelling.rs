use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use kiln_base::spelling::*;

/// The endings of a made-up language close to English: S makes plurals, D the past, U the opposite, and words with C can
/// be joined.
const ENDINGS: &str = "SET UTF-8\nTRY abdeorty\nCOMPOUNDFLAG C\nCOMPOUNDMIN 3\n\
    SFX S Y 3\nSFX S y ies [^aeiou]y\nSFX S 0 s [aeiou]y\nSFX S 0 s [^y]\nSFX D Y 1\nSFX D 0 ed .\nPFX U Y 1\nPFX U 0 un .\n";
const WORDS: &str = "8\nferry/S\nboat/SDUC\nday/S\nhouse/SC\nLondon\nthe\nété\ne-mail\n";

/// Saves these files in a temporary folder and opens the first one as a dictionary.
fn load(files: &[(&str, &[u8])]) -> std::io::Result<Dictionary> {
    let folder = tempfile::tempdir().unwrap();
    for (name, bytes) in files {
        fs::write(folder.path().join(name), bytes).unwrap();
    }
    Dictionary::load(&folder.path().join(files[0].0))
}

fn small() -> Dictionary {
    load(&[("small.dic", WORDS.as_bytes()), ("small.aff", ENDINGS.as_bytes())]).unwrap()
}

#[test]
fn words_are_known_with_their_endings_and_joined() {
    let words = small();
    for right in ["ferry", "ferries", "boats", "days", "unboat", "unboated", "houseboat", "été", "e-mail"] {
        assert!(words.knows(right), "{right}");
    }
    for wrong in ["ferrys", "daies", "bota", "housed", "dayboat", "ete"] {
        assert!(!words.knows(wrong), "{wrong}");
    }
}

#[test]
fn capitals_and_apostrophes_are_understood() {
    let words = small();
    for right in
        ["Boat", "BOAT", "The", "London", "London's", "London’s", "'boat'", "’boat’", "NASA", "NASA's", "XQZ’s", "x", "", "'", "42"]
    {
        assert!(words.knows(right), "{right}");
    }
    for wrong in ["london", "bOAT", "Bota's", "'bota'"] {
        assert!(!words.knows(wrong), "{wrong}");
    }
}

#[test]
fn a_wrong_word_gets_a_few_corrections() {
    let words = small();
    assert_eq!(words.suggest("bota")[0], "boat");
    assert_eq!(words.suggest("Bota")[0], "Boat");
    assert!(words.suggest("theboat").contains(&"the boat".to_string()));
    assert!(words.suggest("qqqqqqqq").is_empty());
    let many = load(&[("many.txt", b"bat\ncat\nhat\nmat\nrat\nsat\nvat\n")]).unwrap();
    assert_eq!(many.suggest("zat").len(), 5);
}

#[test]
fn a_learned_word_is_accepted() {
    let mut words = small();
    for word in ["Zorblax", "and/or", "Zor’b", " spaced ", ""] {
        words.learn(word);
    }
    for right in ["Zorblax", "Zorblax's", "and/or", "Zor’b", "Zor'b", "spaced"] {
        assert!(words.knows(right), "{right}");
    }
    assert!(!words.knows("zorblax") && !words.knows("Zorblaxs"));
}

#[test]
fn a_plain_list_of_words_is_a_dictionary() {
    let words = load(&[("list.txt", "\u{feff}hello\r\nété\r\n\r\nand/or\r\n".as_bytes())]).unwrap();
    assert!(["hello", "Hello", "été", "and/or"].iter().all(|word| words.knows(word)));
    assert!(!words.knows("hellos"));
}

#[test]
fn accents_are_read_the_way_the_dictionary_writes_them() {
    let cases: [(&str, &[u8], &str); 5] = [
        ("SET ISO8859-1\n", b"1\n\xe9t\xe9\n", "été"),
        ("SET ISO8859-2\r\n", b"1\n\xb3\xf3d\xbc\n", "łódź"),
        ("SET microsoft-cp1251\n", b"1\n\xe4\xee\xec\n", "дом"),
        ("", b"1\n\xe9t\xe9\n", "été"),
        ("", "1\nété\n".as_bytes(), "été"),
    ];
    for (endings, bytes, word) in cases {
        let words = load(&[("old.dic", bytes), ("old.aff", endings.as_bytes())]).unwrap();
        assert!(words.knows(word), "{endings:?} {word}");
        assert!(!words.knows("other"));
    }
}

#[test]
fn a_dictionary_without_its_endings_or_its_count_still_opens() {
    let words = load(&[("alone.DIC", b"boat/S\nhouse\n")]).unwrap();
    assert!(words.knows("boat") && words.knows("house"));
    assert!(!words.knows("boats"));
    assert!(load(&[("wrong count.dic", b"99999999999999\nboat\n")]).unwrap().knows("boat"));
}

#[test]
fn a_missing_empty_or_damaged_dictionary_is_an_error_that_names_it() {
    let missing = Dictionary::load(Path::new("none.dic")).err().unwrap();
    assert_eq!(missing.kind(), ErrorKind::NotFound);
    assert!(missing.to_string().contains("none.dic"));
    for files in [
        &[("empty.dic", &b""[..])][..],
        &[("empty.txt", b"\n\n")],
        &[("empty.dic", b"0\n")],
        &[("bad.dic", b"1\nboat/S\n"), ("bad.aff", b"SFX S Y many\n")],
    ] {
        let wrong = load(files).err().unwrap();
        assert_eq!(wrong.kind(), ErrorKind::InvalidData);
        assert!(wrong.to_string().contains(files[0].0), "{wrong}");
    }
}

#[test]
fn dictionaries_are_found_with_english_first() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["zz_AA.dic", "zz_AA.aff", "en_US.txt", "en_US.dic", "en_AU.dic", "aa_list.txt", MY_WORDS, "notes.md"] {
        fs::write(folder.path().join(name), "x").unwrap();
    }
    // The computer that runs this test can have dictionaries of its own.
    let own = |found: Vec<std::path::PathBuf>| {
        let own = found.into_iter().filter(|file| file.starts_with(folder.path()));
        own.map(|file| file.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>()
    };
    assert_eq!(own(installed(Some(folder.path()))), ["en_US.dic", "en_US.txt", "en_AU.dic", "aa_list.txt", "zz_AA.dic"]);
    assert!(own(installed(None)).is_empty());
    assert!(own(installed(Some(&folder.path().join("none")))).is_empty());
}
