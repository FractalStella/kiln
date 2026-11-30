    use super::*;
    #[test] fn old_markdown_documents_upgrade() {
        let old: Doc = serde_json::from_str(r##"{"title":"Old","header":"","footer":"","text":"# Head\n\nSome **bold** text\n\n- a\n- b","page_numbers":false}"##).unwrap();
        let d = upgrade(old);
        let paras: Vec<&Para> = d.blocks.iter().filter_map(|b| if let Block::Para(p) = b { Some(p) } else { None }).collect();
        assert_eq!(paras[0].kind, Kind::H1); assert!(paras.iter().any(|p| p.runs.iter().any(|r| r.style.bold && r.text == "bold"))); assert!(paras.iter().any(|p| p.list == Some(ListKind::Bullet)));
        assert!(d.text.is_empty());
    }
