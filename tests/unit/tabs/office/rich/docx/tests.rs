    use super::*;
    #[test] fn docx_round_trip() {
        let mut d = Doc { title: "T".into(), header: "Head".into(), page_numbers: true, blocks: vec![], ..Doc::default() };
        d.blocks.push(Block::Para(Para::new(Kind::H1, "Chapter")));
        let mut p = Para::new(Kind::Body, "plain "); p.runs.push(Run::new("bold & <x>", Style { bold: true, color: Some([200, 10, 10]), ..Default::default() })); p.align = Align::Center; d.blocks.push(Block::Para(p));
        let mut l = Para::new(Kind::Body, "item"); l.list = Some(ListKind::Number); l.level = 1; d.blocks.push(Block::Para(l));
        let mut t = Table::new(2, 2); t.rows[1][1] = Para::new(Kind::Body, "cell"); d.blocks.push(Block::Table(t));
        let back = read(&write(&d)).unwrap();
        let paras: Vec<&Para> = back.blocks.iter().filter_map(|b| if let Block::Para(p) = b { Some(p) } else { None }).collect();
        assert_eq!(paras[0].kind, Kind::H1); assert_eq!(paras[0].text(), "Chapter");
        assert_eq!(paras[1].text(), "plain bold & <x>"); assert!(paras[1].runs[1].style.bold); assert_eq!(paras[1].runs[1].style.color, Some([200, 10, 10])); assert_eq!(paras[1].align, Align::Center);
        assert_eq!(paras[2].list, Some(ListKind::Number)); assert_eq!(paras[2].level, 1);
        assert!(back.blocks.iter().any(|b| matches!(b, Block::Table(t) if t.rows[1][1].text() == "cell")));
        assert_eq!(back.header, "Head"); assert!(back.page_numbers);
    }
