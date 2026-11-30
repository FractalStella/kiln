use super::*;
#[test]
fn pictures_report_their_main_colours_and_transparency() {
    let mut px = vec![];
    for i in 0..64 {
        px.extend_from_slice(if i < 32 {
            &[0u8, 0, 0, 0]
        } else if i < 56 {
            &[250u8, 10, 10, 255]
        } else {
            &[10u8, 10, 250, 255]
        });
    }
    let p = look_at(&px, 8, 8);
    assert_eq!(p.colours, vec![[250, 10, 10], [10, 10, 250]]);
    assert!((p.see_through - 0.5).abs() < 1e-4 && p.square && p.power_of_two && !p.soft_edges);
    assert!(!look_at(&px, 16, 4).square);
}
#[test]
fn sounds_get_a_waveform_and_a_length() {
    let samples: Vec<f32> = (0..22050).map(|i| (i as f32 * 0.1).sin() * 0.5).collect();
    let wav = crate::sfx::bank::wav(&Pcm { data: samples.clone(), rate: 22050.0 });
    let s = listen(&wav).expect("wav reads");
    assert!((s.seconds - 1.0).abs() < 0.01 && s.rate == 22050 && (s.loudest - 0.5).abs() < 0.02 && s.wave.len() >= 160);
    assert!(listen(b"nothing").is_none());
}
#[test]
fn every_origin_leads_to_a_module_that_exists() {
    for origin in [
        "paint",
        "pixel",
        "generate",
        "patterns",
        "shaders",
        "nodes",
        "model",
        "level",
        "rig2d",
        "studio",
        "music",
        "daw",
        "sound fx",
        "foley",
        "particles",
        "brushes",
        "dialogue",
    ] {
        let (tab, _) = made_in(origin, Kind::Other).unwrap();
        assert!(crate::suite::ALL_TABS.contains(&tab), "{origin} → {tab}");
    }
    for (tab, ..) in MADE_HERE {
        assert!(crate::suite::ALL_TABS.contains(&tab), "{tab}");
    }
    assert_eq!(made_in("import", Kind::Other), None);
}
