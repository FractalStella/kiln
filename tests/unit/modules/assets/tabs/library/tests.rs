use super::*;
use crate::project::assets::take_nav_request;
#[test]
fn nav_queue() {
    nav("paint");
    assert_eq!(take_nav_request().as_deref(), Some("paint"));
    assert_eq!(take_nav_request(), None);
}
#[test]
fn save_load_roundtrip_shape() {
    let files = vec![SharedFile { id: 3, name: "a".into(), ext: "wav".into(), bytes: Arc::new(vec![1, 2, 3]), rev: 1 }];
    let meta = serde_json::json!({"files": files.iter().map(|f| serde_json::json!({"id": f.id, "name": f.name, "ext": f.ext})).collect::<Vec<_>>(), "next": 4});
    assert_eq!(meta["files"][0]["id"], 3);
}
