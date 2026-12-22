use super::*;
use crate::sfx::bank::Pcm;

pub(super) const MADE_HERE: [(&str, &str, &str); 12] = [
    ("paint", "Paint", "Textures and sprites"),
    ("pixel", "Pixel", "Pixel art"),
    ("generate", "Texture", "Seamless textures and patterns"),
    ("model", "Model", "3D models"),
    ("level", "Level", "3D levels"),
    ("rig2d", "Rig", "Characters that move"),
    ("daw", "Audio", "Voice, music and mixing"),
    ("soundfx", "Sound FX", "Coins, lasers, explosions"),
    ("foley", "Sounds", "A shelf of short sounds, in Audio"),
    ("particles", "Particles", "Fire, smoke, magic"),
    ("font", "Fonts", "Your own font"),
    ("dialogue", "Story", "Dialogue"),
];

pub(super) fn made_in(origin: &str, kind: Kind) -> Option<(&'static str, &'static str)> {
    let found = match origin {
        "paint" => ("paint", "Paint"),
        "pixel" => ("pixel", "Pixel"),
        "generate" | "patterns" => ("generate", "Texture"),
        "shaders" => ("shaders", "Texture"),
        "nodes" => ("nodes", "Texture"),
        "model" | "build" => ("model", "Model"),
        "level" => ("level", "Level"),
        "rig2d" | "rig" => ("rig2d", "Rig"),
        "animate" => ("animate", "Animate"),
        "world" => ("world", "World"),
        "studio" | "sound bank" => ("studio", "Audio"),
        "music" | "tracker" | "daw" => ("daw", "Audio"),
        "sound fx" | "sfx" | "soundfx" => ("soundfx", "Sound FX"),
        "foley" => ("foley", "Audio"),
        "particles" => ("particles", "Particles"),
        "brushes" => ("brushes", "Brushes"),
        "fonts" | "font" => ("font", "Fonts"),
        "dialogue" => ("dialogue", "Story"),
        "tiles" => ("tiles", "Tiles"),
        "rooms" => ("rooms", "Rooms"),
        "uidesign" => ("uidesign", "UI"),
        _ => match kind {
            Kind::Material | Kind::Model => ("model", "Model"),
            Kind::Shader => ("shaders", "Texture"),
            Kind::Dialogue => ("dialogue", "Story"),
            _ => return None,
        },
    };
    Some(found)
}

pub(super) fn colour_of(kind: Kind) -> Color32 {
    match kind {
        Kind::Tex => crate::theme::GROUP_2,
        Kind::Material => crate::theme::GROUP_1,
        Kind::Model => crate::theme::GROUP_6,
        Kind::Shader => crate::theme::GROUP_7,
        Kind::Audio => crate::theme::GROUP_4,
        Kind::Dialogue => crate::theme::WARNING,
        Kind::Other => crate::theme::TEXT_MUTED,
    }
}

#[derive(Clone, Default, Debug, PartialEq)]
pub(super) struct Picture {
    pub colours: Vec<[u8; 3]>,
    pub see_through: f32,
    pub soft_edges: bool,
    pub square: bool,
    pub power_of_two: bool,
}

pub(super) fn look_at(rgba: &[u8], w: u32, h: u32) -> Picture {
    let total = (rgba.len() / 4).max(1);
    let step = (total / 40_000).max(1);
    let mut buckets: HashMap<u16, (u32, [u32; 3])> = HashMap::new();
    let (mut clear, mut soft, mut looked) = (0usize, 0usize, 0usize);
    for px in rgba.chunks_exact(4).step_by(step) {
        looked += 1;
        if px[3] < 8 {
            clear += 1;
            continue;
        }
        if px[3] < 248 {
            soft += 1;
        }
        let key = ((px[0] as u16 >> 4) << 8) | ((px[1] as u16 >> 4) << 4) | (px[2] as u16 >> 4);
        let e = buckets.entry(key).or_default();
        e.0 += 1;
        for k in 0..3 {
            e.1[k] += px[k] as u32;
        }
    }
    let mut ranked: Vec<(u16, (u32, [u32; 3]))> = buckets.into_iter().collect();
    ranked.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(&b.0)));
    Picture {
        colours: ranked.iter().take(8).map(|(_, (n, sum))| std::array::from_fn(|k| (sum[k] / (*n).max(1)) as u8)).collect(),
        see_through: clear as f32 / looked.max(1) as f32,
        soft_edges: soft > 0,
        square: w == h,
        power_of_two: w.is_power_of_two() && h.is_power_of_two(),
    }
}

#[derive(Clone)]
pub(super) struct Sound {
    pub wave: Vec<(f32, f32)>,
    pub seconds: f32,
    pub rate: u32,
    pub loudest: f32,
    pub pcm: Arc<Pcm>,
}

pub(super) fn listen(bytes: &[u8]) -> Option<Sound> {
    let pcm = crate::sfx::bank::decode(bytes).ok()?;
    if pcm.data.is_empty() {
        return None;
    }
    let per = (pcm.data.len() / 160).max(1);
    let wave = pcm.data.chunks(per).map(|c| c.iter().fold((0.0f32, 0.0f32), |a, v| (a.0.min(*v), a.1.max(*v)))).collect();
    let loudest = pcm.data.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    Some(Sound { wave, seconds: pcm.secs(), rate: pcm.rate as u32, loudest, pcm: Arc::new(pcm) })
}

