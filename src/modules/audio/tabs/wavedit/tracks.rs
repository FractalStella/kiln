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
    crate::audio::wav::encode(&[left, right], rate, crate::audio::wav::Format::I16, None)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/audio/tabs/wavedit/tracks/tests.rs"]
mod tests;
