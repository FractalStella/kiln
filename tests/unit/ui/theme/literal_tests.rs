//! A ratchet on written layout sizes (docs/design.md, Spacing; critique part 5): a size comes from `theme::size`,
//! `SPACE_*` or a named constant, not a number typed in a layout call. The count per folder may only go down:
//! lower `literal_baseline.txt` when it does, and never raise it for a new panel.
use std::path::Path;

const CALLS: [&str; 7] = ["vec2(", "add_space(", "set_width(", "set_min_width(", "set_max_width(", "set_height(", "min_size("];

fn count(dir: &Path) -> usize {
    let mut n = 0;
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            n += count(&p);
        } else if p.extension().is_some_and(|x| x == "rs") {
            let text = std::fs::read_to_string(&p).unwrap_or_default();
            for call in CALLS {
                n += text.match_indices(call).filter(|(i, _)| text[i + call.len()..].starts_with(|c: char| c.is_ascii_digit())).count();
            }
        }
    }
    n
}

fn baseline(name: &str) -> usize {
    let text = include_str!("literal_baseline.txt");
    text.lines().find_map(|l| l.strip_prefix(name)?.trim().strip_prefix('=')?.trim().parse().ok()).unwrap_or(0)
}

#[test]
fn written_layout_sizes_only_go_down() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    // Paint first; other modules join the list when they move onto the dock frame.
    for (name, dir) in [("paint", "modules/paint")] {
        let now = count(&root.join(dir));
        let max = baseline(name);
        assert!(now <= max, "{name}: {now} written sizes, the baseline allows {max}. Use theme::size, SPACE_* or a named constant.");
    }
}