#[derive(Default)]
pub(super) struct Seen {
    key: Option<(Key, u32)>,
    picture: Option<Picture>,
    sound: Option<Sound>,
}

impl Library {
    pub(super) fn insight_panel(&mut self, ui: &mut egui::Ui, it: &Item, shared: &Shared) {
        if self.seen.key != Some((it.key, it.rev)) {
            self.seen = Seen { key: Some((it.key, it.rev)), picture: None, sound: None };
            if matches!(it.key, Key::Tex(_)) {
                self.seen.picture = it.tex.and_then(|id| shared.texture(id)).map(|t| look_at(&t.rgba, t.w, t.h));
            }
            if it.kind == Kind::Audio {
                let bytes = match (&it.prov, it.key) {
                    (_, Key::File(id)) => shared.files.iter().find(|f| f.id == id).map(|f| (*f.bytes).clone()),
                    (Some(p), _) => (p.files)()
                        .into_iter()
                        .find(|(n, _)| n.ends_with(".wav") || n.ends_with(".ogg") || n.ends_with(".mp3") || n.ends_with(".flac"))
                        .map(|f| f.1),
                    _ => None,
                };
                self.seen.sound = bytes.and_then(|b| listen(&b));
            }
        }
        if let Some(p) = &self.seen.picture {
            crate::theme::section(ui, "Colours");
            ui.horizontal_wrapped(|ui| {
                for c in &p.colours {
                    let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(24.0, 24.0), Sense::click(), "Colour swatch");
                    ui.painter().rect_filled(r, 4.0, Color32::from_rgb(c[0], c[1], c[2]));
                    let hex = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
                    if resp.on_hover_text(format!("{hex}: click to copy")).clicked() {
                        ui.ctx().copy_text(hex);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                badge(
                    ui,
                    if p.power_of_two { "Power of two" } else { "Not power of two" },
                    if p.power_of_two { crate::theme::SUCCESS } else { crate::theme::DECORATION },
                    "Older graphics cards and some compression want sides such as 64, 128 or 256",
                );
                badge(ui, if p.square { "Square" } else { "Not square" }, crate::theme::TEXT_MUTED, "");
                if p.see_through > 0.001 {
                    badge(ui, &format!("{:.0}% see-through", p.see_through * 100.0), accent(), "");
                } else if p.soft_edges {
                    badge(ui, "Part see-through", accent(), "");
                } else {
                    badge(ui, "Solid", crate::theme::TEXT_MUTED, "");
                }
            });
        }
        if let Some(s) = &self.seen.sound {
            crate::theme::section(ui, "Listen");
            let (r, resp) = crate::theme::kit::hand_drawn(ui, vec2(ui.available_width(), 56.0), Sense::click(), "Click to play");
            let p = ui.painter_at(r);
            p.rect_filled(r, 4.0, crate::theme::BAR);
            let wide = r.width() / s.wave.len().max(1) as f32;
            for (k, (lo, hi)) in s.wave.iter().enumerate() {
                let x = r.left() + k as f32 * wide;
                p.rect_filled(
                    Rect::from_min_max(pos2(x, r.center().y - hi * 26.0), pos2(x + wide.max(1.0), r.center().y - lo * 26.0 + 1.0)),
                    0.0,
                    colour_of(Kind::Audio),
                );
            }
            ui.horizontal(|ui| {
                if crate::theme::btn(ui, "▶ Play").clicked() || resp.on_hover_text("Click to play").clicked() {
                    crate::sfx::play::pcm(s.pcm.clone(), 1.0, 0.0, 0);
                }
                if crate::theme::btn(ui, "■ Stop").clicked() {
                    crate::sfx::play::stop();
                }
            });
            ui.horizontal_wrapped(|ui| {
                badge(ui, &format!("{:.2} s", s.seconds), crate::theme::TEXT_MUTED, "");
                badge(ui, &format!("{} Hz", s.rate), crate::theme::TEXT_MUTED, "");
                badge(
                    ui,
                    if s.loudest >= 0.999 {
                        "Clips"
                    } else if s.loudest < 0.2 {
                        "Very quiet"
                    } else {
                        "Good level"
                    },
                    if s.loudest >= 0.999 || s.loudest < 0.2 { crate::theme::DECORATION } else { crate::theme::SUCCESS },
                    &format!("Loudest point: {:.0}% of full", s.loudest * 100.0),
                );
            });
        }
    }
}

fn badge(ui: &mut egui::Ui, text: &str, colour: Color32, tip: &str) {
    let r = egui::Frame::new()
        .fill(crate::theme::BAR)
        .stroke(Stroke::new(1.0, colour.gamma_multiply(0.7)))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(crate::theme::text::SMALL).color(colour));
        })
        .response;
    if !tip.is_empty() {
        r.on_hover_text(tip);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/assets/tabs/library/insight/tests.rs"]
mod tests;
