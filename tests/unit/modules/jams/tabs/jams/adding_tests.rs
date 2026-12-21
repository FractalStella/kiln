use super::*;
#[test]
fn an_unreachable_link_creates_no_jam() {
    let mut j = Jams::fresh();
    j.finish_adding("https://itch.io/jam/x".into(), Err(anyhow::anyhow!("offline")), "https://itch.io/jam/x".into());
    assert!(j.doc.jams.is_empty());
    assert_eq!(j.link, "https://itch.io/jam/x");
}
