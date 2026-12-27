use super::*;
#[test]
fn enter_carries_a_list_on() {
    let go = |t: &str| continue_list(t, t.chars().count()).map(|r| r.0);
    assert_eq!(go("- one\n").as_deref(), Some("- one\n- "));
    assert_eq!(go("  2. two\n").as_deref(), Some("  2. two\n  3. "));
    assert_eq!(go("- [x] done\n").as_deref(), Some("- [x] done\n- [ ] "));
    assert_eq!(go("- one\n- \n").as_deref(), Some("- one\n"));
    assert_eq!(go("plain\n"), None);
    assert_eq!(go("é- é\n"), None);
}
#[test]
fn links_tags_and_backlinks() {
    assert_eq!(links("see [[Town]] and [[ the inn ]], again [[town]] [[]] [[open"), vec!["Town", "the inn"]);
    assert_eq!(tags("# Heading\n#lore and #Quest-1, not #123 or a#b (#lore)"), vec!["lore", "quest-1"]);
    let mut n = Notes::fresh();
    n.apply("new");
    n.apply("new");
    assert_eq!(n.doc.notes[1].title, "New note 2");
    n.doc.notes[0].text = "go to [[Town]] #lore".into();
    n.cur = 0;
    n.open("town");
    assert_eq!((n.doc.notes.len(), n.cur), (3, 2));
    assert_eq!(n.backlinks(2), vec![0]);
    n.open("TOWN");
    assert_eq!(n.doc.notes.len(), 3);
    n.tag = Some("lore".into());
    assert_eq!(n.shown(), vec![0]);
    n.tag = None;
    n.search = "town".into();
    assert_eq!(n.shown().len(), 2);
}
#[test]
fn heading_cycles_the_line_and_never_adds_a_second_marker() {
    let h = |t: &str, at: usize| format_at(t, (at, at), "heading");
    assert_eq!(h("", 0), ("# ".into(), (2, 2)));
    assert_eq!(h("Mira", 4), ("# Mira".into(), (6, 6)));
    assert_eq!(h("# Mira", 6), ("## Mira".into(), (7, 7)));
    // A caret at the line's start lands after the marker, as on an empty line.
    assert_eq!(h("## Mira", 0), ("### Mira".into(), (4, 4)));
    assert_eq!(h("### Mira", 8), ("Mira".into(), (4, 4)));
    assert_eq!(h("#### Mira", 9).0, "Mira");
    assert_eq!(h("one\n\ntwo", 4).0, "one\n# \ntwo");
    assert_eq!(h("#lore", 0).0, "# #lore");
}
#[test]
fn url_wraps_the_selection_or_goes_to_the_caret_with_the_address_selected() {
    let url = |t: &str, a: usize, b: usize| format_at(t, (a, b), "link");
    assert_eq!(url("", 0, 0), ("[text](https://)".into(), (7, 15)));
    assert_eq!(url("see é", 4, 4), ("see [text](https://)é".into(), (11, 19)));
    assert_eq!(url("# Mira", 2, 6), ("# [Mira](https://)".into(), (9, 17)));
}
#[test]
fn a_format_button_uses_only_the_open_notes_selection() {
    let mut n = Notes::fresh();
    n.apply("new");
    n.doc.notes[0].text = "# Mira".into();
    n.sel = (n.doc.notes[0].id, 2, 6);
    n.apply("link");
    assert_eq!(n.doc.notes[0].text, "# [Mira](https://)");
    n.apply("new");
    n.doc.notes[1].text = "plain".into();
    n.apply("heading");
    assert_eq!(n.doc.notes[1].text, "# plain");
}
const LOOK: crate::ui::markdown::Look =
    crate::ui::markdown::Look { size: 14.0, ink: theme::TEXT, soft: theme::SEPARATOR, accent: theme::ACCENT, panel: theme::DOCK };

/// The texts of a drawn note with where each one stands.
fn preview(text: &str) -> Vec<(String, egui::Rect)> {
    let ctx = egui::Context::default();
    let out = ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::ui::markdown::show_rich(ui, &md::parse(text), &LOOK, &mut |_| None);
    });
    let words = out.shapes.iter().filter_map(|s| match &s.shape {
        egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
        _ => None,
    });
    words.collect()
}

#[test]
fn a_link_stands_on_the_line_of_its_text() {
    for text in ["see [[Town]] now", "- see [[Town]] now"] {
        let words = preview(text);
        let top = |w: &str| words.iter().find(|(t, _)| t.trim() == w).unwrap_or_else(|| panic!("no {w} in {words:?}")).1.top();
        assert!((top("Town") - top("see")).abs() < 0.6 && (top("Town") - top("now")).abs() < 0.6, "{text}: {words:?}");
    }
}

#[test]
fn what_follows_a_list_stands_clear_of_it() {
    let words = preview("- one\n- two\n\nafter");
    let rect = |w: &str| words.iter().find(|(t, _)| t == w).unwrap_or_else(|| panic!("no {w} in {words:?}")).1;
    let within = rect("two").top() - rect("one").bottom();
    assert!(rect("after").top() - rect("two").bottom() > within + 2.0, "{words:?}");
}

#[test]
fn ctrl_n_adds_a_note() {
    let n = Notes::fresh();
    assert!(n.claims_new_key(), "the shell leaves the keys to Notes");
    assert_eq!(actions::NEW.keys, Some(egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::N)));
}

