    use super::*;
    #[test] fn one_module_can_be_switched_on_while_its_group_is_off() {
        let ids = ["paint", "pixel", "font"]; let mut off = vec!["art".to_string()];
        assert!(!shown(&off, "art", "pixel")); set_shown(&mut off, "art", &ids, "pixel", true);
        assert!(shown(&off, "art", "pixel") && !shown(&off, "art", "paint") && !shown(&off, "art", "font"));
        set_shown(&mut off, "art", &ids, "paint", true); set_shown(&mut off, "art", &ids, "pixel", false); assert!(shown(&off, "art", "paint") && !shown(&off, "art", "pixel"));
    }
