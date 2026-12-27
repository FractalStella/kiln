use super::ide::{ClassInfo, Db, Method};
use serde_json::Value;

fn names_of(entry: &Value, key: &str) -> Vec<String> {
    entry[key].as_array().map(|items| items.iter().filter_map(|item| item.as_str().map(String::from)).collect()).unwrap_or_default()
}

fn pairs_of(entry: &Value, key: &str) -> Vec<(String, String)> {
    entry[key]
        .as_array()
        .map(|items| items.iter().filter_map(|item| Some((item[0].as_str()?.to_string(), item[1].as_str()?.to_string()))).collect())
        .unwrap_or_default()
}

pub fn db_from_json(text: &str) -> Db {
    let table: Value = serde_json::from_str(text).unwrap();
    let mut db: Db = Db::new();
    for (name, entry) in table.as_object().unwrap() {
        let methods: Vec<Method> = pairs_of(entry, "methods")
            .into_iter()
            .map(|(method_name, return_type)| Method { n: method_name, r: return_type, ..Default::default() })
            .collect();
        let signals: Vec<(String, Vec<String>)> =
            names_of(entry, "signals").into_iter().map(|signal_name| (signal_name, Vec::new())).collect();
        db.info.insert(
            name.clone(),
            ClassInfo {
                parent: entry["parent"].as_str().unwrap_or("").to_string(),
                methods,
                props: pairs_of(entry, "props"),
                signals,
                consts: names_of(entry, "consts"),
            },
        );
    }
    db
}
