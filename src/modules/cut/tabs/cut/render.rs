use super::model::*;
use anyhow::Context as _;
use rayon::prelude::*;

pub struct Opts {
    pub w: u32,
    pub h: u32,
    pub at: Option<f32>,
    pub audio: bool,
    pub titles: bool,
    pub raw: Option<(usize, u8)>,
    pub dir: String,
}
#[derive(Debug)]
pub struct MaskJob {
    pub clip: usize,
    pub path: String,
    pub t0: f32,
    pub n: usize,
    pub w: u32,
    pub h: u32,
    pub masks: bool,
    pub fps: f32,
}
pub struct Graph {
    pub inputs: Vec<String>,
    pub filter: String,
    pub audio: bool,
    pub masks: Vec<MaskJob>,
    pub dur: f32,
}

fn f3(v: f32) -> String {
    format!("{v:.3}")
}
fn f4(v: f32) -> String {
    format!("{v:.4}")
}
pub fn chan(keys: &[Key], base: f32, get: impl Fn(&Xf) -> f32, t: &str) -> String {
    if keys.is_empty() {
        return f4(base);
    }
    let v: Vec<f32> = keys.iter().map(|k| get(&k.xf)).collect();
    if v.iter().all(|x| (x - v[0]).abs() < 1e-5) {
        return f4(v[0]);
    }
    let mut e = f4(v[v.len() - 1]);
    for i in (0..keys.len() - 1).rev() {
        let (t0, t1) = (keys[i].t, keys[i + 1].t);
        let u = format!("clip(({t}-{})/{},0,1)", f4(t0), f4((t1 - t0).max(1e-4)));
        let w = match keys[i].ease {
            1 => format!("{u}*{u}"),
            2 => format!("{u}*(2-{u})"),
            3 => format!("{u}*{u}*(3-2*{u})"),
            _ => u,
        };
        e = format!("if(lt({t},{}),{}+({})*{w},{e})", f4(t1), f4(v[i]), f4(v[i + 1] - v[i]));
    }
    format!("if(lt({t},{}),{},{e})", f4(keys[0].t), f4(v[0]))
}
pub fn fx_filter(fx: &Fx, px: f32, pw: u32, ph: u32) -> Option<String> {
    let a = fx.val(0);
    let s = |v: f32| f4(v);
    Some(match fx.kind.as_str() {
        "color" => {
            let (br, ct, sat, warm, tint) = (fx.val(0), fx.val(1), fx.val(2), fx.val(3), fx.val(4));
            let mut p = vec![];
            if br.abs() > 1e-3 || (ct - 1.0).abs() > 1e-3 || (sat - 1.0).abs() > 1e-3 {
                p.push(format!("eq=brightness={}:contrast={}:saturation={}", s(br), s(ct), s(sat)));
            }
            if warm.abs() > 1e-3 {
                p.push(format!(
                    "colortemperature=temperature={:.0}",
                    if warm > 0.0 { 6500.0 - 3500.0 * warm } else { 6500.0 - 5500.0 * warm }
                ));
            }
            if tint.abs() > 1e-3 {
                let g = s(-tint * 0.3);
                p.push(format!("colorbalance=gs={g}:gm={g}:gh={g}"));
            }
            if p.is_empty() {
                return None;
            }
            p.join(",")
        }
        "bw" => format!("hue=s={}", s(1.0 - a.clamp(0.0, 1.0))),
        "sepia" => {
            let k = a.clamp(0.0, 1.0);
            let m = [[0.393, 0.769, 0.189], [0.349, 0.686, 0.168], [0.272, 0.534, 0.131]];
            let n = ["r", "g", "b"];
            let mut p = vec![];
            for r in 0..3 {
                for c in 0..3 {
                    let id = if r == c { 1.0 } else { 0.0 };
                    p.push(format!("{}{}={}", n[r], n[c], s(id + (m[r][c] - id) * k)));
                }
            }
            format!("colorchannelmixer={}", p.join(":"))
        }
        "vintage" => "curves=preset=vintage".into(),
        "cross" => "curves=preset=cross_process".into(),
        "invert" => "negate".into(),
        "blur" => {
            if a * px < 0.1 {
                return None;
            }
            format!("gblur=sigma={}", s(a * px))
        }
        "sharpen" => format!("unsharp=5:5:{}:5:5:0", s(a.clamp(0.0, 3.0))),
        "vignette" => format!("vignette=angle={}", s(0.15 + a.clamp(0.0, 1.0) * 1.2)),
        "grain" => format!("noise=c0s={:.0}:c0f=t+u", a.clamp(0.0, 100.0)),
        "pixelate" => {
            let b = (a * px).round().max(2.0) as u32;
            format!("pixelize=w={b}:h={b}")
        }
        "posterize" => {
            let st = 256.0 / a.clamp(2.0, 32.0).round();
            let e = format!("floor(val/{0})*{0}", s(st));
            format!("lutrgb=r={e}:g={e}:b={e}")
        }
        "sketch" => "edgedetect=mode=colormix:high=0.15:low=0.05".into(),
        "mirror" => "hflip".into(),
        "rgbsplit" => {
            let d = (a * px).round() as i32;
            if d == 0 {
                return None;
            }
            format!("rgbashift=rh={}:bh={d}", -d)
        }
        "trails" => format!("lagfun=decay={}", s(a.clamp(0.0, 0.999))),
        "shake" => {
            let m = 0.04 * a.clamp(0.0, 1.0) + 0.001;
            let sp = fx.val(1).clamp(0.1, 5.0);
            format!(
                "crop=w=iw*{k}:h=ih*{k}:x='iw*{m}*(1+sin(t*{a1})*cos(t*{a2}))':y='ih*{m}*(1+cos(t*{a3})*sin(t*{a4}))',scale={pw}:{ph}",
                k = s(1.0 - 2.0 * m),
                m = s(m),
                a1 = s(37.0 * sp),
                a2 = s(23.0 * sp),
                a3 = s(41.0 * sp),
                a4 = s(19.0 * sp)
            )
        }
        _ => return None,
    })
}
fn atempo(mut sp: f32) -> Vec<String> {
    let mut v = vec![];
    while sp > 2.0 {
        v.push("atempo=2".to_string());
        sp /= 2.0;
    }
    while sp < 0.5 {
        v.push("atempo=0.5".to_string());
        sp /= 0.5;
    }
    if (sp - 1.0).abs() > 1e-3 {
        v.push(format!("atempo={}", f4(sp)));
    }
    v
}

