use super::*;
#[test]
fn engine_starts_and_plays_headless() {
    let mut e = Engine::new();
    eprintln!("{}", e.note);
    let insts = super::super::model::starter_instruments();
    let song = super::super::model::demo_roll(&insts);
    let rt = super::super::compile::Library::default().runtimes(&insts, &[], e.sample_rate);
    let comp = super::super::compile::compile_song(&song, &insts, &rt);
    e.shared.set_mix(&song);
    let p = SongPlayer::new(
        e.sample_rate as f32,
        comp.per_track(),
        comp.length,
        comp.loop_,
        comp.beat_len,
        e.shared.clone(),
        &PlayOpts { from: 0.0, looping: true, parallel: false, voices_per_track: 48, block: CAP, tail: 2.0 },
    );
    assert!(e.send(Cmd::Play(p)));
    std::thread::sleep(std::time::Duration::from_millis(700));
    let pos = e.shared.position();
    let cb = e.shared.callbacks.load(Ordering::Relaxed);
    let (pl, pr) = e.shared.peaks();
    eprintln!("pos {pos:.3}s callbacks {cb} peak {pl:.3}/{pr:.3}");
    assert!(e.playing());
    assert!(pos > 0.3 && pos < 1.2, "pos {pos}");
    assert!(cb > 5);
    assert!(pl.max(pr) > 0.01, "silence");
    assert!(e.send(Cmd::Stop));
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(!e.playing());
    e.collect_garbage();
}
