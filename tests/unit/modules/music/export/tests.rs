use super::*;
fn rt(insts: &[Instrument]) -> Vec<Arc<InstRt>> {
    Library::default().runtimes(insts, &[], 44100)
}
fn stats(ch: &[Vec<f32>]) -> (f32, bool) {
    let mut pk = 0f32;
    let mut fin = true;
    for c in ch {
        for x in c {
            fin &= x.is_finite();
            pk = pk.max(x.abs());
        }
    }
    (pk, fin)
}

#[test]
fn renders_both_demo_songs() {
    let insts = starter_instruments();
    let r = rt(&insts);
    for s in [demo_tracker(&insts), demo_roll(&insts)] {
        let t = std::time::Instant::now();
        let out = render_song(&s, &insts, &r, &RenderOpts { normalize: false, ..Default::default() }, None);
        let dt = t.elapsed().as_secs_f64();
        let (pk, fin) = stats(&out.channels);
        eprintln!("{}: {:.1}s audio in {:.2}s ({:.0}x realtime), peak {pk:.3}", s.name, out.seconds, dt, out.seconds / dt);
        assert!(fin, "NaN/inf");
        assert!(pk > 0.05 && pk <= 1.0, "peak {pk}");
        assert_eq!(out.channels[0].len(), out.channels[1].len());
        let raw = raw_song(&s, &insts);
        assert!((out.seconds - (raw.length + 2.0)).abs() < 0.01, "len {} vs {}", out.seconds, raw.length + 2.0);
        assert!(out.seconds / dt > 3.0, "slower than 3x realtime");
    }
}
#[test]
fn normalize_hits_target() {
    let insts = starter_instruments();
    let s = demo_roll(&insts);
    let o = render_song(&s, &insts, &rt(&insts), &RenderOpts::default(), None);
    let (pk, _) = stats(&o.channels);
    assert!((pk - 0.95).abs() < 1e-4, "{pk}");
}
#[test]
fn parallel_equals_serial() {
    let insts = starter_instruments();
    let s = demo_roll(&insts);
    let r = rt(&insts);
    let comp = compile_song(&s, &insts, &r);
    let go = |par: bool| {
        let sh = Shared::new();
        sh.set_mix(&s);
        let mut p = SongPlayer::new(
            44100.0,
            comp.per_track(),
            comp.length,
            None,
            comp.beat_len,
            sh,
            &PlayOpts { from: 0.0, looping: false, parallel: par, voices_per_track: 64, block: 4096, tail: 0.0 },
        );
        let (mut l, mut rr) = (vec![0f32; 4096 * 8], vec![0f32; 4096 * 8]);
        for b in 0..8 {
            p.render(&mut l[b * 4096..(b + 1) * 4096], &mut rr[b * 4096..(b + 1) * 4096]);
        }
        l
    };
    assert_eq!(go(true), go(false));
}
#[test]
fn block_size_independent() {
    let insts = starter_instruments();
    let s = demo_roll(&insts);
    let r = rt(&insts);
    let comp = compile_song(&s, &insts, &r);
    let go = |blk: usize| {
        let sh = Shared::new();
        sh.set_mix(&s);
        let mut p = SongPlayer::new(
            44100.0,
            comp.per_track(),
            comp.length,
            None,
            comp.beat_len,
            sh,
            &PlayOpts { from: 0.0, looping: false, parallel: false, voices_per_track: 64, block: 4096, tail: 0.0 },
        );
        let mut out = vec![0f32; 4096 * 4];
        let mut o = 0;
        while o < out.len() {
            let mut r2 = vec![0f32; blk];
            p.render(&mut out[o..o + blk], &mut r2);
            o += blk;
        }
        out
    };
    let a = go(4096);
    let b = go(64);
    let d = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).fold(0f32, f32::max);
    assert!(d < 1e-3, "max diff {d}");
}
#[test]
fn loop_trim_length_and_points() {
    let insts = starter_instruments();
    let s = demo_roll(&insts);
    let o = render_song(&s, &insts, &rt(&insts), &RenderOpts { loop_trim: true, normalize: false, ..Default::default() }, None);
    let l = 32.0 * 60.0 / 104.0;
    assert!((o.seconds - l).abs() < 0.001, "{} vs {l}", o.seconds);
    assert_eq!(o.loop_.unwrap().1 as usize, o.channels[0].len() - 1);
    let (pk, fin) = stats(&o.channels);
    assert!(fin && pk > 0.05);
}
#[test]
fn every_instrument_type_makes_sound() {
    let sf = super::super::sf2::testing::sine_font();
    let mut lib = Library::default();
    let h = lib.add_bytes(sf);
    let mut insts = starter_instruments();
    let mut sf2 = default_inst(InstType::Sf2, None);
    sf2.p.hash = Some(h);
    sf2.p.preset = 0;
    insts.push(sf2);
    let wav = encode_wav(&[(0..4410).map(|i| (i as f32 * 0.2).sin() * 0.6).collect()], 44100, None, 16);
    let wh = lib.add_bytes(wav);
    let mut smp = default_inst(InstType::Sample, None);
    smp.p.hash = Some(wh);
    insts.push(smp);
    let sfxl = starter_sfx();
    let mut sx = default_inst(InstType::Sfx, None);
    sx.p.sfx = Some(sfxl[0].id.clone());
    insts.push(sx);
    let rts = lib.runtimes(&insts, &sfxl, 44100);
    for (k, inst) in insts.iter().enumerate() {
        let mut s = new_roll_song("t", &inst.id);
        let note = if inst.ty == InstType::Drums { 36 } else { 69 };
        s.roll.as_mut().unwrap().tracks[0].notes.push(Note { t: 0.0, d: 1.0, p: note, v: 110.0 });
        let o = render_song(&s, &insts, &rts, &RenderOpts { normalize: false, tail: 0.5, ..Default::default() }, None);
        let (pk, fin) = stats(&o.channels);
        assert!(fin, "{:?} produced NaN", inst.ty);
        assert!(pk > 0.01, "{:?} (#{k}) silent, peak {pk}", inst.ty);
        assert!(pk <= 1.0);
    }
}
#[test]
fn sf2_pitch_tracks_note() {
    let mut lib = Library::default();
    let h = lib.add_bytes(super::super::sf2::testing::sine_font());
    let mut i = default_inst(InstType::Sf2, None);
    i.p.hash = Some(h);
    let insts = vec![i];
    let rts = lib.runtimes(&insts, &[], 44100);
    let zc = |note: i32| {
        let mut s = new_roll_song("t", &insts[0].id);
        s.roll.as_mut().unwrap().tracks[0].notes.push(Note { t: 0.0, d: 1.0, p: note, v: 110.0 });
        s.master.reverb.on = false;
        s.master.delay.on = false;
        let o = render_song(&s, &insts, &rts, &RenderOpts { normalize: false, tail: 0.0, ..Default::default() }, None);
        let x = &o.channels[0][4410..4410 + 22050];
        x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
    };
    let (a, b) = (zc(69), zc(81));
    assert!(a > 50, "{a}");
    let ratio = b as f32 / a as f32;
    assert!((ratio - 2.0).abs() < 0.1, "octave ratio {ratio} ({a} -> {b})");
}
#[test]
fn wav_header_and_loop_chunk() {
    let w = encode_wav(&[vec![0.5; 100], vec![-0.5; 100]], 48000, Some((10, 99)), 16);
    assert_eq!(&w[0..4], b"RIFF");
    assert_eq!(&w[8..12], b"WAVE");
    assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize, w.len() - 8);
    assert_eq!(u16::from_le_bytes(w[22..24].try_into().unwrap()), 2);
    assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 48000);
    assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 400);
    assert_eq!(i16::from_le_bytes(w[44..46].try_into().unwrap()), 16384);
    assert_eq!(i16::from_le_bytes(w[46..48].try_into().unwrap()), -16384);
    let sm = 44 + 400;
    assert_eq!(&w[sm..sm + 4], b"smpl");
    assert_eq!(u32::from_le_bytes(w[sm + 4..sm + 8].try_into().unwrap()), 60);
    assert_eq!(u32::from_le_bytes(w[sm + 8 + 44..sm + 8 + 48].try_into().unwrap()), 10);
    assert_eq!(u32::from_le_bytes(w[sm + 8 + 48..sm + 8 + 52].try_into().unwrap()), 100);
}

