// The one WAV writer: PCM 8, 16 or 24-bit, or 32-bit float, any number of channels, optional loop points (a `smpl`
// chunk, which samplers and Godot read). Reading WAV goes through symphonia, like every other audio format.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    U8,
    I16,
    I24,
    F32,
}

impl Format {
    fn bytes(self) -> usize {
        match self {
            Format::U8 => 1,
            Format::I16 => 2,
            Format::I24 => 3,
            Format::F32 => 4,
        }
    }
}

// Channels are written frame by frame; the shortest channel sets the length. Loop points are frame numbers.
pub fn encode(channels: &[&[f32]], rate: u32, format: Format, loop_points: Option<(u32, u32)>) -> Vec<u8> {
    let frames = channels.iter().map(|c| c.len()).min().unwrap_or(0);
    let (nc, bytes) = (channels.len().max(1), format.bytes());
    let data_len = frames * channels.len() * bytes;
    let smpl = if loop_points.is_some() { 8 + 60 } else { 0 };
    let total = 12 + 24 + 8 + data_len + (data_len & 1) + smpl;
    let mut o = Vec::with_capacity(total);
    o.extend(b"RIFF");
    o.extend(((total - 8) as u32).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend((if format == Format::F32 { 3u16 } else { 1 }).to_le_bytes());
    o.extend((nc as u16).to_le_bytes());
    o.extend(rate.to_le_bytes());
    o.extend((rate * (nc * bytes) as u32).to_le_bytes());
    o.extend(((nc * bytes) as u16).to_le_bytes());
    o.extend((bytes as u16 * 8).to_le_bytes());
    o.extend(b"data");
    o.extend((data_len as u32).to_le_bytes());
    for i in 0..frames {
        for c in channels {
            let x = c[i].clamp(-1.0, 1.0);
            // Negative values reach the full negative range (-32768), positive ones stop at +32767.
            let scaled = |full: f32| (if x < 0.0 { x * (full + 1.0) } else { x * full }).round() as i32;
            match format {
                Format::U8 => o.push(((x * 0.5 + 0.5) * 255.0).round() as u8),
                Format::I16 => o.extend((scaled(32767.0) as i16).to_le_bytes()),
                Format::I24 => o.extend(&scaled(8_388_607.0).to_le_bytes()[..3]),
                Format::F32 => o.extend(c[i].to_le_bytes()),
            }
        }
    }
    if data_len & 1 == 1 {
        o.push(0);
    }
    if let Some((start, end)) = loop_points {
        o.extend(b"smpl");
        o.extend(60u32.to_le_bytes());
        let end = (end + 1).min(frames as u32);
        for v in [0u32, 0, (1e9 / rate as f64).round() as u32, 60, 0, 0, 0, 1, 0, 0, 0, start, end, 0, 0] {
            o.extend(v.to_le_bytes());
        }
    }
    o
}
