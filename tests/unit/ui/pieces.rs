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

const RULES: &[Rule] = &[
    Rule {
        job: "window",
        marks: &["Window::new(", "Modal::new("],
        home: &["src/ui/dialog.rs", "src/ui/dock/", "src/ui/theme/chrome.rs"],
        instead: "ui::dialog (today theme::dialog_window), or a dock panel",
    },
    Rule { job: "floating-area", marks: &["Area::new("], home: &["src/ui/"], instead: "ui::dock::popout (today dock::drop_panel)" },
    Rule {
        job: "side-panel",
        marks: &["Panel::left(", "Panel::right(", "Panel::top(", "Panel::bottom("],
        home: &["src/ui/dock.rs", "src/ui/dock/", "src/ui/theme/bars.rs"],
        instead: "ui::dock::host for panels, theme::bars for bars",
    },
    Rule { job: "movable-dock", marks: &["movable::"], home: &["src/ui/dock.rs", "src/ui/dock/"], instead: "ui::dock::host" },
    Rule {
        job: "menu",
        marks: &["context_menu(", "Popup::"],
        home: &["src/ui/menu.rs", "src/ui/dock/", "src/ui/theme/"],
        instead: "ui::menu",
    },
    Rule {
        job: "colour-picker",
        marks: &["color_edit_button", "color_picker::"],
        home: &["src/ui/colour/", "src/ui/theme/kit.rs"],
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
    Rule { job: "tab", marks: &["TAB_UNDERLINE", "tab_chip", "tab_bar("], home: &["src/ui/tabs.rs", "src/ui/theme/"], instead: "ui::tabs" },
    Rule { job: "toast", marks: &["fn toast("], home: &[], instead: "modules::notify" },
    Rule {
        job: "key",
        marks: &["key_pressed(", "consume_key(", "consume_shortcut("],
        home: &["src/ui/keymap.rs", "src/ui/actions.rs", "src/ui/shortcuts_window.rs"],
        instead: "Tab::actions, or theme::esc_pressed and its neighbours",
    },
    Rule { job: "old-help", marks: &["fn help(&self)", "fn commands(&self)"], home: &["src/modules/mod.rs"], instead: "Tab::actions" },
    Rule { job: "forge-ui", marks: &["forge_ui::"], home: &[], instead: "the kit (docs/architecture.md, Shared pieces)" },
];

/// Times `mark` stands in the code of `text` as a whole word (`Window::new(` is not in `ShortcutsWindow::new(`).
fn hits(text: &str, mark: &str) -> usize {
    text.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .map(|l| l.match_indices(mark).filter(|(i, _)| !l[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_')).count())
        .sum()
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
            let n: usize = r.marks.iter().map(|m| hits(&text, m)).sum();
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
            let new = !allowed.keys().any(|(job, _)| job == r.job);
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
        let max = allowed.get(&(job.clone(), name.clone())).copied().unwrap_or(0);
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
