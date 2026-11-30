use super::*;
#[test]
fn rolling_keeps_locked_sliders_and_spares_instrument_sounds() {
    let mut m = Music::new();
    let first = m.sfx_params_now();
    m.sx.locked.push("decay");
    m.sfx_change(sfx::preset("explosion", 3));
    assert_eq!(m.sfx_params_now().decay, first.decay);
    assert_ne!(m.sfx_params_now(), first);
    assert_eq!(m.sx.history.pop(), Some(first));
    let k = m.sfx_current();
    let kept = m.d.sfx[k].clone();
    let mut i = default_inst(InstType::Sfx, None);
    i.p.sfx = Some(kept.id.clone());
    m.d.instruments.push(i);
    let n = m.d.sfx.len();
    m.sfx_roll_to(sfx::preset("laser", 9), Some("Laser"));
    assert_eq!(m.d.sfx.len(), n + 1);
    assert_eq!(m.d.sfx[k], kept);
    assert_eq!(file_name("a/b: c"), "a_b_ c.wav");
}
#[test]
fn old_sound_fx_files_add_their_sounds() {
    let mut m = Music::new();
    let old =
        serde_json::to_vec(&serde_json::json!({"sounds": [{"name": "Mine", "params": sfx::preset("jump", 4)}], "current": 0})).unwrap();
    m.load_old_sfx(&old, true);
    let k = m.sfx_current();
    assert_eq!(m.d.sfx[k].name, "Mine");
    let n = m.d.sfx.len();
    m.load_old_sfx(&old, false);
    assert_eq!(m.d.sfx.len(), n);
}
