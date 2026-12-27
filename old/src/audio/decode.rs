// Reading any audio file Kiln accepts (WAV, OGG, MP3, FLAC...) through symphonia, as samples per channel or mixed to mono.
use anyhow::Context;

fn mixed(sides: Vec<Vec<f32>>) -> Vec<f32> {
    let count = sides.len().max(1) as f32;
    let long = sides.first().map_or(0, Vec::len);
    (0..long).map(|i| sides.iter().map(|s| s.get(i).copied().unwrap_or(0.0)).sum::<f32>() / count).collect()
}

pub fn decode_audio(b: &[u8]) -> anyhow::Result<(Vec<f32>, f32)> {
    decode_channels(b).map(|(sides, rate)| (mixed(sides), rate))
}

pub fn decode_channels(b: &[u8]) -> anyhow::Result<(Vec<Vec<f32>>, f32)> {
    use symphonia::core::{
        audio::sample::Sample,
        codecs::audio::AudioDecoderOptions,
        errors::Error,
        formats::{FormatOptions, TrackType, probe::Hint},
        io::MediaSourceStream,
        meta::MetadataOptions,
    };
    let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(b.to_vec())), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(&Hint::new(), mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| anyhow::anyhow!("unsupported audio file ({e})"))?;
    let track = format.default_track(TrackType::Audio).context("no audio track")?;
    let track_id = track.id;
    let params = track.codec_params.as_ref().and_then(|c| c.audio()).context("no audio parameters")?;
    let mut dec = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|e| anyhow::anyhow!("no decoder ({e})"))?;
    let (mut out, mut rate, mut tmp): (Vec<Vec<f32>>, u32, Vec<f32>) = (vec![], 0, vec![]);
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(Error::ResetRequired) => break,
            Err(_) => break,
        };
        if packet.track_id != track_id {
            continue;
        }
        match dec.decode(&packet) {
            Ok(buf) => {
                let ch = buf.spec().channels().count().max(1);
                rate = buf.spec().rate();
                tmp.resize(buf.samples_interleaved(), f32::MID);
                buf.copy_to_slice_interleaved(&mut tmp);
                if out.is_empty() {
                    out = vec![vec![]; ch.min(8)];
                }
                for f in tmp.chunks_exact(ch) {
                    for (side, v) in out.iter_mut().zip(f) {
                        side.push(*v);
                    }
                }
            }
            Err(Error::DecodeError(_)) => {}
            Err(_) => break,
        }
    }
    if out.first().is_none_or(Vec::is_empty) || rate == 0 {
        return Err(anyhow::anyhow!("could not decode any audio"));
    }
    Ok((out, rate as f32))
}
