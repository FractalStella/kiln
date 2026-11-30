use super::*;
fn bold() -> Style {
    Style { bold: true, ..Default::default() }
}
fn doc(paras: &[&str]) -> Doc {
    Doc { blocks: paras.iter().map(|t| Block::Para(Para::new(Kind::Body, t))).collect(), ..Default::default() }
}
fn text(d: &Doc, b: usize) -> String {
    d.para(Pid::top(b)).unwrap().text()
}

#[test]
fn insert_and_delete_across_runs() {
    let mut p = Para::new(Kind::Body, "héllo world");
    p.format(0, 5, &|s| s.bold = true);
    assert_eq!(p.runs.len(), 2);
    assert_eq!(p.runs[0].text, "héllo");
    p.insert(5, "!", bold());
    assert_eq!(p.runs.len(), 2, "same style joins the run");
    assert_eq!(p.text(), "héllo! world");
    p.insert(3, "X", Style::default());
    assert_eq!(p.runs.len(), 4);
    assert_eq!(p.text(), "hélXlo! world");
    p.delete(2, 9);
    assert_eq!(p.text(), "héorld");
    assert_eq!(p.runs.len(), 2);
    assert!(p.runs[0].style.bold && !p.runs[1].style.bold);
    p.delete(0, 99);
    assert!(p.runs.is_empty());
    let mut q = Para::new(Kind::Body, "abc");
    q.format(1, 2, &|s| s.italic = true);
    assert_eq!(q.slice(1, 3).len(), 2);
    assert!(q.style_at(2).italic && !q.style_at(1).italic && !q.style_at(0).italic);
    assert_eq!(q.all(1, 2, &|s| s.italic), Some(true));
    assert_eq!(q.all(0, 2, &|s| s.italic), Some(false));
    assert_eq!(q.all(1, 1, &|s| s.italic), None);
}
#[test]
fn split_and_merge_paragraphs() {
    let mut d = doc(&["first line", "second"]);
    d.set_paras(Pos::new(0, 0), Pos::new(0, 0), &|p| p.kind = Kind::H1);
    let p = d.split(Pos::new(0, 5));
    assert_eq!(p, Pos::new(1, 0));
    assert_eq!(text(&d, 0), "first");
    assert_eq!(text(&d, 1), " line");
    assert!(matches!(&d.blocks[1], Block::Para(p) if p.kind == Kind::H1), "splitting mid-heading keeps the heading");
    let p = d.split(Pos::new(1, 5));
    assert!(matches!(&d.blocks[p.p.block], Block::Para(p) if p.kind == Kind::Body), "Enter at the end of a heading goes back to body text");
    assert_eq!(d.join_back(Pid::top(2)), Join::Moved(Pos::new(1, 5)));
    assert_eq!(d.blocks.len(), 3);
    assert_eq!(d.join_forward(Pid::top(0)), Join::Moved(Pos::new(0, 5)));
    assert_eq!(text(&d, 0), "first line");
    assert_eq!(text(&d, 1), "second");
    d.set_paras(Pos::new(1, 0), Pos::new(1, 0), &|p| p.list = Some(ListKind::Bullet));
    assert_eq!(d.join_back(Pid::top(1)), Join::Moved(Pos::new(1, 0)));
    assert!(d.para(Pid::top(1)).unwrap().list.is_none());
}
#[test]
fn delete_and_insert_across_paragraphs() {
    let mut d = doc(&["one two", "three", "four five"]);
    let c = d.delete(Pos::new(2, 4), Pos::new(0, 3));
    assert_eq!(c, Pos::new(0, 3));
    assert_eq!(d.blocks.len(), 1);
    assert_eq!(text(&d, 0), "one five");
    let c = d.insert_text(Pos::new(0, 3), " A\nB\nC", &bold());
    assert_eq!(c, Pos::new(2, 1));
    assert_eq!(text(&d, 0), "one A");
    assert_eq!(text(&d, 2), "C five");
    let frag = d.copy(Pos::new(0, 4), Pos::new(2, 1));
    assert_eq!(frag.len(), 3);
    assert_eq!(plain_of(&frag), "A\nB\nC");
    let mut e = doc(&["xy"]);
    let c = e.insert_blocks(Pos::new(0, 1), frag);
    assert_eq!(e.all_text(), "xA\nB\nCy");
    assert_eq!(c, Pos::new(2, 1));
}
#[test]
fn styles_and_atoms() {
    let mut d = doc(&["abc", "def"]);
    d.format(Pos::new(0, 1), Pos::new(1, 2), &|s| s.underline = true);
    assert!(d.all(Pos::new(0, 1), Pos::new(1, 2), &|s| s.underline));
    assert!(!d.all(Pos::new(0, 0), Pos::new(1, 2), &|s| s.underline));
    let c = d.insert_block(Pos::new(0, 1), Block::Table(Table::new(2, 3)));
    assert!(matches!(d.blocks[1], Block::Table(_)));
    assert_eq!(c, Pos::new(2, 0));
    assert_eq!(d.join_back(Pid::top(2)), Join::Atom(1));
    let cell = Pid { block: 1, cell: Some((1, 2)) };
    d.insert_text(Pos { p: cell, off: 0 }, "hi", &Style::default());
    assert_eq!(d.para(cell).unwrap().text(), "hi");
    assert_eq!(d.find_all("HI", false).len(), 1);
    let c = d.remove_block(1);
    assert!(d.blocks.iter().all(|b| matches!(b, Block::Para(_))));
    assert!(d.para(c.p).is_some());
    d.blocks.push(Block::Rule);
    d.normalize();
    assert!(matches!(d.blocks.last(), Some(Block::Para(_))));
    let j = serde_json::to_string(&d).unwrap();
    let back: Doc = serde_json::from_str(&j).unwrap();
    assert_eq!(back, d);
    assert_eq!(b64::decode(&b64::encode(b"any carnal pleasure.")), b"any carnal pleasure.");
}
