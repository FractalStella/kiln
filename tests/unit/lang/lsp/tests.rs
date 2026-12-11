use super::*;
fn frame(v: Value) -> String {
    let s = v.to_string();
    format!("Content-Length: {}\r\n\r\n{}", s.len(), s)
}
fn parse_all(out: &[u8]) -> Vec<Value> {
    let mut v = vec![];
    let mut c = std::io::Cursor::new(out.to_vec());
    let mut r = std::io::BufReader::new(&mut c);
    while let Some(m) = read_msg(&mut r) {
        v.push(m);
    }
    v
}
#[test]
#[ignore = "needs the patched engine: set KILN_GODOT"]
fn e2e_answers_with_godots_own_analyzer_when_the_file_is_in_a_project() {
    if crate::lint_worker::engine_binary().is_none() {
        return;
    }
    let root = std::env::temp_dir().join(format!("kiln-lsp-real-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::write(root.join("project.godot"), "config_version=5\n\n[application]\n\nconfig/name=\"lsp\"\n").unwrap();
    let file = root.join("scripts/a.gd");
    let uri = crate::lsp_engine::uri_of_path(&file);
    let text = "extends Node\nvar speed := 1\nfunc f():\n\tvar unused = 1\n\tsp\n\tprint(speed)\n";
    std::fs::write(&file, text).unwrap();
    let input = [frame(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})), frame(json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "text": text}}})),
            frame(json!({"jsonrpc": "2.0", "id": 2, "method": "textDocument/completion", "params": {"textDocument": {"uri": uri}, "position": {"line": 4, "character": 3}}})),
            frame(json!({"jsonrpc": "2.0", "id": 3, "method": "textDocument/definition", "params": {"textDocument": {"uri": uri}, "position": {"line": 5, "character": 9}}})),
            frame(json!({"jsonrpc": "2.0", "id": 4, "method": "shutdown"})), frame(json!({"jsonrpc": "2.0", "method": "exit"}))].concat();
    let mut out = vec![];
    serve_with(std::io::BufReader::new(input.as_bytes()), &mut out, EngineBridge::new());
    let msgs = parse_all(&out);
    let d = msgs.iter().find(|m| m["method"] == "textDocument/publishDiagnostics").unwrap();
    let list = d["params"]["diagnostics"].as_array().unwrap();
    assert!(
        list.iter().any(|x| x["source"] == "godot" && x["message"].as_str().unwrap().contains("is declared but never used in the block")),
        "{d}"
    );
    assert!(msgs.iter().find(|m| m["id"] == 2).unwrap()["result"].as_array().unwrap().iter().any(|x| x["label"] == "speed"), "{msgs:?}");
    assert_eq!(msgs.iter().find(|m| m["id"] == 3).unwrap()["result"]["range"]["start"]["line"], 1, "{msgs:?}");
    let _ = std::fs::remove_dir_all(&root);
}
#[test]
fn answers_a_session() {
    let uri = "file:///a.gd";
    let text = "extends Node\nfunc add(a: int) -> int:\n\tvar x: int = \"no\"\n\treturn a\nfunc g():\n\tadd(1)\n";
    let input = [frame(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})), frame(json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "text": text}}})),
            frame(json!({"jsonrpc": "2.0", "id": 2, "method": "textDocument/definition", "params": {"textDocument": {"uri": uri}, "position": {"line": 5, "character": 2}}})),
            frame(json!({"jsonrpc": "2.0", "id": 3, "method": "textDocument/signatureHelp", "params": {"textDocument": {"uri": uri}, "position": {"line": 5, "character": 6}}})),
            frame(json!({"jsonrpc": "2.0", "id": 4, "method": "textDocument/documentSymbol", "params": {"textDocument": {"uri": uri}}})), frame(json!({"jsonrpc": "2.0", "id": 5, "method": "shutdown"})), frame(json!({"jsonrpc": "2.0", "method": "exit"}))].concat();
    let mut out = vec![];
    serve(std::io::BufReader::new(input.as_bytes()), &mut out);
    let msgs = parse_all(&out);
    assert_eq!(msgs[0]["result"]["serverInfo"]["name"], "kiln-ember");
    let d = msgs.iter().find(|m| m["method"] == "textDocument/publishDiagnostics").unwrap();
    assert!(
        d["params"]["diagnostics"].as_array().unwrap().iter().any(|x| {
            let m = x["message"].as_str().unwrap();
            m.contains("which is int") || m.contains("as \"int\"")
        }),
        "{d}"
    );
    assert_eq!(msgs.iter().find(|m| m["id"] == 2).unwrap()["result"]["range"]["start"]["line"], 1);
    let label = msgs.iter().find(|m| m["id"] == 3).unwrap()["result"]["signatures"][0]["label"].as_str().unwrap().to_string();
    assert!(label == "add(a: int) -> int" || label == "int add(a: int)", "{label}");
    assert!(msgs.iter().find(|m| m["id"] == 4).unwrap()["result"].as_array().unwrap().len() >= 2);
}

#[test]
fn columns_are_counted_in_utf16_units_at_the_edge() {
    let text = "var a\nvar s = \"🔥\" + b";
    assert_eq!(char_column(text, 1, 13), 12);
    assert_eq!(unit_column(text, 1, 12), 13);
    assert_eq!((char_column(text, 0, 3), unit_column(text, 0, 3)), (3, 3));
    assert_eq!((char_column(text, 0, 9), unit_column(text, 0, 9)), (9, 9));
}
