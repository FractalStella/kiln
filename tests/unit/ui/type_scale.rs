const STEPS: [f32; 6] = [11.0, 12.0, 13.0, 16.0, 22.0, 28.0];

fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn written_text_sizes_stay_on_the_type_scale() {
    let mut files = Vec::new();
    walk(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &mut files);
    assert!(files.len() > 100);
    let mut off = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for opener in [".size(", "FontId::new(", "FontId::proportional(", "FontId::monospace("] {
            for (at, _) in text.match_indices(opener) {
                let rest = text[at + opener.len()..].trim_start();
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                let after = rest[digits.len()..].trim_start();
                if !digits.contains('.') || !(after.starts_with(',') || after.starts_with(')')) {
                    continue;
                }
                let Ok(size) = digits.parse::<f32>() else { continue };
                if size > 1.0 && size <= 30.0 && !STEPS.contains(&size) {
                    off.push(format!("{}: {opener}{digits}", file.display()));
                }
            }
        }
    }
    assert!(off.is_empty(), "{} sizes off the scale:\n{}", off.len(), off.join("\n"));
}
