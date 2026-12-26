use super::*;
#[test]
fn tables_and_checkboxes() {
    let src = "| Month | Savings |\n| -------- | ------- |\n| January | $250 |\n| March |\n\n[ ] one\n- [x] two\n```\n[ ] not me\n```\n- [ ] three";
    let b = parse(src);
    assert_eq!(
        b[0],
        Block::Table(vec![
            vec!["Month".into(), "Savings".into()],
            vec!["January".into(), "$250".into()],
            vec!["March".into(), String::new()]
        ])
    );
    assert_eq!(b[1..3], [Block::Task(0, false, "one".into()), Block::Task(0, true, "two".into())]);
    assert!(toggle_task(src, 1).contains("- [ ] two"));
    assert!(toggle_task(src, 2).ends_with("- [x] three"));
    assert!(toggle_task(src, 2).contains("[ ] not me"));
}
#[test]
fn reads_the_usual_markdown() {
    let b = parse("# Title\n\nSome **bold** text\nsame paragraph\n\n- one\n  - two\n1. first\n> said\n```\nlet x = 1;\n```\n---\n");
    assert_eq!(
        b,
        vec![
            Block::Heading(1, "Title".into()),
            Block::Para("Some **bold** text same paragraph".into()),
            Block::Bullet(0, "one".into()),
            Block::Bullet(1, "two".into()),
            Block::Numbered(0, "1".into(), "first".into()),
            Block::Quote("said".into()),
            Block::Code("let x = 1;".into()),
            Block::Rule
        ]
    );
    assert_eq!(
        spans("a **b** *c* `d*e`"),
        vec![("a ".into(), 0), ("b".into(), 1), (" ".into(), 0), ("c".into(), 2), (" ".into(), 0), ("d*e".into(), 4)]
    );
    let h = to_html(&b);
    assert!(
        h.contains("<h1>Title</h1>")
            && h.contains("<b>bold</b>")
            && h.contains("<ul>")
            && h.contains("</ul>\n<ol>")
            && h.contains("<pre>let x = 1;</pre>")
    );
    assert_eq!(esc("<a&b>"), "&lt;a&amp;b&gt;");
}

#[test]
fn html_img_line_is_a_picture() {
    for t in ["<img src=\"a.png\" alt=\"x\">", "<img alt='x' src='a.png' />"] {
        assert_eq!(parse(t), vec![Block::Image("x".into(), "a.png".into())], "{t}");
    }
    assert!(!matches!(parse("<img src=\"a.png\"> text")[0], Block::Image(..)));
}
#[test]
fn a_wiki_link_is_a_run_of_its_own_and_not_inside_code() {
    assert_eq!(wiki_links("a [[ Town ]] [[]] [[open").iter().map(|l| l.1).collect::<Vec<_>>(), ["Town"]);
    let runs = linked_spans("**by [[Mira]] now** `[[x]]`");
    let of = |w: &str| runs.iter().find(|r| r.0 == w).map(|r| (r.1, r.2.clone()));
    assert_eq!(of("Mira"), Some((1, Some(Link::Note))));
    assert_eq!(of(" now"), Some((1, None)));
    assert_eq!(of("[[x]]"), Some((4, None)));
}

#[test]
fn a_web_link_shows_its_words_and_only_leads_to_the_web() {
    let runs =
        linked_spans("see [**the** site](https://a.org/x#y), [run](file:///bin/sh), ![pic](https://a.org/p.png) `[c](https://a.org)`");
    let links: Vec<_> = runs.iter().filter(|r| r.2.is_some()).map(|r| r.0.as_str()).collect();
    assert_eq!(links, ["the", " site"]);
    assert_eq!(runs.iter().find(|r| r.0 == "the").unwrap().2, Some(Link::Web("https://a.org/x#y".into())));
    let rest: String = runs.iter().filter(|r| r.2.is_none()).map(|r| r.0.as_str()).collect();
    assert_eq!(rest, "see , [run](file:///bin/sh), ![pic](https://a.org/p.png) [c](https://a.org)");
    let own = linked_spans("[Foo](https://a.org/Foo_(bar)) end");
    assert_eq!(own[0].2, Some(Link::Web("https://a.org/Foo_(bar)".into())));
    assert_eq!(own[1].0, " end");
}

#[test]
fn tags_are_found_where_they_stand() {
    let text = "a #lore, (#Quest-1) not #123, a#b or # alone";
    let found = tag_marks(text);
    assert_eq!(found.iter().map(|(_, t)| *t).collect::<Vec<_>>(), ["lore", "Quest-1"]);
    assert_eq!(found.iter().map(|(at, _)| &text[at.clone()]).collect::<Vec<_>>(), ["#lore", "#Quest-1"]);
}

#[test]
fn headings_are_listed_with_where_their_lines_end() {
    let found = headings("# One\n```\n# not one\n```\n## **Two** [[Town]]");
    let seen: Vec<_> = found.iter().map(|h| (h.level, h.words.as_str(), h.end)).collect();
    assert_eq!(seen, [(1, "One", 5), (2, "Two Town", 43)]);
}

#[test]
fn a_wiki_link_in_code_is_no_link() {
    let text = "[[A]] `[[B]]` [[C]]\n```\n[[D]]\n```\nlone ` tick [[E]]\n[[F]]";
    let found = wiki_links(text);
    assert_eq!(
        found.iter().map(|(at, name)| (&text[at.clone()], *name)).collect::<Vec<_>>(),
        [("[[A]]", "A"), ("[[C]]", "C"), ("[[F]]", "F")]
    );
}