fn parse_midi(b: &[u8]) -> (u16, u16, u16, Vec<Vec<(u32, u8, u8, u8)>>) {
    assert_eq!(&b[0..4], b"MThd");
    let fmt = u16::from_be_bytes([b[8], b[9]]);
    let n = u16::from_be_bytes([b[10], b[11]]);
    let ppq = u16::from_be_bytes([b[12], b[13]]);
    let mut o = 14;
    let mut tracks = vec![];
    for _ in 0..n {
        assert_eq!(&b[o..o + 4], b"MTrk");
        let len = u32::from_be_bytes([b[o + 4], b[o + 5], b[o + 6], b[o + 7]]) as usize;
        o += 8;
        let end = o + len;
        let mut t = 0u32;
        let mut ev = vec![];
        let mut run = 0u8;
        while o < end {
            let mut d = 0u32;
            loop {
                let c = b[o];
                o += 1;
                d = (d << 7) | (c & 0x7f) as u32;
                if c & 0x80 == 0 {
                    break;
                }
            }
            t += d;
            if b[o] == 0xFF {
                let ty = b[o + 1];
                let l = b[o + 2] as usize;
                ev.push((t, 0xFF, ty, l as u8));
                o += 3 + l;
            } else {
                let mut st = b[o];
                if st & 0x80 != 0 {
                    run = st;
                    o += 1;
                } else {
                    st = run;
                }
                let two = !matches!(st & 0xF0, 0xC0 | 0xD0);
                ev.push((t, st, b[o], if two { b[o + 1] } else { 0 }));
                o += if two { 2 } else { 1 };
            }
        }
        tracks.push(ev);
    }
    (fmt, n, ppq, tracks)
}
#[test]
fn midi_parses_back() {
    let insts = starter_instruments();
    let s = demo_roll(&insts);
    let m = encode_midi(&s, &insts);
    let (fmt, n, ppq, tracks) = parse_midi(&m);
    assert_eq!((fmt, n, ppq), (1, 5, 480));
    assert!(tracks[0].iter().any(|e| e.1 == 0xFF && e.2 == 0x51));
    let r = s.roll.as_ref().unwrap();
    for (ti, tr) in r.tracks.iter().enumerate() {
        let t = &tracks[ti + 1];
        let ons: Vec<_> = t.iter().filter(|e| e.1 & 0xF0 == 0x90).collect();
        let offs = t.iter().filter(|e| e.1 & 0xF0 == 0x80).count();
        assert_eq!(ons.len(), tr.notes.len(), "{}", tr.name);
        assert_eq!(offs, ons.len());
        let mut want: Vec<(u32, i32)> = tr.notes.iter().map(|n| ((n.t * 480.0).round() as u32, n.p)).collect();
        want.sort();
        let mut got: Vec<(u32, i32)> = ons.iter().map(|e| (e.0, e.2 as i32)).collect();
        got.sort();
        assert_eq!(want, got);
        let ch = t.iter().find(|e| e.1 & 0xF0 == 0x90).unwrap().1 & 0x0F;
        if tr.name == "Drums" {
            assert_eq!(ch, 9);
        } else {
            assert_ne!(ch, 9);
        }
    }
    let tr = demo_tracker(&insts);
    let m2 = encode_midi(&tr, &insts);
    let (_, n2, _, t2) = parse_midi(&m2);
    assert!(n2 >= 4);
    assert!(t2.iter().skip(1).any(|t| t.iter().any(|e| e.1 & 0xF0 == 0x90)));
}
#[test]
fn vlq_values() {
    assert_eq!(vlq(0), vec![0]);
    assert_eq!(vlq(127), vec![127]);
    assert_eq!(vlq(128), vec![0x81, 0]);
    assert_eq!(vlq(480), vec![0x83, 0x60]);
    assert_eq!(vlq(0x0FFFFFFF), vec![0xFF, 0xFF, 0xFF, 0x7F]);
}
#[test]
fn sfx_wav_is_valid() {
    let w = sfx_wav(&sfx::preset("laser", 5));
    assert_eq!(&w[0..4], b"RIFF");
    assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize, w.len() - 44);
}
