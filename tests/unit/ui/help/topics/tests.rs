use super::*;

#[test]
fn every_topic_is_short() {
    for (id, _) in FILES {
        let topics = of(id);
        assert!(!topics.is_empty(), "{id} has no topics");
        for t in topics {
            let name = format!("{id}: {}", t.title);
            assert!(!t.text.is_empty(), "{name} has no sentence");
            assert!(t.text.len() <= 260, "{name} is a block of text");
            // A sentence ends at ". " followed by a capital; "e.g. x" and ".kbrush" do not.
            let ends = t.text.split(". ").skip(1).filter(|rest| rest.starts_with(char::is_uppercase)).count();
            assert!(ends < 2, "{name} has more than two sentences");
            assert!(t.keys.iter().all(|(what, keys)| !what.is_empty() && !keys.is_empty()), "{name}: empty key row");
        }
    }
}

#[test]
fn a_bracket_can_be_a_key() {
    let t = parse("# Brush\nSizes.\n[[ ]] Brush size");
    assert_eq!(t[0].keys, vec![("Brush size", "[ ]")]);
}

#[test]
fn every_line_of_a_file_belongs_to_a_topic() {
    for (id, file) in FILES {
        let lines = file.lines().filter(|l| !l.trim().is_empty()).count();
        let read: usize = of(id).iter().map(|t| 2 + t.keys.len()).sum();
        assert_eq!(lines, read, "{id}: a line was lost");
    }
}
