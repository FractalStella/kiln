use super::*;

#[test]
fn a_setup_survives_a_trip_through_the_tres() {
    let setup = json!({
        "currencies": {"gems": {"name": "Gems", "start": 1600}, "shards": {"name": "Shards \"S\"", "start": 0}},
        "items": {"a5": {"name": "A", "rarity": "5", "shards": 50}},
        "banners": [{"id": "std", "name": "Standard", "desc": "Line one\nline two", "cost": {"currency": "gems", "amount": 160},
                     "top": "5", "mid": "4", "rates": {"5": 0.006, "4": 0.051, "3": 0.943}, "pool": {"5": ["a5"]}, "featured": {"5": ["a5"]},
                     "featured_rate": 0.5, "pity": {"hard": 90, "soft_start": 74, "soft_step": 0.06, "guarantee_mid_in": 10}, "spark": 300,
                     "pity_group": "", "start": "2026-12-24", "end": ""}],
        "daily": [{"currency": "gems", "amount": 50}, {"item": "a5", "count": 1}],
        "stamina": {"max": 100, "regen_seconds": 60},
        "shop": [{"id": "pack", "name": "Pack", "cost": {"currency": "shards", "amount": 10}, "gives": {"currency": {"gems": 20}}, "limit": 1, "limit_period": "day"}],
    });
    let file = to_tres(&setup);
    assert!(file.starts_with("[gd_resource type=\"Resource\" script_class=\"KilnGachaSetup\""), "{file}");
    assert!(file.contains("res://addons/kiln_gacha/gacha_banner.gd"));
    assert_eq!(from_tres(&file), setup);
}

#[test]
fn an_empty_setup_reads_back_empty() {
    let back = from_tres(&to_tres(&json!({})));
    assert_eq!(back["banners"], json!([]));
    assert_eq!(back["stamina"]["max"], 120);
}
