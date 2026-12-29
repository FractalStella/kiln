use super::*;

fn block(words: &str) -> Block {
    let mut b = Block::new([10.0, 20.0], Look::default());
    b.rewrite(words);
    b
}

#[test]
fn typing_keeps_each_letters_look() {
    let mut b = block("one two");
    b.restyle(4..7, |s| s.look.bold = true);
    assert_eq!(b.spans.iter().map(|s| s.len).collect::<Vec<_>>(), [4, 3]);
    b.rewrite("one more two");
    assert_eq!(b.spans.iter().map(|s| s.len).sum::<usize>(), b.words.len());
    let bold: Vec<_> = b.stretches().filter(|(_, s)| s.look.bold).map(|(r, _)| r).collect();
    assert!(b.words[bold[0].clone()].ends_with("two"));
    b.rewrite("");
    assert_eq!((b.spans.len(), b.spans[0].len), (1, 0), "an empty block still has a look to type with");
}

#[test]
fn typing_after_a_stretch_takes_its_look() {
    let mut b = block("ab");
    b.restyle(1..2, |s| s.look.bold = true);
    b.rewrite("abc");
    assert_eq!(b.spans.last().map(|s| (s.len, s.look.bold)), Some((2, true)));
}

#[test]
fn wide_letters_are_cut_between_characters() {
    let mut b = block("héé");
    b.spans = vec![Span { len: 2, ..Span::default() }, Span { len: 99, ..Span::default() }];
    b.mend();
    let mut at = 0;
    for s in &b.spans {
        at += s.len;
        assert!(b.words.is_char_boundary(at));
    }
    assert_eq!(at, b.words.len());
}

#[test]
fn scaling_the_picture_takes_the_letters_along() {
    let mut t = Lettering::of(block("a"));
    t.reframe([2.0, 2.0], [5.0, 0.0]);
    assert_eq!((t.blocks[0].at, t.blocks[0].size()), ([25.0, 40.0], 96.0));
}

#[test]
fn a_name_comes_from_the_first_words() {
    assert_eq!(Lettering::of(block("\n Hello there\nyou")).title(), "Hello there");
    assert!(Lettering::of(block(" ")).blank());
}

#[test]
fn it_reads_back_what_it_wrote() {
    let mut b = block("Bang");
    styles::ready()[6].put(&mut b);
    b.bubble = Some(bubble::Bubble::of(bubble::Shape::Shout));
    let t = Lettering { sheet: Some(panels::Sheet::sized(800.0, 1200.0)), blocks: vec![b], stale: false };
    let text = serde_json::to_string(&t).unwrap();
    assert_eq!(serde_json::from_str::<Lettering>(&text).unwrap(), t);
}
