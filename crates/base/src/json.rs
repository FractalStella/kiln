//! Reading loose JSON (answers of the engine, services and older files).

/// Gives the texts in a JSON list: `["a", 1, "b"]` is "a" and "b". Empty when it is not a list.
pub fn strings(list: &serde_json::Value) -> Vec<String> {
    list.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}
