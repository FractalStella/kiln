use super::console::is_continuation;
use super::*;

const KNOWN_MARKERS: [&str; 2] = ["resources still in use at exit", "leaked at exit"];
const LABEL: &str = "Known Godot issue";
const LEVEL_PREFIXES: [&str; 2] = ["ERROR: ", "WARNING: "];
const LOG_VIEW_LIMIT: usize = 600;

fn is_known_start(line: &str) -> bool {
    (line.contains("ERROR") || line.contains("WARNING")) && KNOWN_MARKERS.iter().any(|marker| line.contains(marker))
}

fn split_groups(lines: &[String]) -> Vec<(bool, Vec<String>)> {
    let mut groups: Vec<(bool, Vec<String>)> = Vec::new();
    for line in lines {
        if is_known_start(line) {
            groups.push((true, vec![line.clone()]));
            continue;
        }
        if is_continuation(line) {
            if let Some((true, group)) = groups.last_mut() {
                group.push(line.clone());
                continue;
            }
        }
        groups.push((false, vec![line.clone()]));
    }
    groups
}

fn label_group(group: &[String]) -> String {
    let mut message: &str = group[0].trim();
    while let Some(rest) = LEVEL_PREFIXES.iter().find_map(|prefix| message.strip_prefix(prefix)) {
        message = rest.trim_start();
    }
    let details: Vec<&str> = group[1..].iter().map(|line| line.trim()).collect();
    if details.is_empty() { format!("{LABEL}: {message}") } else { format!("{LABEL}: {message} ({})", details.join("; ")) }
}

pub(super) fn visible(lines: Vec<String>, show_known: bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    for (known, group) in split_groups(&lines) {
        if !known {
            out.extend(group);
        } else if show_known {
            out.push(label_group(&group));
        }
    }
    out
}

impl Engine {
    pub(super) fn visible_log(&self) -> Vec<String> {
        let raw: Vec<String> = self.host.as_ref().and_then(|host| host.log.lock().ok().map(|log| log.clone())).unwrap_or_default();
        let lines: Vec<String> = visible(raw, self.xf.x.ep.prefs.show_known_godot_messages);
        let skip: usize = lines.len().saturating_sub(LOG_VIEW_LIMIT);
        lines.into_iter().skip(skip).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    const LEAK_LINE: &str = "ERROR: 2 resources still in use at exit (run with --verbose for details).";
    const LEAK_LOCATION: &str = "   at: clear (core/io/resource.cpp:822)";

    #[test]
    fn the_resource_report_and_its_location_are_hidden_by_default() {
        let log: Vec<String> = lines(&["Godot Engine v4.7", "hello", LEAK_LINE, LEAK_LOCATION, "PulseAudio: context terminated"]);
        assert_eq!(visible(log, false), lines(&["Godot Engine v4.7", "hello", "PulseAudio: context terminated"]));
    }

    #[test]
    fn shown_messages_become_one_labelled_line_that_does_not_read_as_an_error() {
        let shown: Vec<String> = visible(lines(&["before", LEAK_LINE, LEAK_LOCATION, "after"]), true);
        assert_eq!(shown.len(), 3);
        assert_eq!(shown[1], "Known Godot issue: 2 resources still in use at exit (run with --verbose for details). (at: clear (core/io/resource.cpp:822))");
        assert!(!shown[1].contains("ERROR") && !shown[1].contains("WARNING"));
        assert_eq!((shown[0].as_str(), shown[2].as_str()), ("before", "after"));
    }

    #[test]
    fn the_other_exit_reports_are_known_too() {
        let object_leak: &str = "WARNING: 3 ObjectDB instances were leaked at exit (run with `--verbose` for details).";
        let rid_leak: &str = "ERROR: ERROR: 1 RID allocations of type 'N17RendererRD7TextureE' were leaked at exit.";
        assert!(visible(lines(&[object_leak, rid_leak]), false).is_empty());
        let shown: Vec<String> = visible(lines(&[object_leak, rid_leak]), true);
        assert!(shown.iter().all(|line| line.starts_with("Known Godot issue: ") && !line.contains("ERROR") && !line.contains("WARNING")), "{shown:?}");
    }

    #[test]
    fn real_errors_and_lookalike_prints_are_never_hidden() {
        let log: Vec<String> = lines(&["SCRIPT ERROR: Parse Error at res://a.gd:3 - oops", "   at: _ready (res://a.gd:3)", "ERROR: Condition \"x\" is true.", "my game leaked at exit of the level", "WARNING: something else"]);
        assert_eq!(visible(log.clone(), false), log);
    }

    #[test]
    fn location_lines_belong_to_the_message_before_them() {
        let log: Vec<String> = lines(&["ERROR: boom", "   at: f (res://a.gd:1)", LEAK_LINE, LEAK_LOCATION, "   at: g (res://b.gd:2)", "next line"]);
        assert_eq!(visible(log, false), lines(&["ERROR: boom", "   at: f (res://a.gd:1)", "next line"]));
    }

    #[test]
    fn repeated_known_messages_each_stay_one_line() {
        let shown: Vec<String> = visible(lines(&[LEAK_LINE, LEAK_LOCATION, LEAK_LINE, LEAK_LOCATION]), true);
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[0], shown[1]);
    }

    #[test]
    fn an_empty_or_ordinary_log_is_unchanged_either_way() {
        assert!(visible(Vec::new(), false).is_empty() && visible(Vec::new(), true).is_empty());
        let log: Vec<String> = lines(&["a", "b"]);
        assert_eq!(visible(log.clone(), true), log);
    }
}
