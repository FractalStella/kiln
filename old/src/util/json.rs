//! Reading loose JSON (answers of the engine, services and older files).

/// The texts of a JSON list, without what is not text; empty for anything but a list.
pub fn strings(list: &serde_json::Value) -> Vec<String> {
    list.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}
