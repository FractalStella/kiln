use anyhow::Context as _;
pub fn calls(line: &str, name: &str) -> bool {
    let trimmed = line.trim_start();
    if defines(line, name) || trimmed.starts_with('#') {
        return false;
    }
    let mut from = 0;
    while let Some(at) = line[from..].find(name) {
        let start = from + at;
        let end = start + name.len();
        let before_ok = line[..start].chars().last().is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        let after = line[end..].trim_start();
        if before_ok && (after.starts_with('(') || after.starts_with(".call(") || after.starts_with(".rpc(")) {
            return true;
        }
        from = end;
    }
    false
}

pub fn defines(line: &str, name: &str) -> bool {
    let trimmed = line.trim_start().trim_start_matches("static ").trim_start();
    let after_func = trimmed.strip_prefix("func ").map(str::trim_start);
    let csharp = trimmed
        .split('(')
        .next()
        .is_some_and(|head| head.split_whitespace().last() == Some(name) && head.split_whitespace().count() >= 2 && !head.contains('='));
    after_func.is_some_and(|rest| rest.strip_prefix(name).is_some_and(|r| r.trim_start().starts_with('('))) || csharp
}

pub fn extract_function(text: &str, from: usize, to: usize, name: &str) -> anyhow::Result<String> {
    if !name.chars().all(|c| c.is_alphanumeric() || c == '_') || name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(anyhow::anyhow!("Use a name made of letters, digits and _"));
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let (first, _) = super::text::line_col(text, from);
    let (mut last, last_col) = super::text::line_col(text, to);
    if last > first && last_col == 0 {
        last -= 1;
    }
    let (start, end) =
        crate::gdscript::ide::function_range(text, crate::gdscript::Style::Gd, first as u32).context("Select lines inside a function")?;
    let (start, end) = (start as usize, end as usize);
    if first <= start || last > end {
        return Err(anyhow::anyhow!("Select whole lines inside one function body"));
    }
    let picked: Vec<&str> = lines[first..=last].to_vec();
    let indent: String =
        picked.iter().find(|l| !l.trim().is_empty()).map(|l| l.chars().take_while(|c| c.is_whitespace()).collect()).unwrap_or_default();
    if picked.iter().any(|l| !l.trim().is_empty() && !l.starts_with(&indent)) {
        return Err(anyhow::anyhow!("The selection must not start inside a block it leaves"));
    }
    let word_in = |hay: &[&str], word: &str| {
        hay.iter().any(|l| {
            let code = l.split('#').next().unwrap_or("");
            code.match_indices(word).any(|(at, _)| {
                let before = code[..at].chars().last();
                let after = code[at + word.len()..].chars().next();
                before.is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '.'))
                    && after.is_none_or(|c| !(c.is_alphanumeric() || c == '_'))
            })
        })
    };
    let declared_inside: Vec<String> = picked
        .iter()
        .filter_map(|l| l.trim_start().strip_prefix("var ").map(|r| r.split([':', '=', ' ']).next().unwrap_or("").to_string()))
        .collect();
    if declared_inside.iter().any(|v| word_in(&lines[last + 1..=end], v)) {
        return Err(anyhow::anyhow!("A variable made in the selection is used after it. Move that use into the selection first"));
    }
    let header = lines[start];
    let mut known: Vec<String> = Vec::new();
    if let Some(args) = header.split_once('(').and_then(|(_, r)| r.rsplit_once(')')).map(|(a, _)| a) {
        known.extend(args.split(',').map(|p| p.split([':', '=']).next().unwrap_or("").trim().to_string()).filter(|p| !p.is_empty()));
    }
    for l in &lines[start + 1..first] {
        if let Some(rest) = l.trim_start().strip_prefix("var ") {
            known.push(rest.split([':', '=', ' ']).next().unwrap_or("").to_string());
        }
        if let Some(rest) = l.trim_start().strip_prefix("for ") {
            known.push(rest.split_whitespace().next().unwrap_or("").to_string());
        }
    }
    let mut params: Vec<String> = Vec::new();
    for k in known {
        if !k.is_empty() && !params.contains(&k) && word_in(&picked, &k) {
            params.push(k);
        }
    }
    let list = params.join(", ");
    let mut body: Vec<String> =
        picked.iter().map(|l| if l.trim().is_empty() { String::new() } else { format!("\t{}", &l[indent.len()..]) }).collect();
    if body.iter().all(|l| l.trim().is_empty()) {
        return Err(anyhow::anyhow!("Select some code first"));
    }
    let tail = if lines[end].trim().is_empty() { end } else { end + 1 };
    let mut out: Vec<String> = Vec::new();
    out.extend(lines[..first].iter().map(|l| l.to_string()));
    out.push(format!("{indent}{name}({list})"));
    out.extend(lines[last + 1..tail].iter().map(|l| l.to_string()));
    if out.last().is_some_and(|l| !l.trim().is_empty()) {
        out.push(String::new());
    }
    out.push(String::new());
    out.push(format!("func {name}({list}) -> void:"));
    out.append(&mut body);
    if tail < lines.len() {
        out.push(String::new());
        out.extend(lines[tail..].iter().map(|l| l.to_string()));
    }
    Ok(out.join("\n"))
}
