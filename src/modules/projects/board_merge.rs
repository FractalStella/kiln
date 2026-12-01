use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};

pub(super) fn unzip(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut out = vec![];
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let mut b = vec![];
        f.read_to_end(&mut b).map_err(|e| e.to_string())?;
        out.push((f.name().map_err(|e| e.to_string())?.to_string(), b));
    }
    Ok(out)
}

pub(super) fn zip(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (n, b) in entries {
        z.start_file(n, opt).map_err(|e| e.to_string())?;
        z.write_all(b).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}

fn cards(board: &Value) -> Vec<(String, Value)> {
    board["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|c| c["cards"].as_array().into_iter().flatten().map(move |k| (c["name"].as_str().unwrap_or("").to_string(), k.clone())))
        .collect()
}

fn same_card(a: &Value, b: &Value) -> bool {
    a["created"] == b["created"] && a["title"] == b["title"]
}

fn history(card: &Value) -> usize {
    card["log"].as_array().map_or(0, Vec::len) + card["comments"].as_array().map_or(0, Vec::len)
}

pub fn combine_boards_json(mine: &Value, theirs: &Value) -> Value {
    let mut out = mine.clone();
    let Some(their_boards) = theirs["boards"].as_array() else { return out };
    for tb in their_boards {
        let name = tb["name"].clone();
        let Some(boards) = out["boards"].as_array_mut() else { break };
        let Some(mb) = boards.iter_mut().find(|b| b["name"] == name) else {
            boards.push(tb.clone());
            continue;
        };
        let mine_cards: HashMap<u64, (String, Value)> =
            cards(mb).into_iter().filter_map(|(col, k)| Some((k["id"].as_u64()?, (col, k)))).collect();
        let mut next = mb["next_id"].as_u64().unwrap_or(0).max(tb["next_id"].as_u64().unwrap_or(0));
        let mut seen: HashSet<u64> = HashSet::new();
        for (col, card) in cards(tb) {
            let Some(id) = card["id"].as_u64() else { continue };
            seen.insert(id);
            let place = |mb: &mut Value, col: &str, card: Value| {
                let Some(cols) = mb["columns"].as_array_mut() else { return };
                let at = cols.iter().position(|c| c["name"].as_str() == Some(col)).unwrap_or(0);
                if let Some(list) = cols.get_mut(at).and_then(|c| c["cards"].as_array_mut()) {
                    list.push(card);
                }
            };
            match mine_cards.get(&id) {
                None => place(mb, &col, card),
                Some((_, mine)) if same_card(mine, &card) => {
                    if history(&card) > history(mine) {
                        if let Some(cols) = mb["columns"].as_array_mut() {
                            for c in cols.iter_mut() {
                                if let Some(list) = c["cards"].as_array_mut() {
                                    list.retain(|k| k["id"].as_u64() != Some(id));
                                }
                            }
                        }
                        place(mb, &col, card);
                    }
                }
                Some(_) => {
                    next += 1;
                    let mut renamed = card.clone();
                    renamed["id"] = Value::from(next);
                    place(mb, &col, renamed);
                }
            }
        }
        mb["next_id"] = Value::from(next);
    }
    out
}

pub fn combine_boards(mine: &[u8], theirs: &[u8]) -> Result<Vec<u8>, String> {
    let a = unzip(mine)?;
    let b = unzip(theirs)?;
    let doc = |e: &[(String, Vec<u8>)]| -> Result<Value, String> {
        let raw = e.iter().find(|x| x.0 == "board/boards.json").ok_or("Not a board file")?;
        serde_json::from_slice(&raw.1).map_err(|x| x.to_string())
    };
    let merged = combine_boards_json(&doc(&a)?, &doc(&b)?);
    let mut entries: Vec<(String, Vec<u8>)> = a.clone();
    for (name, bytes) in &b {
        if !entries.iter().any(|e| &e.0 == name) {
            entries.push((name.clone(), bytes.clone()));
        }
    }
    for e in entries.iter_mut() {
        if e.0 == "board/boards.json" {
            e.1 = serde_json::to_vec(&merged).map_err(|x| x.to_string())?;
        }
    }
    zip(&entries)
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/projects/board_merge/tests.rs"]
mod tests;
