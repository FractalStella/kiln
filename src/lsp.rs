use crate::{ember::{self, ide, Style}, lsp_engine::EngineBridge};
use serde_json::{json, Value};
use std::{collections::HashMap, io::{BufRead, Read, Write}};

fn style_of(uri: &str, text: &str) -> Style { if uri.ends_with(".kn") || uri.ends_with(".cs") { ember::detect(text) } else { Style::Gd } }

fn read_msg<R: BufRead>(r: &mut R) -> Option<Value> {
    let mut len = 0usize;
    loop { let mut l = String::new(); if r.read_line(&mut l).ok()? == 0 { return None; } let t = l.trim(); if t.is_empty() { break; } if let Some(v) = t.to_ascii_lowercase().strip_prefix("content-length:") { len = v.trim().parse().ok()?; } }
    let mut buf = vec![0u8; len]; r.read_exact(&mut buf).ok()?; serde_json::from_slice(&buf).ok()
}
fn send<W: Write>(w: &mut W, v: &Value) { let s = v.to_string(); let _ = write!(w, "Content-Length: {}\r\n\r\n{}", s.len(), s); let _ = w.flush(); }

fn diags(uri: &str, text: &str, db: &ide::Db, bridge: &mut EngineBridge) -> Value {
    let st = style_of(uri, text);
    let from_engine = bridge.diagnostics(uri, text, st);
    let source = if from_engine.is_some() { "godot" } else { "kiln" };
    let found = from_engine.unwrap_or_else(|| ide::lint(text, st, db, &[]));
    let d: Vec<Value> = found.into_iter().map(|d| json!({"range": {"start": {"line": d.line, "character": d.col}, "end": {"line": d.line, "character": d.end}}, "severity": if d.warn { 2 } else { 1 }, "source": source, "message": d.msg})).collect();
    json!({"jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {"uri": uri, "diagnostics": d}})
}

pub fn serve<R: BufRead, W: Write>(r: R, w: W) { serve_with(r, w, EngineBridge::new()) }

pub fn serve_with<R: BufRead, W: Write>(mut r: R, mut w: W, mut bridge: EngineBridge) {
    let db = ide::Db::new(); let mut docs: HashMap<String, String> = HashMap::new();
    while let Some(m) = read_msg(&mut r) {
        let method = m["method"].as_str().unwrap_or("").to_string(); let id = m.get("id").cloned(); let p = &m["params"];
        let uri = p["textDocument"]["uri"].as_str().unwrap_or("").to_string(); let (line, col) = (p["position"]["line"].as_u64().unwrap_or(0) as usize, p["position"]["character"].as_u64().unwrap_or(0) as usize);
        let reply = |w: &mut W, res: Value| { if let Some(i) = &id { send(w, &json!({"jsonrpc": "2.0", "id": i, "result": res})); } };
        match method.as_str() {
            "initialize" => reply(&mut w, json!({"capabilities": {"textDocumentSync": 1, "completionProvider": {"triggerCharacters": ["."]}, "hoverProvider": true, "definitionProvider": true, "documentSymbolProvider": true, "signatureHelpProvider": {"triggerCharacters": ["(", ","]}}, "serverInfo": {"name": "kiln-ember"}})),
            "shutdown" => reply(&mut w, Value::Null),
            "exit" => break,
            "textDocument/didOpen" => { let t = p["textDocument"]["text"].as_str().unwrap_or("").to_string(); send(&mut w, &diags(&uri, &t, &db, &mut bridge)); docs.insert(uri, t); }
            "textDocument/didChange" => { if let Some(t) = p["contentChanges"].as_array().and_then(|a| a.last()).and_then(|c| c["text"].as_str()) { send(&mut w, &diags(&uri, t, &db, &mut bridge)); docs.insert(uri, t.to_string()); } }
            "textDocument/didClose" => { docs.remove(&uri); }
            "textDocument/completion" => { let t = docs.get(&uri).cloned().unwrap_or_default(); if let Some(items) = bridge.completion(&uri, &t, style_of(&uri, &t), line, col) { reply(&mut w, items); continue; } let (_, items) = ide::complete(&t, style_of(&uri, &t), line, col, &db, &[]); reply(&mut w, json!(items.into_iter().map(|i| json!({"label": i.label, "insertText": i.insert, "detail": i.detail, "kind": match i.kind { 'f' => 3, 'v' => 6, 'c' => 21, 's' => 23, 'k' => 14, _ => 1 }})).collect::<Vec<_>>())); }
            "textDocument/hover" => { let t = docs.get(&uri).cloned().unwrap_or_default(); if let Some(answer) = bridge.hover(&uri, &t, style_of(&uri, &t), line, col) { reply(&mut w, answer.unwrap_or(Value::Null)); continue; } reply(&mut w, ide::hover(&t, style_of(&uri, &t), line, col, &db).map(|h| json!({"contents": {"kind": "markdown", "value": format!("```\n{h}\n```")}})).unwrap_or(Value::Null)); }
            "textDocument/definition" => { let t = docs.get(&uri).cloned().unwrap_or_default(); if let Some(answer) = bridge.definition(&uri, &t, style_of(&uri, &t), line, col) { reply(&mut w, answer.unwrap_or(Value::Null)); continue; } reply(&mut w, ide::definition(&t, style_of(&uri, &t), line, col).map(|(l, c)| json!({"uri": uri, "range": {"start": {"line": l, "character": c}, "end": {"line": l, "character": c}}})).unwrap_or(Value::Null)); }
            "textDocument/signatureHelp" => { let t = docs.get(&uri).cloned().unwrap_or_default(); if let Some(answer) = bridge.signature(&uri, &t, style_of(&uri, &t), line, col) { reply(&mut w, answer.unwrap_or(Value::Null)); continue; } reply(&mut w, ide::signature(&t, style_of(&uri, &t), line, col, &db).map(|s| json!({"signatures": [{"label": format!("{}({}){}", s.name, s.params.join(", "), if s.ret.is_empty() { String::new() } else { format!(" -> {}", s.ret) }), "parameters": s.params.iter().map(|p| json!({"label": p})).collect::<Vec<_>>()}], "activeSignature": 0, "activeParameter": s.active})).unwrap_or(Value::Null)); }
            "textDocument/documentSymbol" => { let t = docs.get(&uri).cloned().unwrap_or_default(); let st = style_of(&uri, &t); let (mut s, _) = ember::parse_lenient(&t, st); if st == Style::Cs { ember::names::cs_to_gd(&mut s); } let syms = ide::symbols(&s); reply(&mut w, json!(syms.members.iter().map(|m| json!({"name": m.name, "kind": match m.kind { ide::SymKind::Func => 12, ide::SymKind::Var => 13, ide::SymKind::Const => 14, ide::SymKind::Class => 5, ide::SymKind::Signal => 24, _ => 22 }, "location": {"uri": uri, "range": {"start": {"line": m.line, "character": 0}, "end": {"line": m.line, "character": 0}}}})).collect::<Vec<_>>())); }
            _ => { if id.is_some() { send(&mut w, &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "not supported"}})); } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn frame(v: Value) -> String { let s = v.to_string(); format!("Content-Length: {}\r\n\r\n{}", s.len(), s) }
    fn parse_all(out: &[u8]) -> Vec<Value> { let mut v = vec![]; let mut c = std::io::Cursor::new(out.to_vec()); let mut r = std::io::BufReader::new(&mut c); while let Some(m) = read_msg(&mut r) { v.push(m); } v }
    #[test] #[ignore] fn answers_with_godots_own_analyzer_when_the_file_is_in_a_project() {
        if crate::lint_worker::engine_binary().is_none() { return; }
        let root = std::env::temp_dir().join(format!("kiln-lsp-real-{}", std::process::id())); let _ = std::fs::remove_dir_all(&root); std::fs::create_dir_all(root.join("scripts")).unwrap();
        std::fs::write(root.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"lsp\"\n").unwrap();
        let file = root.join("scripts/a.gd"); let uri = crate::lsp_engine::uri_of_path(&file);
        let text = "extends Node\nvar speed := 1\nfunc f():\n\tvar unused = 1\n\tsp\n\tprint(speed)\n";
        std::fs::write(&file, text).unwrap();
        let input = [frame(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})), frame(json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "text": text}}})),
            frame(json!({"jsonrpc": "2.0", "id": 2, "method": "textDocument/completion", "params": {"textDocument": {"uri": uri}, "position": {"line": 4, "character": 3}}})),
            frame(json!({"jsonrpc": "2.0", "id": 3, "method": "textDocument/definition", "params": {"textDocument": {"uri": uri}, "position": {"line": 5, "character": 9}}})),
            frame(json!({"jsonrpc": "2.0", "id": 4, "method": "shutdown"})), frame(json!({"jsonrpc": "2.0", "method": "exit"}))].concat();
        let mut out = vec![]; serve_with(std::io::BufReader::new(input.as_bytes()), &mut out, EngineBridge::new()); let msgs = parse_all(&out);
        let d = msgs.iter().find(|m| m["method"] == "textDocument/publishDiagnostics").unwrap(); let list = d["params"]["diagnostics"].as_array().unwrap();
        assert!(list.iter().any(|x| x["source"] == "godot" && x["message"].as_str().unwrap().contains("is declared but never used in the block")), "{d}");
        assert!(msgs.iter().find(|m| m["id"] == 2).unwrap()["result"].as_array().unwrap().iter().any(|x| x["label"] == "speed"), "{msgs:?}");
        assert_eq!(msgs.iter().find(|m| m["id"] == 3).unwrap()["result"]["range"]["start"]["line"], 1, "{msgs:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test] fn answers_a_session() {
        let uri = "file:///a.gd"; let text = "extends Node\nfunc add(a: int) -> int:\n\tvar x: int = \"no\"\n\treturn a\nfunc g():\n\tadd(1)\n";
        let input = [frame(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})), frame(json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "text": text}}})),
            frame(json!({"jsonrpc": "2.0", "id": 2, "method": "textDocument/definition", "params": {"textDocument": {"uri": uri}, "position": {"line": 5, "character": 2}}})),
            frame(json!({"jsonrpc": "2.0", "id": 3, "method": "textDocument/signatureHelp", "params": {"textDocument": {"uri": uri}, "position": {"line": 5, "character": 6}}})),
            frame(json!({"jsonrpc": "2.0", "id": 4, "method": "textDocument/documentSymbol", "params": {"textDocument": {"uri": uri}}})), frame(json!({"jsonrpc": "2.0", "id": 5, "method": "shutdown"})), frame(json!({"jsonrpc": "2.0", "method": "exit"}))].concat();
        let mut out = vec![]; serve(std::io::BufReader::new(input.as_bytes()), &mut out); let msgs = parse_all(&out);
        assert_eq!(msgs[0]["result"]["serverInfo"]["name"], "kiln-ember");
        let d = msgs.iter().find(|m| m["method"] == "textDocument/publishDiagnostics").unwrap(); assert!(d["params"]["diagnostics"].as_array().unwrap().iter().any(|x| x["message"].as_str().unwrap().contains("which is int")), "{d}");
        assert_eq!(msgs.iter().find(|m| m["id"] == 2).unwrap()["result"]["range"]["start"]["line"], 1);
        assert_eq!(msgs.iter().find(|m| m["id"] == 3).unwrap()["result"]["signatures"][0]["label"], "add(a: int) -> int");
        assert!(msgs.iter().find(|m| m["id"] == 4).unwrap()["result"].as_array().unwrap().len() >= 2);
    }
}
