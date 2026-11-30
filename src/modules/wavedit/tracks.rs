use std::sync::Arc;

pub type History = Vec<(Arc<Vec<f32>>, usize, usize, &'static str)>;

#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Strip {
    pub name: String,
    pub gain_db: f32,
    pub pan: f32,
    pub mute: bool,
}

impl Default for Strip {
    fn default() -> Self {
        Strip { name: "Track 1".into(), gain_db: 0.0, pan: 0.0, mute: false }
    }
}

impl Strip {
    pub fn sides(&self) -> [f32; 2] {
        if self.mute {
            return [0.0, 0.0];
        }
        let level = 10f32.powf(self.gain_db / 20.0);
        let pan = self.pan.clamp(-1.0, 1.0);
        [level * (1.0 - pan.max(0.0)), level * (1.0 + pan.min(0.0))]
    }
}

#[derive(Clone, Default)]
pub struct Track {
    pub strip: Strip,
    pub audio: Arc<Vec<f32>>,
    pub undo: History,
    pub redo: History,
}

pub fn is_stereo<'a>(strips: impl IntoIterator<Item = &'a Strip>) -> bool {
    strips.into_iter().any(|s| !s.mute && s.pan.abs() > 0.001)
}

pub fn mix(tracks: &[(&Strip, &[f32])], from: usize, to: usize) -> (Vec<f32>, Vec<f32>) {
    let (mut left, mut right) = (vec![0.0f32; to.saturating_sub(from)], vec![0.0f32; to.saturating_sub(from)]);
    for (strip, audio) in tracks {
        let [l, r] = strip.sides();
        let end = to.min(audio.len());
        for i in from..end {
            left[i - from] += audio[i] * l;
            right[i - from] += audio[i] * r;
        }
    }
    for side in [&mut left, &mut right] {
        for v in side.iter_mut() {
            *v = v.clamp(-1.0, 1.0);
        }
    }
    (left, right)
}

pub fn wav_two(left: &[f32], right: &[f32], rate: u32) -> Vec<u8> {
    let frames = left.len().min(right.len());
    let size = (frames * 4) as u32;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + size).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&size.to_le_bytes());
    for i in 0..frames {
        for v in [left[i], right[i]] {
            out.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/wavedit/tracks/tests.rs"]
mod tests;
