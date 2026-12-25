use super::console::is_continuation;
use super::*;

// Stopping a game makes Godot run its full shutdown, which prints leak reports plain Godot never shows; these are recognised and hidden. Every reader of the engine log goes through visible_log.
const KNOWN_MARKERS: [&str; 2] = ["resources still in use at exit", "leaked at exit"];
const LABEL: &str = "Known engine issue";
const LEVEL_PREFIXES: [&str; 2] = ["ERROR: ", "WARNING: "];

const DRIVER_NOISE: [&str; 4] = ["ALSA lib ", "MESA-LOADER: ", "libdecor-gtk", "Failed to load module \"canberra-gtk-module\""];

fn is_known_start(line: &str) -> bool {
    ((line.contains("ERROR") || line.contains("WARNING")) && KNOWN_MARKERS.iter().any(|marker| line.contains(marker)))
        || DRIVER_NOISE.iter().any(|start| line.trim_start().starts_with(start))
}

pub(super) fn hidden_count(lines: &[String]) -> usize {
    split_groups(lines).iter().filter(|group| group.0).count()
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
    pub(super) fn hidden_messages(&self) -> usize {
        if self.xf.x.ep.prefs.show_known_godot_messages {
            return 0;
        }
        thread_local! {
            static COUNTED: std::cell::Cell<Option<(usize, u64, usize)>> = const { std::cell::Cell::new(None) };
        }
        self.host
            .as_ref()
            .and_then(|host| {
                host.log.lock().ok().map(|log| {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    log.last().hash(&mut h);
                    let (len, last) = (log.len(), h.finish());
                    if let Some((l, hh, n)) = COUNTED.with(|c| c.get()) {
                        if l == len && hh == last {
                            return n;
                        }
                    }
                    let n = hidden_count(&log);
                    COUNTED.with(|c| c.set(Some((len, last, n))));
                    n
                })
            })
            .unwrap_or(0)
    }

    pub(super) fn visible_log(&self) -> Vec<String> {
        let raw: Vec<String> = self.host.as_ref().and_then(|host| host.log.lock().ok().map(|log| log.clone())).unwrap_or_default();
        let lines: Vec<String> = visible(raw, self.xf.x.ep.prefs.show_known_godot_messages);
        match self.project() {
            Some(root) => lines.into_iter().map(|line| kn_locations(&line, &|res| ember_source_of(&root, res))).collect(),
            None => lines,
        }
    }
}

pub(super) fn kn_locations(line: &str, lookup: &dyn Fn(&str) -> Option<(String, Vec<u32>)>) -> String {
    if !line.contains(".gd:") {
        return line.to_string();
    }
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r#"(res://[^\s:()\[\]"']+\.gd):(\d+)"#).expect("pattern"));
    re.replace_all(line, |caps: &regex::Captures| {
        let (res, num) = (&caps[1], caps[2].parse::<usize>().unwrap_or(1).max(1));
        match lookup(res) {
            Some((kn, map)) => format!("{kn}:{}", map.get(num - 1).map(|l| *l as usize + 1).unwrap_or(num)),
            None => caps[0].to_string(),
        }
    })
    .into_owned()
}

fn ember_source_of(root: &Path, res: &str) -> Option<(String, Vec<u32>)> {
    type Seen = std::collections::HashMap<PathBuf, (Option<std::time::SystemTime>, Option<(String, Vec<u32>)>)>;
    thread_local! { static SEEN: std::cell::RefCell<Seen> = std::cell::RefCell::new(Seen::new()); }
    let gd: PathBuf = root.join(res.trim_start_matches("res://"));
    let stamp = std::fs::metadata(&gd).and_then(|m| m.modified()).ok();
    if let Some(hit) = SEEN.with(|s| s.borrow().get(&gd).filter(|(t, _)| *t == stamp).map(|(_, v)| v.clone())) {
        return hit;
    }
    let found = (|| {
        let text: String = std::fs::read_to_string(&gd).ok()?;
        let name: &str = text.lines().rev().find_map(|l| l.trim().strip_prefix("# kiln-generated-from:"))?.trim();
        let kn: PathBuf = gd.parent()?.join(name);
        let src: String = std::fs::read_to_string(&kn).ok()?;
        let (made, map) = crate::gdscript::compile(&src, crate::gdscript::detect(&src)).ok()?;
        let on_disk: &str = text.trim_end().rsplit_once('\n').map(|(body, _)| body).unwrap_or("");
        if made.trim_end() != on_disk.trim_end() {
            return None;
        }
        let res_dir: &str = res.rsplit_once('/').map(|(d, _)| d).unwrap_or("res:/");
        Some((format!("{res_dir}/{name}"), map))
    })();
    SEEN.with(|s| s.borrow_mut().insert(gd, (stamp, found.clone())));
    found
}

#[cfg(test)]
#[path = "../../../../../../tests/unit/modules/forge/tabs/forge/script/known_messages/tests.rs"]
mod tests;
