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
    n.run("new");
    n.run("new");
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
    n.run("new");
    n.doc.notes[0].text = "# Mira".into();
    n.sel = (0, 2, 6);
    n.run("link");
    assert_eq!(n.doc.notes[0].text, "# [Mira](https://)");
    n.run("new");
    n.doc.notes[1].text = "plain".into();
    n.run("heading");
    assert_eq!(n.doc.notes[1].text, "# plain");
}
#[test]
fn the_preview_is_not_justified_in_a_column() {
    let k = crate::ui::markdown::Look { size: 14.0, ink: theme::TEXT, soft: theme::SEPARATOR, accent: theme::ACCENT, panel: theme::DOCK };
    let ctx = egui::Context::default();
    let out = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.columns(2, |c| crate::ui::markdown::show(&mut c[1], &md::parse("a short line"), &k));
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
