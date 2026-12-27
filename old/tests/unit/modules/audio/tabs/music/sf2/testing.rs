pub struct ZoneSpec {
    pub pcm: Vec<i16>,
    pub rate: u32,
    pub root: u8,
    pub key_lo: u8,
    pub key_hi: u8,
    pub looped: Option<(usize, usize)>,
    pub attack: Option<f32>,
    pub release: Option<f32>,
}
pub struct PresetSpec {
    pub name: String,
    pub bank: u16,
    pub preset: u16,
    pub zones: Vec<ZoneSpec>,
}
fn chunk(id: &str, data: &[u8]) -> Vec<u8> {
    let mut o = id.as_bytes().to_vec();
    o.extend((data.len() as u32).to_le_bytes());
    o.extend(data);
    if data.len() & 1 == 1 {
        o.push(0);
    }
    o
}
fn list(ty: &str, parts: Vec<Vec<u8>>) -> Vec<u8> {
    let mut d = ty.as_bytes().to_vec();
    for p in parts {
        d.extend(p);
    }
    chunk("LIST", &d)
}
fn name20(s: &str) -> Vec<u8> {
    let mut b = vec![0u8; 20];
    for (i, c) in s.bytes().take(19).enumerate() {
        b[i] = c;
    }
    b
}
fn gn(v: &mut Vec<u8>, op: u16, lo: u8, hi: u8) {
    v.extend(op.to_le_bytes());
    v.push(lo);
    v.push(hi);
}
fn gens(v: &mut Vec<u8>, op: u16, s: i16) {
    v.extend(op.to_le_bytes());
    v.extend(s.to_le_bytes());
}
pub fn build(presets: &[PresetSpec]) -> Vec<u8> {
    let (mut smpl, mut shdr, mut inst, mut ibag, mut igen, mut pbag, mut pgen, mut phdr) =
        (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    let (mut cursor, mut n_ibag, mut n_shdr, mut n_pbag) = (0u32, 0u16, 0u16, 0u16);
    for (pi, p) in presets.iter().enumerate() {
        inst.extend(name20(&format!("{} inst", p.name)));
        inst.extend(n_ibag.to_le_bytes());
        for z in &p.zones {
            let n = z.pcm.len() as u32;
            let start = cursor;
            for s in &z.pcm {
                smpl.extend(s.to_le_bytes());
            }
            smpl.extend(vec![0u8; 92]);
            cursor += n + 46;
            let (ls, le) = z.looped.map_or((start, start + n - 1), |(a, b)| (start + a as u32, start + b as u32));
            shdr.extend(name20("s"));
            for v in [start, start + n, ls, le, z.rate] {
                shdr.extend(v.to_le_bytes());
            }
            shdr.push(z.root);
            shdr.push(0);
            shdr.extend(0u16.to_le_bytes());
            shdr.extend(1u16.to_le_bytes());
            let sid = n_shdr;
            n_shdr += 1;
            ibag.extend((igen.len() as u16 / 4).to_le_bytes());
            ibag.extend(0u16.to_le_bytes());
            n_ibag += 1;
            gn(&mut igen, 43, z.key_lo, z.key_hi);
            if let Some(a) = z.attack {
                gens(&mut igen, 34, (1200.0 * a.max(0.001).log2()).round() as i16);
            }
            if let Some(r) = z.release {
                gens(&mut igen, 38, (1200.0 * r.max(0.001).log2()).round() as i16);
            }
            if z.looped.is_some() {
                gens(&mut igen, 54, 1);
            }
            gens(&mut igen, 53, sid as i16);
        }
        pbag.extend((pgen.len() as u16 / 4).to_le_bytes());
        pbag.extend(0u16.to_le_bytes());
        n_pbag += 1;
        gens(&mut pgen, 41, pi as i16);
        phdr.extend(name20(&p.name));
        phdr.extend(p.preset.to_le_bytes());
        phdr.extend(p.bank.to_le_bytes());
        phdr.extend((n_pbag - 1).to_le_bytes());
        phdr.extend([0u8; 12]);
    }
    shdr.extend(name20("EOS"));
    shdr.extend([0u8; 26]);
    inst.extend(name20("EOI"));
    inst.extend(n_ibag.to_le_bytes());
    ibag.extend((igen.len() as u16 / 4).to_le_bytes());
    ibag.extend(0u16.to_le_bytes());
    gn(&mut igen, 0, 0, 0);
    pbag.extend((pgen.len() as u16 / 4).to_le_bytes());
    pbag.extend(0u16.to_le_bytes());
    gn(&mut pgen, 0, 0, 0);
    phdr.extend(name20("EOP"));
    phdr.extend([0u8; 4]);
    phdr.extend((n_pbag).to_le_bytes());
    phdr.extend([0u8; 12]);
    let info = list("INFO", vec![chunk("ifil", &[2, 0, 1, 0]), chunk("isng", b"EMU8000\0\0"), chunk("INAM", b"KILN test\0\0")]);
    let sdta = list("sdta", vec![chunk("smpl", &smpl)]);
    let pdta = list(
        "pdta",
        vec![
            chunk("phdr", &phdr),
            chunk("pbag", &pbag),
            chunk("pmod", &[0; 10]),
            chunk("pgen", &pgen),
            chunk("inst", &inst),
            chunk("ibag", &ibag),
            chunk("imod", &[0; 10]),
            chunk("igen", &igen),
            chunk("shdr", &shdr),
        ],
    );
    let mut body = b"sfbk".to_vec();
    body.extend(info);
    body.extend(sdta);
    body.extend(pdta);
    let mut out = b"RIFF".to_vec();
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}
pub fn sine_font() -> Vec<u8> {
    let sine: Vec<i16> = (0..441).map(|i| ((i as f32 / 441.0 * std::f32::consts::TAU * 4.0).sin() * 16000.0) as i16).collect();
    build(&[
        PresetSpec {
            name: "Sine Pad".into(),
            bank: 0,
            preset: 5,
            zones: vec![ZoneSpec {
                pcm: sine.clone(),
                rate: 44100,
                root: 69,
                key_lo: 0,
                key_hi: 127,
                looped: Some((0, 440)),
                attack: Some(0.01),
                release: Some(0.2),
            }],
        },
        PresetSpec {
            name: "Split".into(),
            bank: 0,
            preset: 6,
            zones: vec![
                ZoneSpec {
                    pcm: sine.clone(),
                    rate: 44100,
                    root: 48,
                    key_lo: 0,
                    key_hi: 59,
                    looped: Some((0, 440)),
                    attack: None,
                    release: None,
                },
                ZoneSpec { pcm: sine, rate: 44100, root: 72, key_lo: 60, key_hi: 127, looped: None, attack: None, release: None },
            ],
        },
    ])
}
