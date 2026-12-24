//! One piece per job (docs/architecture.md, "Shared pieces"): counts, per file, what the shared pieces replace. A count
//! may only go down, and a file not in `pieces_baseline.txt` starts at zero. After removing or moving some, run
//! `tools/pieces.sh lower` to write the new counts; it refuses when a job's total went up. That script builds this file
//! on its own, so it uses only the standard library.
use std::collections::BTreeMap;
use std::path::Path;

struct Rule {
    job: &'static str,
    /// What the job looks like when a file does it by itself.
    marks: &'static [&'static str],
    /// The files that hold the shared piece; everything else counts.
    home: &'static [&'static str],
    instead: &'static str,
}

const MENU_ROW: &str = "menu-row";
/// What opens a menu; its contents are between the brackets that follow, `.show(..)` and `.ui(..)` included.
const MENUS: &[&str] = &[
    "menu::of(",
    "menu::right_click(",
    "menu::right_click_under(",
    "menu::at_point(",
    "menu::sub(",
    "menu::more(",
    "menu::icon(",
    "menu::named(",
    "menu::field(",
    "menu_button(",
    "MenuButton::new(",
    "MenuButton::from_button(",
];
/// Controls that a menu draws as rows.
const NOT_ROWS: &[&str] = &[
    "btn(",
    "btn_any(",
    "btn_if(",
    "btn_icon(",
    "theme::small(",
    "quiet_button(",
    "icon_text_button(",
    "Button::new(",
    "Button::selectable(",
    "selectable_label(",
    "selectable_value(",
    "checkbox(",
    "Checkbox::new(",
    "radio(",
    "forge_ui::toggle(",
    "kit::switch(",
];
/// Where several controls share a line, or a drop-down holds its own list: buttons are right there.
const NOT_A_COLUMN: &[&str] = &["horizontal(", "horizontal_wrapped(", "with_layout(", "columns(", "Grid::new(", "ComboBox::", "add_sized("];

/// Jobs no file does by itself any more: no allowance, whatever `pieces_baseline.txt` says.
const NEVER: &[&str] =
    &["stock-window", "colour-picker", "tab", "second-menu", "menu-row", "folding-group", "search-field", "progress", "toast"];

const RULES: &[Rule] = &[
    Rule { job: "second-menu", marks: &["\"☰\""], home: &[], instead: "Tab::menus: a module's menu is in Kiln's one ☰" },
    Rule {
        job: "window",
        marks: &["Window::new(", "Modal::new("],
        home: &["src/ui/dialog.rs", "src/ui/window.rs", "src/ui/help.rs", "src/ui/dock/"],
        instead: "ui::dialog, or a dock panel",
    },
    Rule {
        job: "stock-window",
        marks: &["egui::Window::new(", "egui::Modal::new("],
        home: &["src/ui/window.rs"],
        instead: "ui::dialog, or ui::window",
    },
    Rule { job: "floating-area", marks: &["Area::new("], home: &["src/ui/"], instead: "ui::dock::popout" },
    Rule {
        job: "side-panel",
        marks: &["Panel::left(", "Panel::right(", "Panel::top(", "Panel::bottom("],
        home: &["src/ui/dock.rs", "src/ui/dock/", "src/ui/theme/bars.rs"],
        instead: "ui::dock::host for panels, theme::bars for bars",
    },
    Rule { job: "movable-dock", marks: &["movable::"], home: &["src/ui/dock.rs", "src/ui/dock/"], instead: "ui::dock::host" },
    Rule {
        job: "menu",
        // Not `Popup::is_any_open` and its like: those only ask.
        marks: &["context_menu(", "Popup::menu(", "Popup::from_", "Popup::new("],
        home: &["src/ui/menu.rs", "src/ui/dock/", "src/ui/theme/"],
        instead: "ui::menu",
    },
    // Counted by `menu_rows`, not by marks: only inside a menu is a plain button wrong.
    Rule { job: MENU_ROW, marks: &[], home: &["src/ui/theme/"], instead: "ui::menu::item, check, choice, value or sub" },
    Rule {
        job: "colour-picker",
        marks: &["color_edit_button", "color_picker::"],
        home: &["src/ui/colour.rs", "src/ui/colour/"],
        instead: "ui::colour",
    },
    Rule {
        job: "folding-group",
        marks: &["CollapsingHeader::", "collapsing("],
        home: &["src/ui/theme/"],
        instead: "kit::Fold, or theme::section",
    },
    Rule {
        job: "search-field",
        marks: &["hint_text(\"Search", "hint_text(\"Find", "hint_text(\"Filter"],
        home: &["src/ui/theme/"],
        instead: "kit::TextEdit::search",
    },
    Rule { job: "tooltip-card", marks: &["on_hover_ui("], home: &["src/ui/tip.rs", "src/ui/theme/"], instead: "ui::tip" },
    Rule {
        job: "progress",
        marks: &["ProgressBar::new("],
        home: &["src/ui/theme/"],
        instead: "theme::look::progress, or theme::loading_state",
    },
    Rule {
        job: "state-fill",
        marks: &["theme::SELECTED)", "theme::SELECTED }", "theme::HOVER", "ACCENT_FILL", "selection.bg_fill"],
        home: &["src/ui/theme/"],
        instead: "theme::look (row, tile, choice, control), or theme::primary_button for the main action",
    },
    Rule {
        job: "tab",
        marks: &["TAB_UNDERLINE", "tab_chip", "tab_bar("],
        home: &["src/ui/tabs.rs", "src/ui/dock/host.rs", "src/ui/theme/"],
        instead: "ui::tabs",
    },
    Rule { job: "toast", marks: &["fn toast("], home: &[], instead: "modules::notify" },
    Rule {
        job: "key",
        marks: &["key_pressed(", "consume_key(", "consume_shortcut("],
        home: &["src/ui/keymap.rs", "src/ui/actions.rs", "src/ui/key_list.rs", "src/ui/dialog"],
        instead: "ui::key_list, or theme::esc_pressed and its neighbours",
    },
    Rule { job: "old-help", marks: &["fn help(&self)", "fn commands(&self)"], home: &["src/modules/mod.rs"], instead: "ui::key_list" },
    Rule { job: "forge-ui", marks: &["forge_ui::"], home: &[], instead: "the kit (docs/architecture.md, Shared pieces)" },
];