#[test]
fn the_preview_is_not_justified_in_a_column() {
    let ctx = egui::Context::default();
    let out = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.columns(2, |c| crate::ui::markdown::show(&mut c[1], &md::parse("a short line"), &LOOK));
    });
    let justified: Vec<bool> = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.job.justify),
            _ => None,
        })
        .collect();
    assert_eq!(justified, vec![false]);
}

#[test]
fn a_search_result_is_cut_between_words_without_marks() {
    let text = "# Chapter\n1. The storm closes the ferry\n2. [[Mira]] and **Theo** stuck at the [bar](https://x.y) until the morning comes round again";
    let (line, at) = snippet(text, "mira").unwrap();
    assert_eq!(&line[at.clone()], "Mira");
    assert!(!line.contains("[[") && !line.contains("**") && !line.contains("https"), "{line}");
    assert!(line.starts_with('\u{2026}') && line.ends_with('\u{2026}'), "{line}");
    let words = plain(text);
    for w in line.trim_matches('\u{2026}').split(' ') {
        assert!(words.split(' ').any(|x| x == w), "{w} is cut");
    }
    assert_eq!(snippet("- [ ] Été done", "été").unwrap(), ("Été done".into(), 0..5));
    // Only in a link's address: the list still shows the note, with no line under it.
    assert_eq!(snippet("[bar](https://ferry)", "ferry"), None);
}
#[test]
fn bold_and_italic_go_around_the_selection() {
    assert_eq!(format_at("a word", (2, 6), "bold"), ("a **word**".into(), (4, 8)));
    assert_eq!(format_at("", (0, 0), "italic"), ("*italic*".into(), (1, 7)));
}
#[test]
fn the_source_keeps_every_character() {
    let text = "see [[Town]] é [[ inn ]] [[open";
    assert_eq!(source_job(text, theme::INFO).text, text);
}
#[test]
fn a_new_note_goes_where_it_was_asked_for_and_asks_for_its_name() {
    let mut n = Notes::fresh();
    n.new_in = Some("World".into());
    n.apply("new");
    assert_eq!((n.doc.notes[0].folder.as_str(), n.naming), ("World", true));
    n.apply("new");
    assert_eq!(n.doc.notes[1].folder, "World", "beside the open note");
    n.apply("delete");
    assert!(!n.naming);
    n.add_folder("  world ");
    assert!(n.doc.folders.is_empty());
    n.add_folder(" Story ");
    assert_eq!(n.doc.folders, ["Story"]);
}

#[test]
fn the_block_buttons_work_on_whole_lines() {
    let at = |t: &str, a: usize, b: usize, what: &str| block_at(t, (a, b), what);
    assert_eq!(at("one\ntwo", 1, 1, "quote"), ("> one\ntwo".into(), (3, 3)));
    assert_eq!(at("> one\n> two", 0, 11, "quote").0, "one\ntwo");
    assert_eq!(at("", 0, 0, "code"), ("```\ncode\n```".into(), (4, 8)));
    assert_eq!(at("a\nlet x\nb", 4, 4, "code").0, "a\n```\nlet x\n```\nb");
    let (text, (from, to)) = at("words", 5, 5, "table");
    assert_eq!(text.chars().skip(from).take(to - from).collect::<String>(), "Column");
    assert!(matches!(md::parse(&text).as_slice(), [md::Block::Para(_), md::Block::Table(rows)] if rows.len() == 2));
}

#[test]
fn a_picture_goes_under_the_caret_line_and_stays_with_the_file() {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::new(2, 2).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let mut n = Notes::fresh();
    n.apply("new");
    n.doc.notes[0].text = "one\ntwo".into();
    n.sel = (n.doc.notes[0].id, 1, 1);
    assert!(n.add_picture(png.into_inner(), "lamp"));
    assert_eq!(n.doc.notes[0].text, "one\n![lamp](img:1)\ntwo");
}

#[test]
fn a_new_name_takes_the_links_with_it_and_added_files_never_replace_a_note() {
    assert_eq!(retarget("see [[été]] and [[Other]]", "Été", "Summer").as_deref(), Some("see [[Summer]] and [[Other]]"));
    let mut n = Notes::fresh();
    n.take_note("README", "a", "one".into());
    n.take_note("README", "b", "two".into());
    n.take_note("README", "a", "three".into());
    n.take_note("README", "a", "one".into());
    let names: Vec<_> = n.doc.notes.iter().map(|n| (n.folder.as_str(), n.title.as_str())).collect();
    assert_eq!(names, vec![("a", "README"), ("b", "README"), ("a", "README 2")]);
    n.doc.notes[1].folder = "../x".into();
    let paths: Vec<_> = files::plan(&n.doc.notes, &n.imgs).into_iter().map(|f| f.0).collect();
    assert!(paths.iter().all(|p| p.components().all(|c| matches!(c, std::path::Component::Normal(_)))));
}

#[test]
fn a_new_name_leaves_code_alone_and_the_checkbox_button_knows_a_capital_x() {
    assert_eq!(retarget("[[A]] `[[A]]`\n```\n[[A]]\n```", "A", "B").as_deref(), Some("[[B]] `[[A]]`\n```\n[[A]]\n```"));
    assert_eq!(block_at("- [X] done", (0, 0), "task").0, "done");
}
