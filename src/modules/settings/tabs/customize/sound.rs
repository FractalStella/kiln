//! Settings' "Sound" page: Kiln's own volume. A running game keeps its own.
use crate::sfx::play;
use crate::theme::{self, kit};
use eframe::egui;

const TEST_TONE_HZ: f32 = 660.0;
const TEST_TONE_S: f32 = 0.25;
const TEST_TONE_RATE: f32 = 44_100.0;
const TEST_TONE_GAIN: f32 = 0.4;
const MUTED: &str = "Kiln is muted. Press the speaker first";

pub(super) fn ui(ui: &mut egui::Ui) {
    theme::section(ui, "Volume");
    let muted = play::muted();
    kit::form_row(ui, "Volume", "Every sound Kiln plays. A running game keeps its own volume", |ui| {
        let (icon, tip) = if muted { ("mute", "Turn the sound back on") } else { ("volume", "Mute: no sound from Kiln") };
        if theme::icon_btn(ui, icon, tip).clicked() {
            play::set_muted(!muted);
        }
        let mut level = play::volume();
        let slider = theme::slider(&mut level, 0.0..=1.0).custom_formatter(|v, _| format!("{:.0}%", v * 100.0));
        if ui.add_enabled(!muted, slider).on_disabled_hover_text(MUTED).changed() {
            play::set_volume(level);
        }
        if theme::icon_btn_if(ui, !muted, "play", "Play a test sound at this volume").on_disabled_hover_text(MUTED).clicked() {
            play::pcm(std::sync::Arc::new(test_tone()), TEST_TONE_GAIN, 0.0, 0);
        }
    });
}

fn test_tone() -> crate::sfx::Pcm {
    let n = (TEST_TONE_S * TEST_TONE_RATE) as usize;
    let data = (0..n)
        .map(|i| {
            let t = i as f32 / TEST_TONE_RATE;
            let fade = 1.0 - i as f32 / n as f32;
            (std::f32::consts::TAU * TEST_TONE_HZ * t).sin() * fade * fade
        })
        .collect();
    crate::sfx::Pcm { data, rate: TEST_TONE_RATE }
}