type Run = Vec<(usize, f32, f32)>;
impl Doc {
    pub fn runs(&self, layer: u8) -> Vec<Run> {
        let mut out: Vec<Run> = vec![];
        for (i, s) in self.layer_order(layer) {
            let c = &self.clips[i];
            let join = out.last().and_then(|r| r.last()).and_then(|&(p, ps, _)| {
                let pc = &self.clips[p];
                let d = c.trans.as_ref()?.dur.min(0.9 * c.len.min(pc.len));
                (d > 0.02 && (s - (ps + pc.len)).abs() < 0.05).then_some(d)
            });
            match join {
                Some(d) => out.last_mut().unwrap().push((i, s, d)),
                None => out.push(vec![(i, s, 0.0)]),
            }
        }
        out
    }
    pub fn graph(&self, o: &Opts) -> anyhow::Result<Graph> {
        let (cw, ch) = (o.w.max(2) / 2 * 2, o.h.max(2) / 2 * 2);
        let fps = self.fps.max(1);
        let fr = fps as f32;
        let px = ch as f32 / 1080.0;
        let runs: Vec<Run> = (0..self.layers() as u8).flat_map(|l| self.runs(l)).collect();
        if runs.is_empty() {
            return Err(anyhow::anyhow!("Put at least one clip on a video track first"));
        }
        let total = runs.iter().flatten().map(|&(i, s, _)| s + self.clips[i].len).fold(self.end(), f32::max);
        let (w0, w1) = match o.at {
            None => (0.0, total),
            Some(t) => {
                let mut w0 = t;
                for r in &runs {
                    for &(_, s, d) in r.iter().skip(1) {
                        if t >= s && t < s + d {
                            w0 = w0.min(s);
                        }
                    }
                }
                (w0, t + 2.0 / fr)
            }
        };
        let (mut inputs, mut f, mut masks): (Vec<String>, Vec<String>, Vec<MaskJob>) = (vec![], vec![], vec![]);
        let mut n_in = 0usize;
        let mut add_input = |inputs: &mut Vec<String>, a: Vec<String>| {
            inputs.extend(a);
            n_in += 1;
            n_in - 1
        };
        f.push(format!(
            "color=c=black:s={cw}x{ch}:r={fps}:d={}{},format=yuv420p[base]",
            f3(w1 - w0),
            if w0 > 0.0 { format!(",setpts=PTS+{}/TB", f3(w0)) } else { String::new() }
        ));
        let mut cur = "base".to_string();
        let mut any = false;
        for (ri, run) in runs.iter().enumerate() {
            let ext = |j: usize| run.get(j + 1).map_or(0.0, |r| r.2);
            let inc: Vec<usize> = (0..run.len())
                .filter(|&j| {
                    let (i, s, _) = run[j];
                    s < w1 && s + self.clips[i].len + ext(j) > w0
                })
                .collect();
            if inc.is_empty() {
                continue;
            }
            any = true;
            let mut acc = String::new();
            let mut g0 = 0.0;
            for (n, &j) in inc.iter().enumerate() {
                let (i, s, d) = run[j];
                let c = &self.clips[i];
                let m = self.media.get(c.media).context("A clip points at a file that is no longer in the bin")?;
                let tau = (w0 - s).max(0.0);
                let full = c.len + ext(j);
                let l = (if n + 1 == inc.len() { full.min(w1 - s) } else { full } - tau).max(1.0 / fr);
                let raw = o.raw.filter(|r| r.0 == i).map_or(0, |r| r.1);
                let sp = c.speed();
                let span = l * sp;
                let (k, short) = if m.still {
                    (
                        add_input(
                            &mut inputs,
                            vec![
                                "-loop".into(),
                                "1".into(),
                                "-framerate".into(),
                                fps.to_string(),
                                "-t".into(),
                                f3(l),
                                "-i".into(),
                                m.path.clone(),
                            ],
                        ),
                        false,
                    )
                } else if !c.reverse {
                    let a = c.off + tau * sp;
                    (
                        add_input(&mut inputs, vec!["-ss".into(), f3(a), "-t".into(), f3(span), "-i".into(), m.path.clone()]),
                        m.dur <= 0.0 || a + span > m.dur - 0.01,
                    )
                } else {
                    let b = c.off + (c.len - tau) * sp;
                    let a = (b - span).max(0.0);
                    (
                        add_input(&mut inputs, vec!["-ss".into(), f3(a), "-t".into(), f3(b - a), "-i".into(), m.path.clone()]),
                        b - a < span - 0.01,
                    )
                };
                let (pw, ph) = self.fit(i, cw, ch);
                let known = m.vw > 0 && m.vh > 0;
                let mut ch_: Vec<String> = vec![];
                if c.reverse && !m.still {
                    ch_.push("reverse".into());
                }
                ch_.push(if (sp - 1.0).abs() > 1e-4 && !m.still {
                    format!("setpts=(PTS-STARTPTS)/{}+{}/TB", f4(sp), f3(tau))
                } else {
                    format!("setpts=PTS-STARTPTS+{}/TB", f3(tau))
                });
                ch_.push(format!("fps={fps}"));
                ch_.push(if known {
                    format!("scale={pw}:{ph},setsar=1")
                } else {
                    format!("scale={pw}:{ph}:force_original_aspect_ratio=decrease,pad={pw}:{ph}:-1:-1,setsar=1")
                });
                if short {
                    ch_.push(format!("tpad=stop_mode=clone:stop_duration={},trim=end={}", f3(l), f3(tau + l)));
                }
                for fx in c.fx.iter().filter(|x| x.on) {
                    if let Some(s) = fx_filter(fx, px, pw, ph) {
                        ch_.push(s);
                    }
                }
                ch_.push("format=yuva420p".into());
                if raw & 2 == 0 {
                    let kk = &c.key;
                    match kk.mode {
                        1 => {
                            let [r, g, b] = kk.color;
                            ch_.push(format!(
                                "chromakey=color=0x{r:02x}{g:02x}{b:02x}:similarity={}:blend={}",
                                f4(kk.sim.clamp(0.001, 1.0)),
                                f4(kk.blend.clamp(0.0, 1.0))
                            ));
                            if kk.spill > 0.01 && (g > r.max(b) || b > r.max(g)) {
                                ch_.push(format!(
                                    "despill=type={}:mix={}:expand={},format=yuva420p",
                                    if g > b { "green" } else { "blue" },
                                    f4(kk.spill.clamp(0.0, 1.0)),
                                    f4(kk.spill.clamp(0.0, 1.0) * 0.3)
                                ));
                            }
                        }
                        2 => ch_.push(format!(
                            "lumakey=threshold={}:tolerance={}:softness={}",
                            f4(kk.luma.clamp(0.0, 1.0)),
                            f4(kk.tol.clamp(0.0, 1.0)),
                            f4(kk.soft.clamp(0.0, 1.0))
                        )),
                        _ => {}
                    }
                }
                let crop_moves = c.crop_moves();
                let use_masks = raw & 4 == 0 && !c.masks.is_empty();
                if !crop_moves {
                    let cr = c.xf_at(0.0).crop;
                    let (w, h) = (pw as f32, ph as f32);
                    for (v, x, y, bw, bh) in [
                        (cr[0], 0.0, 0.0, cr[0] * w, h),
                        (cr[1], 0.0, 0.0, w, cr[1] * h),
                        (cr[2], w - cr[2] * w, 0.0, cr[2] * w, h),
                        (cr[3], 0.0, h - cr[3] * h, w, cr[3] * h),
                    ] {
                        if v > 0.001 {
                            ch_.push(format!(
                                "drawbox=x={:.0}:y={:.0}:w={:.0}:h={:.0}:color=black@0:t=fill:replace=1",
                                x,
                                y,
                                bw.ceil(),
                                bh.ceil()
                            ));
                        }
                    }
                }
                let mut tail: Vec<String> = vec![];
                if c.opacity < 0.999 {
                    tail.push(format!("lut=a=val*{}", f4(c.opacity.clamp(0.0, 1.0))));
                }
                let (fin, fout) = (c.fin.clamp(0.0, c.len), c.fout.clamp(0.0, c.len));
                if fin > 0.01 {
                    tail.push(format!("fade=t=in:st=0:d={}:alpha=1", f3(fin)));
                }
                if fout > 0.01 {
                    tail.push(format!("fade=t=out:st={}:d={}:alpha=1", f3(c.len - fout), f3(fout)));
                }
                if c.moves() && raw & 1 == 0 {
                    let (wp, hp) = (cw + 8, ch + 8);
                    let (cx, cy) = (wp as f32 * 0.5, hp as f32 * 0.5);
                    let t = format!("({}+in/{fps})", f3(tau));
                    let k = &c.keys;
                    let (sx, r, x, y) = (
                        chan(k, c.xf.s, |v| v.s, &t),
                        chan(k, c.xf.r.to_radians(), |v| v.r.to_radians(), &t),
                        chan(k, c.xf.x * cw as f32, |v| v.x * cw as f32, &t),
                        chan(k, c.xf.y * ch as f32, |v| v.y * ch as f32, &t),
                    );
                    let anim = [&sx, &r, &x, &y].iter().any(|e| e.contains('('));
                    let corner = |dx: f32, dy: f32| {
                        (
                            format!("'{}+({sx})*(cos({r})*{}-sin({r})*{})+({x})'", f4(cx), f4(dx), f4(dy)),
                            format!("'{}+({sx})*(sin({r})*{}+cos({r})*{})+({y})'", f4(cy), f4(dx), f4(dy)),
                        )
                    };
                    let p = [corner(-cx, -cy), corner(cx, -cy), corner(-cx, cy), corner(cx, cy)];
                    tail.push(format!("pad={wp}:{hp}:(ow-iw)/2:(oh-ih)/2:color=black@0,perspective=x0={}:y0={}:x1={}:y1={}:x2={}:y2={}:x3={}:y3={}:sense=destination:eval={},crop={cw}:{ch}:4:4", p[0].0, p[0].1, p[1].0, p[1].1, p[2].0, p[2].1, p[3].0, p[3].1, if anim { "frame" } else { "init" }));
                } else {
                    tail.push(format!("pad={cw}:{ch}:(ow-iw)/2:(oh-ih)/2:color=black@0"));
                }
                tail.push("format=yuva420p".into());
                if crop_moves || use_masks {
                    let mw = if o.at.is_some() { pw } else { pw.min(960) };
                    let mh = ((mw as f32 * ph as f32 / pw as f32 / 2.0).round() as u32 * 2).max(2);
                    let anim = crop_moves || (use_masks && c.masks.iter().any(|m| m.keys.len() > 1));
                    let nf = if anim { ((l * fr).ceil() as usize).max(1) } else { 1 };
                    let path = if nf == 1 { format!("{}/m{i}.png", o.dir) } else { format!("{}/m{i}_%05d.png", o.dir) };
                    let mk = add_input(
                        &mut inputs,
                        if nf == 1 {
                            vec![
                                "-loop".into(),
                                "1".into(),
                                "-framerate".into(),
                                fps.to_string(),
                                "-t".into(),
                                f3(l),
                                "-i".into(),
                                path.clone(),
                            ]
                        } else {
                            vec!["-framerate".into(), fps.to_string(), "-start_number".into(), "0".into(), "-i".into(), path.clone()]
                        },
                    );
                    masks.push(MaskJob { clip: i, path, t0: tau, n: nf, w: mw, h: mh, masks: use_masks, fps: fr });
                    f.push(format!("[{k}:v]{}[p{i}]", ch_.join(",")));
                    f.push(format!("[{mk}:v]setpts=PTS-STARTPTS+{}/TB,scale={pw}:{ph},format=gray[mg{i}]", f3(tau)));
                    f.push(format!("[p{i}]split[pa{i}][pb{i}];[pb{i}]alphaextract,format=gray[pl{i}];[pl{i}][mg{i}]blend=all_mode=multiply[am{i}];[pa{i}][am{i}]alphamerge,{}[c{i}]", tail.join(",")));
                } else {
                    ch_.extend(tail);
                    f.push(format!("[{k}:v]{}[c{i}]", ch_.join(",")));
                }
                if n == 0 {
                    acc = format!("c{i}");
                    g0 = s + tau;
                } else {
                    let kind =
                        c.trans.as_ref().map(|t| t.kind.as_str()).filter(|k| TRANSITIONS.iter().any(|t| t.0 == *k)).unwrap_or("fade");
                    f.push(format!("[{acc}][c{i}]xfade=transition={kind}:duration={}:offset={}[x{i}]", f3(d), f3((s - g0).max(0.0))));
                    acc = format!("x{i}");
                }
            }
            f.push(format!("[{acc}]setpts=PTS-STARTPTS+{}/TB[r{ri}]", f3(g0)));
            f.push(format!("[{cur}][r{ri}]overlay=0:0:eof_action=pass[o{ri}]"));
            cur = format!("o{ri}");
        }
        if !any {
            cur = "base".into();
        }
        let mut last = cur;
        for (k, a) in self.adjust.iter().enumerate().filter(|(_, a)| a.fx.on && a.len > 0.0) {
            let Some(effect) = fx_filter(&a.fx, px, cw, ch) else { continue };
            // split + overlay with enable=between(...) because not every ffmpeg filter has timeline support (crop does not).
            f.push(format!("[{last}]split[ja{k}][jb{k}];[jb{k}]{effect},scale={cw}:{ch}[jf{k}];[ja{k}][jf{k}]overlay=0:0:eof_action=pass:enable='between(t,{:.3},{:.3})'[j{k}]", a.start, a.start + a.len));
            last = format!("j{k}");
        }
        if o.titles {
            for (k, ti) in self.titles.iter().enumerate().filter(|(_, t)| !t.text.trim().is_empty()) {
                let text =
                    ti.text.replace('\\', "\\\\").replace('\'', "\u{2019}").replace(':', "\\:").replace('%', "\\%").replace('\n', " ");
                f.push(format!("[{last}]drawtext=text='{text}':fontcolor=white:fontsize={:.0}:borderw=3:bordercolor=black@0.7:x=(w-text_w)/2:y=(h-text_h)*{:.3}:enable='between(t,{:.3},{:.3})'[t{k}]", ti.size * ch as f32 / 1080.0, ti.y.clamp(0.0, 1.0), ti.start, ti.start + ti.len));
                last = format!("t{k}");
            }
        }
        f.push(format!(
            "[{last}]{}format=yuv420p[vout]",
            o.at.map_or(String::new(), |t| format!("trim=start={},", f3((t - 0.5 / fr).max(0.0))))
        ));
        let mut amix = String::new();
        let mut n_a = 0;
        if o.audio {
            let starts: Vec<(usize, f32)> = runs
                .iter()
                .flatten()
                .map(|&(i, s, _)| (i, s))
                .chain((0..self.clips.len()).filter(|i| self.clips[*i].track > 0).map(|i| (i, self.clips[i].start)))
                .collect();
            for (i, start) in starts {
                let c = &self.clips[i];
                let Some(m) = self.media.get(c.media) else { continue };
                if !m.audio || c.mute || m.still {
                    continue;
                }
                let sp = c.speed();
                let k = add_input(
                    &mut inputs,
                    vec!["-vn".into(), "-ss".into(), f3(c.off), "-t".into(), f3(c.len * sp), "-i".into(), m.path.clone()],
                );
                let mut a = vec!["asetpts=PTS-STARTPTS".to_string()];
                if c.reverse {
                    a.push("areverse".into());
                }
                a.extend(atempo(sp));
                a.push(format!("volume={:.2}", c.vol.max(0.0)));
                let (fin, fout) = (c.fin.clamp(0.0, c.len), c.fout.clamp(0.0, c.len));
                if fin > 0.01 {
                    a.push(format!("afade=t=in:st=0:d={}", f3(fin)));
                }
                if fout > 0.01 {
                    a.push(format!("afade=t=out:st={}:d={}", f3(c.len - fout), f3(fout)));
                }
                a.push(format!("adelay={}:all=1", (start * 1000.0).round() as i64));
                f.push(format!("[{k}:a]{}[a{i}]", a.join(",")));
                amix += &format!("[a{i}]");
                n_a += 1;
            }
            if n_a > 0 {
                f.push(format!("{amix}amix=inputs={n_a}:normalize=0:duration=longest[aout]"));
            }
        }
        Ok(Graph { inputs, filter: f.join(";"), audio: n_a > 0, masks, dur: total })
    }
    pub fn export_plan(&self, out: &str, dir: &str) -> anyhow::Result<(Vec<String>, Vec<MaskJob>)> {
        let g = self.graph(&Opts { w: self.w, h: self.h, at: None, audio: true, titles: true, raw: None, dir: dir.into() })?;
        let mut args: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error"].map(String::from).to_vec();
        args.extend(g.inputs);
        args.extend(["-filter_complex".into(), g.filter, "-map".into(), "[vout]".into()]);
        if g.audio {
            args.extend(["-map", "[aout]", "-c:a", "aac", "-b:a", "192k"].map(String::from));
        }
        args.extend([
            "-c:v".into(),
            "libx264".into(),
            "-crf".into(),
            "19".into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
            "-r".into(),
            self.fps.max(1).to_string(),
            "-movflags".into(),
            "+faststart".into(),
            "-t".into(),
            f3(g.dur),
            out.into(),
        ]);
        Ok((args, g.masks))
    }
    #[cfg(test)]
    pub fn ffmpeg_args(&self, out: &str) -> anyhow::Result<Vec<String>> {
        Ok(self.export_plan(out, &mask_dir("export"))?.0)
    }
    pub fn preview_plan(&self, t: f32, w: u32, raw: Option<(usize, u8)>, dir: &str) -> anyhow::Result<(Vec<String>, Vec<MaskJob>)> {
        let h = ((w as f32 * self.h as f32 / self.w.max(1) as f32 / 2.0).round() as u32 * 2).max(2);
        let g = self.graph(&Opts { w, h, at: Some(t), audio: false, titles: false, raw, dir: dir.into() })?;
        let mut args: Vec<String> = ["-v", "error"].map(String::from).to_vec();
        args.extend(g.inputs);
        args.extend(
            ["-filter_complex", &g.filter, "-map", "[vout]", "-frames:v", "1", "-f", "image2pipe", "-vcodec", "png", "-"].map(String::from),
        );
        Ok((args, g.masks))
    }
    pub fn play_plan(&self, from: f32, w: u32, h: u32, dir: &str) -> anyhow::Result<(Vec<String>, Option<Vec<String>>, Vec<MaskJob>)> {
        let base = |g: &Graph| {
            let mut a: Vec<String> = ["-v", "error"].map(String::from).to_vec();
            a.extend(g.inputs.clone());
            a.extend(["-filter_complex".into(), g.filter.clone()]);
            a
        };
        let g = self.graph(&Opts { w, h, at: None, audio: false, titles: false, raw: None, dir: dir.into() })?;
        let mut video = base(&g);
        video.extend([
            "-map".into(),
            "[vout]".into(),
            "-ss".into(),
            f3(from),
            "-t".into(),
            f3((g.dur - from).max(0.05)),
            "-r".into(),
            self.fps.max(1).to_string(),
            "-f".into(),
            "rawvideo".into(),
            "-pix_fmt".into(),
            "rgba".into(),
            "-".into(),
        ]);
        let a = self.graph(&Opts { w: 64, h: 36, at: None, audio: true, titles: false, raw: None, dir: dir.into() })?;
        let sound = a.audio.then(|| {
            let mut s = base(&a);
            s.extend([
                "-map".into(),
                "[aout]".into(),
                "-ss".into(),
                f3(from),
                "-ac".into(),
                "1".into(),
                "-ar".into(),
                "48000".into(),
                "-f".into(),
                "f32le".into(),
                "-".into(),
                "-map".into(),
                "[vout]".into(),
                "-t".into(),
                "0.04".into(),
                "-f".into(),
                "null".into(),
                "-".into(),
            ]);
            s
        });
        Ok((video, sound, g.masks))
    }
    pub fn write_masks(&self, jobs: &[MaskJob]) -> anyhow::Result<()> {
        for j in jobs {
            let Some(c) = self.clips.get(j.clip) else { continue };
            if let Some(d) = std::path::Path::new(&j.path).parent() {
                std::fs::create_dir_all(d).map_err(|e| anyhow::anyhow!("Could not make a folder for masks: {e}"))?;
            }
            (0..j.n).into_par_iter().try_for_each(|n| {
                let px = mask_alpha(c, j.t0 + n as f32 / j.fps, j.w, j.h, j.masks);
                let p = if j.n == 1 { j.path.clone() } else { j.path.replace("%05d", &format!("{n:05}")) };
                image::GrayImage::from_raw(j.w, j.h, px)
                    .ok_or("bad mask size".to_string())
                    .map_err(anyhow::Error::msg)?
                    .save(&p)
                    .map_err(|e| anyhow::anyhow!("Could not write a mask picture: {e}"))
            })?;
        }
        Ok(())
    }
}
pub fn mask_dir(what: &str) -> String {
    std::env::temp_dir().join(format!("kiln-cut-{what}-{}", std::process::id())).display().to_string()
}
fn cover(poly: &[[f32; 2]], x: f32, y: f32, f: f32) -> f32 {
    if poly.len() < 3 {
        return 0.0;
    }
    let (mut inside, mut d) = (false, f32::MAX);
    let n = poly.len();
    for a in 0..n {
        let (p, q) = (poly[a], poly[(a + 1) % n]);
        if (p[1] > y) != (q[1] > y) && x < (q[0] - p[0]) * (y - p[1]) / (q[1] - p[1]) + p[0] {
            inside = !inside;
        }
        let (ex, ey) = (q[0] - p[0], q[1] - p[1]);
        let l2 = ex * ex + ey * ey;
        let u = if l2 > 0.0 { (((x - p[0]) * ex + (y - p[1]) * ey) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let (dx, dy) = (x - p[0] - u * ex, y - p[1] - u * ey);
        d = d.min(dx * dx + dy * dy);
    }
    let sd = if inside { d.sqrt() } else { -d.sqrt() };
    ((sd + f * 0.5) / f).clamp(0.0, 1.0)
}
pub fn mask_alpha(c: &Clip, t: f32, w: u32, h: u32, masks: bool) -> Vec<u8> {
    let (wf, hf) = (w as f32, h as f32);
    let shapes: Vec<(Vec<[f32; 2]>, f32, bool)> = if masks {
        c.masks
            .iter()
            .map(|m| {
                (
                    Mask::poly(m.shape, &m.pts_at(t)).into_iter().map(|p| [p[0] * wf, p[1] * hf]).collect(),
                    (m.feather * hf).max(0.75),
                    m.invert,
                )
            })
            .collect()
    } else {
        vec![]
    };
    let any_normal = shapes.iter().any(|s| !s.2);
    let cr = if c.crop_moves() { c.xf_at(t).crop } else { [0.0; 4] };
    let crop = [cr[0] * wf, cr[1] * hf, wf - cr[2] * wf, hf - cr[3] * hf];
    let mut out = vec![0u8; (w * h) as usize];
    out.par_chunks_mut(w as usize).enumerate().for_each(|(y, row)| {
        let yc = y as f32 + 0.5;
        for (x, o) in row.iter_mut().enumerate() {
            let xc = x as f32 + 0.5;
            let mut a = if any_normal { shapes.iter().filter(|s| !s.2).map(|s| cover(&s.0, xc, yc, s.1)).fold(0.0, f32::max) } else { 1.0 };
            for s in shapes.iter().filter(|s| s.2) {
                a *= 1.0 - cover(&s.0, xc, yc, s.1);
            }
            a *= (xc - crop[0] + 0.5).clamp(0.0, 1.0)
                * (crop[2] - xc + 0.5).clamp(0.0, 1.0)
                * (yc - crop[1] + 0.5).clamp(0.0, 1.0)
                * (crop[3] - yc + 0.5).clamp(0.0, 1.0);
            *o = (a * 255.0).round() as u8;
        }
    });
    out
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/cut/tabs/cut/render/tests.rs"]
mod tests;
