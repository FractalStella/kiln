use super::*;
#[test]
fn markdown_in_and_out() {
    let b = from_markdown(
        "# Title\n\nSome **bold** and [a link](http://x.y) `code`\n\n- one\n  - two\n- [x] done\n\n| a | b |\n|---|---|\n| 1 | 2 |\n",
    );
    let d = Doc { blocks: b, ..Default::default() };
    assert!(matches!(&d.blocks[0], Block::Para(p) if p.kind == Kind::H1));
    let Block::Para(p) = &d.blocks[1] else { panic!() };
    assert!(p.runs.iter().any(|r| r.style.bold && r.text == "bold"));
    assert!(p.runs.iter().any(|r| r.style.link.as_deref() == Some("http://x.y")));
    assert!(d.blocks.iter().any(|b| matches!(b, Block::Para(p) if p.list == Some(ListKind::Check) && p.checked)));
    assert!(d.blocks.iter().any(|b| matches!(b, Block::Table(t) if t.rows.len() == 2)));
    let m = to_markdown(&d);
    assert!(
        m.contains("# Title")
            && m.contains("**bold**")
            && m.contains("[a link](http://x.y)")
            && m.contains("  - two")
            && m.contains("- [x] done")
            && m.contains("| 1 | 2 |")
    );
    let h = to_html(&d);
    assert!(h.contains("<strong>bold</strong>") && h.contains("<table>") && h.contains("<ul>"));
}