/// Times `mark` stands in the code of `text` as a whole word (`Window::new(` is not in `ShortcutsWindow::new(`).
fn hits(text: &str, mark: &str) -> usize {
    text.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .map(|l| l.match_indices(mark).filter(|(i, _)| !l[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_')).count())
        .sum()
}

/// The end of the bracket opened at `open`, past strings, characters and line comments.
fn closing(text: &[u8], open: usize) -> usize {
    let (mut depth, mut i) = (0usize, open);
    while i < text.len() {
        match text[i] {
            b'"' => {
                i += 1;
                while i < text.len() && text[i] != b'"' {
                    i += if text[i] == b'\\' { 2 } else { 1 };
                }
            }
            b'\'' if text.get(i + 1) == Some(&b'\\') => i += 3,
            b'\'' if text.get(i + 2) == Some(&b'\'') => i += 2,
            b'/' if text.get(i + 1) == Some(&b'/') => {
                while i < text.len() && text[i] != b'\n' {
                    i += 1;
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    text.len()
}

/// The stretch from each of `marks` to the end of its call and of the calls chained to it (`.stays_open().show(..)`).
fn calls(text: &str, marks: &[&str]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for mark in marks {
        for (at, _) in text.match_indices(mark) {
            let whole = !text[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
            let Some(open) = text[at..].find('(').filter(|_| whole).map(|i| at + i) else { continue };
            let mut end = closing(text.as_bytes(), open);
            while let Some(rest) = text.get(end + 1..) {
                let next = rest.trim_start();
                let name = next.strip_prefix('.').map_or(0, |n| n.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(0));
                if name == 0 || next.as_bytes().get(name + 1) != Some(&b'(') {
                    break;
                }
                end = closing(text.as_bytes(), end + 1 + (rest.len() - next.len()) + name + 1);
            }
            out.push((at, end));
        }
    }
    out
}

/// Buttons, check boxes and the like that stand as rows of a menu.
fn menu_rows(text: &str) -> usize {
    let (menus, lines) = (calls(text, MENUS), calls(text, NOT_A_COLUMN));
    let inside = |at: usize, (from, to): &(usize, usize)| *from < at && at < *to;
    calls(text, NOT_ROWS)
        .iter()
        .filter(|(at, _)| {
            // The button a menu hangs from is in its own first brackets, not in its contents.
            let own = |m: &&(usize, usize)| {
                text[m.0..].starts_with("MenuButton::") && closing(text.as_bytes(), m.0 + text[m.0..].find('(').unwrap()) > *at
            };
            menus.iter().filter(|m| inside(*at, m) && !own(m)).any(|m| !lines.iter().any(|l| inside(*at, l) && inside(l.0, m)))
        })
        .count()
}

fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

type Counts = BTreeMap<(String, String), usize>;

fn count(root: &Path) -> Counts {
    let mut files = Vec::new();
    walk(&root.join("src"), &mut files);
    let mut all = Counts::new();
    for f in files {
        let name = f.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(&f).unwrap();
        for r in RULES.iter().filter(|r| !r.home.iter().any(|h| name.starts_with(h))) {
            let n: usize = if r.job == MENU_ROW { menu_rows(&text) } else { r.marks.iter().map(|m| hits(&text, m)).sum() };
            if n > 0 {
                all.insert((r.job.to_string(), name.clone()), n);
            }
        }
    }
    all
}

fn read(text: &str) -> Counts {
    text.lines()
        .map(|l| {
            let mut w = l.split_whitespace();
            let mut next = || w.next().unwrap_or_else(|| panic!("pieces_baseline.txt: bad line {l:?}")).to_string();
            ((next(), next()), next().parse().unwrap())
        })
        .collect()
}

/// How many of `job` the file `name` may do by itself.
fn may(allowed: &Counts, job: &str, name: &str) -> usize {
    if NEVER.contains(&job) { 0 } else { allowed.get(&(job.to_string(), name.to_string())).copied().unwrap_or(0) }
}

fn total(counts: &Counts, job: &str) -> usize {
    counts.iter().filter(|((j, _), _)| j == job).map(|(_, n)| n).sum()
}

#[test]
fn rivals_of_the_shared_pieces_only_go_down() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let file = root.join("tests/unit/ui/pieces_baseline.txt");
    let (now, allowed) = (count(root), read(&std::fs::read_to_string(&file).unwrap()));
    if std::env::var_os("KILN_LOWER_BASELINE").is_some() {
        for r in RULES {
            let (n, max) = (total(&now, r.job), total(&allowed, r.job));
            // A rule just added has no lines yet: its first counts are written as they are.
            let new = !allowed.keys().any(|(job, _)| job == r.job) && !NEVER.contains(&r.job);
            assert!(!NEVER.contains(&r.job) || n == 0, "{}: none is allowed. Use {}.", r.job, r.instead);
            assert!(new || n <= max, "{}: {n} in all, the baseline allows {max}. Use {}.", r.job, r.instead);
        }
        // A job that is down to nothing keeps a line, so it cannot start again as a new rule.
        let done = RULES.iter().filter(|r| total(&now, r.job) == 0).map(|r| format!("{} - 0\n", r.job));
        let lines: String = now.iter().map(|((job, name), n)| format!("{job} {name} {n}\n")).chain(done).collect();
        std::fs::write(&file, lines).unwrap();
        return;
    }
    let mut wrong = Vec::new();
    for ((job, name), n) in &now {
        let max = may(&allowed, job, name);
        if *n > max {
            let instead = RULES.iter().find(|r| r.job == job).map_or("", |r| r.instead);
            wrong.push(format!("{name}: {n} of its own \"{job}\" (allowed {max}): use {instead}"));
        }
    }
    assert!(wrong.is_empty(), "Kiln already has a piece for this (docs/architecture.md, Shared pieces):\n{}", wrong.join("\n"));
}

#[test]
fn the_counter_sees_whole_words_only() {
    assert_eq!(hits("egui::Window::new(\"A\"); Window::new(\"B\");", "Window::new("), 2);
    assert_eq!(hits("ShortcutsWindow::new(tab)", "Window::new("), 0);
    assert_eq!(hits("  // Window::new( is gone", "Window::new("), 0);
}

#[test]
fn a_job_that_is_done_has_no_allowance() {
    let allowed = read("stock-window src/a.rs 2\nwindow src/a.rs 2");
    assert_eq!(may(&allowed, "stock-window", "src/a.rs"), 0);
    assert_eq!(may(&allowed, "window", "src/a.rs"), 2);
    assert!(NEVER.iter().all(|job| RULES.iter().any(|r| r.job == *job)), "NEVER names a job with no rule");
}

#[test]
fn a_plain_button_counts_only_as_a_row_of_a_menu() {
    assert_eq!(menu_rows(r#"theme::btn(ui, "Save"); menu::more(ui, "More", |ui| { menu::item(ui, "", "Save (all)"); });"#), 0);
    assert_eq!(menu_rows(r#"menu::more(ui, "More", |ui| { theme::btn(ui, "Save :)"); });"#), 1);
    assert_eq!(menu_rows(r#"menu::of(&r).stays_open().show(|ui| { theme::btn(ui, "Save"); }); theme::btn(ui, "Open");"#), 1);
    assert_eq!(menu_rows(r#"menu::more(ui, "", |ui| ui.horizontal(|ui| { theme::btn(ui, "Save"); }));"#), 0);
    assert_eq!(menu_rows(r#"MenuButton::from_button(Button::new("View")).ui(ui, |ui| ());"#), 0);
}
