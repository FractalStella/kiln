use super::model::*;
use eframe::egui::{self, Align2, Color32, FontId, Key, Rect, Sense, Stroke, pos2, vec2};

pub const RH: f32 = 18.0;
const ROWW: f32 = 44.0;
const HEAD: f32 = 22.0;
pub const FX_HELP: [(&str, &str); 11] = [
    ("0xy", "Arpeggio: note, +x, +y semitones (fast cycle)"),
    ("1xx", "Slide up (1/16 semitone per tick)"),
    ("2xx", "Slide down"),
    ("4xy", "Vibrato: speed x, depth y"),
    ("Axy", "Volume slide: x up / y down"),
    ("Cxx", "Set volume 00-40 (hex)"),
    ("Bxx", "Jump to order position xx"),
    ("Dxx", "Pattern break: next pattern, row xx"),
    ("Fxx", "Tempo: xx>=20 sets BPM, xx<20 sets rows per beat"),
    ("Qxx", "Delay note by xx ticks (6 per row)"),
    ("Sxx", "Cut note after xx ticks"),
];
const FX_ALLOWED: &str = "0124ABCDFQS";
const SUB_X: [f32; 8] = [0.0, 4.0, 5.0, 7.0, 8.0, 10.0, 11.0, 12.0];
const SUB_W: [f32; 8] = [3.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];

pub fn note_key(k: Key) -> Option<i32> {
    use Key::*;
    Some(match k {
        Z => 0,
        S => 1,
        X => 2,
        D => 3,
        C => 4,
        V => 5,
        G => 6,
        B => 7,
        H => 8,
        N => 9,
        J => 10,
        M => 11,
        Comma => 12,
        L => 13,
        Q => 12,
        Num2 => 13,
        W => 14,
        Num3 => 15,
        E => 16,
        R => 17,
        Num5 => 18,
        T => 19,
        Num6 => 20,
        Y => 21,
        Num7 => 22,
        U => 23,
        I => 24,
        Num9 => 25,
        O => 26,
        Num0 => 27,
        P => 28,
        _ => return None,
    })
}
fn hex_key(k: Key) -> Option<u8> {
    use Key::*;
    Some(match k {
        Num0 => 0,
        Num1 => 1,
        Num2 => 2,
        Num3 => 3,
        Num4 => 4,
        Num5 => 5,
        Num6 => 6,
        Num7 => 7,
        Num8 => 8,
        Num9 => 9,
        A => 10,
        B => 11,
        C => 12,
        D => 13,
        E => 14,
        F => 15,
        _ => return None,
    })
}
fn fx_key(k: Key) -> Option<char> {
    let n = format!("{k:?}");
    let n = n.strip_prefix("Num").unwrap_or(&n).to_string();
    let c = n.chars().next()?;
    if n.len() == 1 && FX_ALLOWED.contains(c) { Some(c) } else { None }
}
fn hex2(n: usize) -> String {
    format!("{n:02X}")
}

#[derive(Default)]
pub struct Out {
    pub commit: bool,
    pub mix: bool,
    pub audition: Option<(usize, i32)>,
    pub play_row: Option<(usize, usize)>,
    pub toggle_play: bool,
}
pub struct TrackerUi {
    pub ord: usize,
    pub row: usize,
    pub ch: usize,
    pub sub: usize,
    pub octave: i32,
    pub step: usize,
    pub cur_inst: usize,
    pub scroll_to: bool,
    last_play_ord: Option<usize>,
}
impl Default for TrackerUi {
    fn default() -> Self {
        Self { ord: 0, row: 0, ch: 0, sub: 0, octave: 4, step: 1, cur_inst: 0, scroll_to: false, last_play_ord: None }
    }
}

impl TrackerUi {
    pub fn clamp(&mut self, t: &TrackerData) {
        self.ord = self.ord.min(t.order.len().saturating_sub(1));
        self.ch = self.ch.min(t.chan.len().saturating_sub(1));
        if let Some(p) = t.order.get(self.ord).and_then(|&o| t.patterns.get(o)) {
            self.row = self.row.min(p.rows.saturating_sub(1));
        }
    }
    fn pat<'a>(&self, t: &'a TrackerData) -> Option<&'a Pattern> {
        t.patterns.get(*t.order.get(self.ord)?)
    }
    fn mv(&mut self, t: &TrackerData, dr: i32) {
        let rows = self.pat(t).map_or(64, |p| p.rows) as i32;
        let mut r = self.row as i32 + dr;
        if r < 0 {
            if self.ord > 0 {
                self.ord -= 1;
                r = self.pat(t).map_or(64, |p| p.rows) as i32 - 1;
            } else {
                r = 0;
            }
        } else if r >= rows {
            if self.ord + 1 < t.order.len() {
                self.ord += 1;
                r = 0;
            } else {
                r = rows - 1;
            }
        }
        self.row = r.max(0) as usize;
        self.scroll_to = true;
    }
    pub fn play_from_cursor(&self) -> (usize, usize) {
        (self.ord, self.row)
    }
}

fn sanitize(t: &mut TrackerData) {
    if t.chan.is_empty() {
        t.chan.push(Mix::default());
    }
    if t.patterns.is_empty() {
        t.patterns.push(Pattern::blank(64, t.chan.len()));
    }
    if t.order.is_empty() {
        t.order.push(0);
    }
    let np = t.patterns.len();
    for o in t.order.iter_mut() {
        if *o >= np {
            *o = np - 1;
        }
    }
}
fn cell_mut<'a>(st: &TrackerUi, t: &'a mut TrackerData) -> Option<&'a mut Cell> {
    let pi = *t.order.get(st.ord)?;
    t.patterns.get_mut(pi)?.ch.get_mut(st.ch)?.get_mut(st.row)
}
fn set_nibble(cur: u32, hi: bool, d: u32, max: u32) -> u32 {
    let (mut h, mut l) = ((cur >> 4) & 15, cur & 15);
    if hi {
        h = d
    } else {
        l = d
    }
    ((h << 4) | l).min(max)
}

pub fn show(
    ui: &mut egui::Ui,
    id: egui::Id,
    st: &mut TrackerUi,
    song: &mut Song,
    n_insts: usize,
    inst_names: &[String],
    play: Option<(usize, usize)>,
    out: &mut Out,
) {
    let Some(t) = song.tr.as_mut() else { return };
    sanitize(t);
    for p in t.patterns.iter_mut() {
        p.fit(t.chan.len());
    }
    st.clamp(t);
    let font = FontId::monospace(crate::theme::text::BODY);
    let cw = ui.painter().layout_no_wrap("0".into(), font.clone(), crate::theme::TEXT).size().x;
    let chw = (cw * 13.0 + 22.0).ceil();
    if let Some((po, _)) = play {
        if st.last_play_ord != Some(po) {
            st.last_play_ord = Some(po);
            st.ord = po.min(t.order.len().saturating_sub(1));
        }
    } else {
        st.last_play_ord = None;
    }
    let rows = st.pat(t).map_or(64, |p| p.rows);
    let n = t.chan.len();
    let (w, h) = (ROWW + n as f32 * chw + 20.0, HEAD + rows as f32 * RH + 16.0);
    let focused = ui.memory(|m| m.has_focus(id));
    if focused {
        handle_keys(ui, st, t, n_insts, out);
    }
    let (cur_ch, cur_row, cur_sub) = (st.ch, st.row, st.sub);
    let want_scroll = std::mem::take(&mut st.scroll_to);
    let sub_x = |ch: usize, sub: usize| ROWW + ch as f32 * chw + 8.0 + SUB_X[sub] * cw;
    crate::theme::bars_beside(ui);
    egui::ScrollArea::both().auto_shrink([false, false]).show_viewport(ui, |ui, vp| {
        let (rect, _) = ui.allocate_exact_size(vec2(w.max(ui.available_width()), h), Sense::hover());
        let resp = crate::theme::kit::name(ui, ui.interact(rect, id, Sense::click()), "Pattern grid");
        if resp.clicked() || resp.is_pointer_button_down_on() {
            if let Some(p) = resp.interact_pointer_pos().or(resp.hover_pos()) {
                ui.memory_mut(|m| {
                    m.request_focus(id);
                    m.set_focus_lock_filter(
                        id,
                        egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false },
                    );
                });
                let (x, y) = (p.x - rect.min.x, p.y - rect.min.y - HEAD);
                let row = (y / RH).floor();
                let c = ((x - ROWW) / chw).floor();
                if row >= 0.0 && (row as usize) < rows && c >= 0.0 && (c as usize) < n {
                    st.row = row as usize;
                    st.ch = c as usize;
                    let off = (x - ROWW - c * chw - 8.0) / cw;
                    st.sub = if off < 3.5 {
                        0
                    } else if off < 5.0 {
                        1
                    } else if off < 6.5 {
                        2
                    } else if off < 8.0 {
                        3
                    } else if off < 9.5 {
                        4
                    } else if off < 11.0 {
                        5
                    } else if off < 12.0 {
                        6
                    } else {
                        7
                    };
                }
            }
        }
        ui.memory_mut(|m| {
            if m.has_focus(id) {
                m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false });
            }
        });
        let ui_id = ui.scope_id();
        let _ = ui_id;
        let painter = ui.painter_at(rect.intersect(ui.clip_rect()));
        painter.rect_filled(rect, 0.0, crate::theme::DOCK);
        let pat = t.patterns.get(*t.order.get(st.ord).unwrap_or(&0));
        let r0 = (((vp.min.y - HEAD) / RH).floor().max(0.0)) as usize;
        let r1 = (((vp.max.y - HEAD) / RH).ceil().max(0.0) as usize + 1).min(rows);
        if let Some(p) = pat {
            for r in r0..r1 {
                let y = rect.min.y + HEAD + r as f32 * RH;
                let band = Rect::from_min_size(pos2(rect.min.x, y), vec2(rect.width(), RH));
                painter.rect_filled(
                    band,
                    0.0,
                    if r % 16 == 0 {
                        crate::theme::CONTROL
                    } else if r % 4 == 0 {
                        crate::theme::DOCK
                    } else if r % 2 == 1 {
                        crate::theme::DOCK
                    } else {
                        crate::theme::DOCK
                    },
                );
                if play.is_some_and(|(_, pr)| pr == r) {
                    painter.rect_filled(band, 0.0, crate::theme::a(crate::theme::GROUP_3, 72));
                }
                let cy = y + RH / 2.0;
                painter.text(
                    pos2(rect.min.x + 10.0, cy),
                    Align2::LEFT_CENTER,
                    hex2(r),
                    font.clone(),
                    if r % 4 == 0 { crate::theme::TEXT } else { crate::theme::SEPARATOR },
                );
                for c in 0..n {
                    let Some(&ce) = p.ch.get(c).and_then(|ch| ch.get(r)) else { continue };
                    let x0 = rect.min.x + ROWW + c as f32 * chw + 8.0;
                    let put = |txt: String, ox: f32, col: Color32| {
                        painter.text(pos2(x0 + ox * cw, cy), Align2::LEFT_CENTER, txt, font.clone(), col);
                    };
                    put(
                        ce.n.map_or("···".into(), note_name),
                        0.0,
                        if ce.n.is_some() { crate::theme::DECORATION } else { crate::theme::SEPARATOR },
                    );
                    put(
                        ce.i.map_or("··".into(), |i| hex2(i + 1)),
                        4.0,
                        if ce.i.is_some() { crate::theme::GROUP_6 } else { crate::theme::SEPARATOR },
                    );
                    put(
                        ce.v.map_or("··".into(), |v| hex2(v as usize)),
                        7.0,
                        if ce.v.is_some() { crate::theme::TEXT_SECONDARY } else { crate::theme::SEPARATOR },
                    );
                    put(
                        ce.fx.map_or("···".into(), |f| format!("{f}{}", hex2(ce.fp as usize))),
                        10.0,
                        if ce.fx.is_some() { crate::theme::GROUP_2 } else { crate::theme::SEPARATOR },
                    );
                }
            }
            for c in 0..=n {
                let x = rect.min.x + ROWW + c as f32 * chw - 4.5;
                painter.line_segment(
                    [pos2(x, rect.min.y + HEAD), pos2(x, rect.min.y + HEAD + rows as f32 * RH)],
                    Stroke::new(1.0, crate::theme::SEPARATOR),
                );
            }
            let cx = rect.min.x + sub_x(cur_ch, cur_sub) - 1.0;
            let cy = rect.min.y + HEAD + cur_row as f32 * RH;
            let cr = Rect::from_min_size(pos2(cx, cy + 1.0), vec2(SUB_W[cur_sub] * cw + 2.0, RH - 2.0));
            painter.rect_filled(cr, 0.0, if focused { crate::theme::ACCENT } else { crate::theme::SEPARATOR });
            if let Some(ce) = p.ch.get(cur_ch).and_then(|c| c.get(cur_row)) {
                painter.text(
                    pos2(cx + 1.0, cy + RH / 2.0),
                    Align2::LEFT_CENTER,
                    sub_text(ce, cur_sub),
                    font.clone(),
                    crate::theme::BACKGROUND,
                );
            }
            if want_scroll {
                ui.scroll_to_rect(
                    Rect::from_min_size(pos2(rect.min.x + sub_x(cur_ch, 0) - 40.0, cy - RH * 2.0), vec2(chw + 80.0, RH * 5.0)),
                    None,
                );
            }
        }
        let hy = rect.min.y + vp.min.y;
        let hp = ui.painter_at(Rect::from_min_size(pos2(rect.min.x + vp.min.x, hy), vec2(vp.width(), HEAD)));
        hp.rect_filled(Rect::from_min_size(pos2(rect.min.x, hy), vec2(rect.width(), HEAD)), 0.0, crate::theme::DOCK);
        for c in 0..n {
            let x = rect.min.x + ROWW + c as f32 * chw;
            let hr = Rect::from_min_size(pos2(x - 4.0, hy), vec2(chw, HEAD));
            hp.text(
                pos2(x + 6.0, hy + HEAD / 2.0),
                Align2::LEFT_CENTER,
                format!("CH {}", c + 1),
                FontId::proportional(crate::theme::text::BODY),
                if st.ch == c { crate::theme::DECORATION } else { crate::theme::TEXT },
            );
            let (m, s) = (
                Rect::from_min_size(pos2(x + chw - 50.0, hy + 3.0), vec2(18.0, HEAD - 6.0)),
                Rect::from_min_size(pos2(x + chw - 28.0, hy + 3.0), vec2(18.0, HEAD - 6.0)),
            );
            let _ = hr;
            for (r, label, is_m) in [(m, "M", true), (s, "S", false)] {
                let rs =
                    crate::theme::kit::name(ui, ui.interact(r, id.with((c, is_m)), Sense::click()), if is_m { "Mute" } else { "Solo" });
                let on = if is_m { t.chan[c].mute } else { t.chan[c].solo };
                hp.rect_filled(
                    r,
                    2.0,
                    if on {
                        if is_m { crate::theme::STOP } else { crate::theme::GROUP_3 }
                    } else if rs.hovered() {
                        crate::theme::SELECTED
                    } else {
                        crate::theme::SELECTED
                    },
                );
                hp.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(crate::theme::text::SMALL), crate::theme::TEXT);
                if rs.clicked() {
                    if is_m {
                        t.chan[c].mute = !t.chan[c].mute
                    } else {
                        t.chan[c].solo = !t.chan[c].solo
                    }
                    out.mix = true;
                    out.commit = true;
                }
            }
        }
        let _ = inst_names;
    });
}
fn sub_text(ce: &Cell, sub: usize) -> String {
    match sub {
        0 => ce.n.map_or("···".into(), note_name),
        1 => ce.i.map_or("·".into(), |i| hex2(i + 1)[..1].into()),
        2 => ce.i.map_or("·".into(), |i| hex2(i + 1)[1..].into()),
        3 => ce.v.map_or("·".into(), |v| hex2(v as usize)[..1].into()),
        4 => ce.v.map_or("·".into(), |v| hex2(v as usize)[1..].into()),
        5 => ce.fx.map_or("·".into(), |f| f.to_string()),
        _ => {
            let s = if ce.fx.is_some() { hex2(ce.fp as usize) } else { "··".into() };
            s.chars().nth(sub - 6).map_or("·".to_string(), |c| c.to_string())
        }
    }
}

fn handle_keys(ui: &mut egui::Ui, st: &mut TrackerUi, t: &mut TrackerData, n_insts: usize, out: &mut Out) {
    let evs: Vec<(Key, egui::Modifiers)> = ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| {
                if let egui::Event::Key { key, pressed: true, modifiers, repeat: _, .. } = e { Some((*key, *modifiers)) } else { None }
            })
            .collect()
    });
    for (k, m) in evs {
        if m.command {
            match k {
                Key::ArrowLeft if st.ord > 0 => {
                    st.ord -= 1;
                    st.row = 0;
                    st.scroll_to = true;
                }
                Key::ArrowRight if st.ord + 1 < t.order.len() => {
                    st.ord += 1;
                    st.row = 0;
                    st.scroll_to = true;
                }
                _ => {}
            }
            continue;
        }
        if m.alt {
            match k {
                Key::ArrowUp => st.octave = (st.octave + 1).min(8),
                Key::ArrowDown => st.octave = (st.octave - 1).max(0),
                _ => {}
            }
            continue;
        }
        match k {
            Key::ArrowUp => {
                st.mv(t, -1);
                continue;
            }
            Key::ArrowDown => {
                st.mv(t, 1);
                continue;
            }
            Key::PageUp => {
                st.mv(t, -16);
                continue;
            }
            Key::PageDown => {
                st.mv(t, 16);
                continue;
            }
            Key::Home => {
                st.row = 0;
                st.scroll_to = true;
                continue;
            }
            Key::End => {
                st.row = st.pat(t).map_or(64, |p| p.rows).saturating_sub(1);
                st.scroll_to = true;
                continue;
            }
            Key::ArrowLeft => {
                if st.sub > 0 {
                    st.sub -= 1;
                } else if st.ch > 0 {
                    st.ch -= 1;
                    st.sub = 7;
                }
                st.scroll_to = true;
                continue;
            }
            Key::ArrowRight => {
                if st.sub < 7 {
                    st.sub += 1;
                } else if st.ch + 1 < t.chan.len() {
                    st.ch += 1;
                    st.sub = 0;
                }
                st.scroll_to = true;
                continue;
            }
            Key::Tab => {
                let n = t.chan.len();
                if n > 0 {
                    st.ch = (st.ch + if m.shift { n - 1 } else { 1 }) % n;
                }
                st.sub = 0;
                st.scroll_to = true;
                continue;
            }
            Key::Enter => {
                out.play_row = Some(st.play_from_cursor());
                continue;
            }
            Key::Space => {
                out.toggle_play = true;
                continue;
            }
            Key::Delete | Key::Backspace => {
                let sub = st.sub;
                if let Some(c) = cell_mut(st, t) {
                    match sub {
                        0 => c.n = None,
                        1 | 2 => c.i = None,
                        3 | 4 => c.v = None,
                        _ => {
                            c.fx = None;
                            c.fp = 0;
                        }
                    }
                    out.commit = true;
                }
                if k == Key::Backspace {
                    st.mv(t, -1);
                } else {
                    st.mv(t, st.step as i32);
                }
                continue;
            }
            _ => {}
        }
        let (sub, oct, cur_inst) = (st.sub, st.octave, st.cur_inst);
        if sub == 0 {
            if !m.shift {
                if let Some(nk) = note_key(k) {
                    let n = (oct + 1) * 12 + nk;
                    if n > 127 {
                        continue;
                    }
                    if let Some(c) = cell_mut(st, t) {
                        c.n = Some(n);
                        if c.i.is_none() {
                            c.i = Some(cur_inst.min(n_insts.saturating_sub(1)));
                        }
                        out.audition = Some((c.i.unwrap_or(0), n));
                        out.commit = true;
                    }
                    st.mv(t, st.step as i32);
                    continue;
                }
            }
            if k == Key::Num1 || k == Key::Backtick {
                if let Some(c) = cell_mut(st, t) {
                    c.n = Some(-1);
                    out.commit = true;
                }
                st.mv(t, st.step as i32);
                continue;
            }
        } else if sub <= 4 {
            if let Some(d) = hex_key(k) {
                if let Some(c) = cell_mut(st, t) {
                    if sub <= 2 {
                        let disp = c.i.map_or(0, |i| i as u32 + 1);
                        let nv = set_nibble(disp, sub == 1, d as u32, n_insts as u32);
                        c.i = if nv > 0 { Some(nv as usize - 1) } else { None };
                    } else {
                        c.v = Some(set_nibble(c.v.unwrap_or(0) as u32, sub == 3, d as u32, 64) as u8);
                    }
                    out.commit = true;
                }
                if sub == 2 || sub == 4 {
                    st.sub -= 1;
                    st.mv(t, st.step as i32);
                } else {
                    st.sub += 1;
                }
                continue;
            }
        } else if sub == 5 {
            if let Some(f) = fx_key(k) {
                if let Some(c) = cell_mut(st, t) {
                    c.fx = Some(f);
                    out.commit = true;
                }
                st.sub = 6;
                continue;
            }
        } else if let Some(d) = hex_key(k) {
            if let Some(c) = cell_mut(st, t) {
                if c.fx.is_some() {
                    c.fp = set_nibble(c.fp as u32, sub == 6, d as u32, 255) as u8;
                    out.commit = true;
                } else {
                    continue;
                }
            }
            if sub == 7 {
                st.sub = 5;
                st.mv(t, st.step as i32);
            } else {
                st.sub += 1;
            }
            continue;
        }
    }
}

pub fn order_panel(ui: &mut egui::Ui, st: &mut TrackerUi, song: &mut Song, out: &mut Out) {
    let Some(t) = song.tr.as_mut() else { return };
    sanitize(t);
    st.clamp(t);
    ui.label(egui::RichText::new("Order list").small().weak());
    egui::ScrollArea::vertical().id_salt("order").max_height(220.0).show(ui, |ui| {
        for i in 0..t.order.len() {
            if crate::theme::kit::selectable_label(ui, i == st.ord, format!("{}  Pattern {}", hex2(i), hex2(t.order[i]))).clicked() {
                st.ord = i;
                st.row = 0;
                st.scroll_to = true;
            }
        }
    });
    let nch = t.chan.len();
    let rows = st.pat(t).map_or(64, |p| p.rows);
    let blank = |r: usize| Pattern::blank(r, nch);
    ui.horizontal_wrapped(|ui| {
        if crate::theme::small(ui, "+ New").clicked() {
            t.patterns.push(blank(rows));
            t.order.insert(st.ord + 1, t.patterns.len() - 1);
            st.ord += 1;
            out.commit = true;
        }
        if crate::theme::small(ui, "Clone").clicked() {
            if let Some(p) = st.pat(t).cloned() {
                t.patterns.push(p);
                t.order.insert(st.ord + 1, t.patterns.len() - 1);
                st.ord += 1;
                out.commit = true;
            }
        }
        if crate::theme::small(ui, "Repeat").clicked() {
            let v = t.order[st.ord];
            t.order.insert(st.ord + 1, v);
            st.ord += 1;
            out.commit = true;
        }
        if crate::theme::small(ui, crate::theme::danger("Remove")).clicked() && t.order.len() > 1 {
            t.order.remove(st.ord);
            st.ord = st.ord.min(t.order.len() - 1);
            out.commit = true;
        }
        if crate::theme::small(ui, "Pat -").clicked() {
            t.order[st.ord] = t.order[st.ord].saturating_sub(1);
            out.commit = true;
        }
        if crate::theme::small(ui, "Pat +").clicked() {
            if t.order[st.ord] + 1 >= t.patterns.len() {
                t.patterns.push(blank(rows));
            }
            t.order[st.ord] += 1;
            out.commit = true;
        }
        if crate::theme::small(ui, "Move up").clicked() && st.ord > 0 {
            t.order.swap(st.ord - 1, st.ord);
            st.ord -= 1;
            out.commit = true;
        }
        if crate::theme::small(ui, "Move down").clicked() && st.ord + 1 < t.order.len() {
            t.order.swap(st.ord + 1, st.ord);
            st.ord += 1;
            out.commit = true;
        }
    });
    ui.separator();
    let mut r = rows as u32;
    let mut rpb = t.rpb;
    let mut oct = st.octave;
    let mut step = st.step as u32;
    egui::Grid::new("trk_set").num_columns(2).show(ui, |ui| {
        ui.label("Rows");
        let a = ui.add(crate::theme::drag_value(&mut r).range(8..=256).speed(0.5));
        ui.end_row();
        ui.label("rows/beat");
        let b = ui.add(crate::theme::drag_value(&mut rpb).range(1..=16));
        ui.end_row();
        ui.label("Octave");
        ui.add(crate::theme::drag_value(&mut oct).range(0..=8));
        ui.end_row();
        ui.label("Step");
        ui.add(crate::theme::drag_value(&mut step).range(0..=16));
        ui.end_row();
        if a.changed() {
            let nr = ((r as f32 / 8.0).round() as usize * 8).clamp(8, 256);
            if let Some(pi) = t.order.get(st.ord).copied() {
                if let Some(p) = t.patterns.get_mut(pi) {
                    p.rows = nr;
                    p.fit(nch);
                }
            }
        }
        if a.drag_stopped() || a.lost_focus() || b.drag_stopped() || b.lost_focus() {
            out.commit = true;
        }
        if b.changed() {
            t.rpb = rpb;
        }
    });
    st.octave = oct;
    st.step = step as usize;
    if crate::theme::btn(ui, "+ Channel").clicked() && t.chan.len() < 16 {
        t.chan.push(Mix::default());
        for p in t.patterns.iter_mut() {
            p.fit(t.chan.len());
        }
        out.commit = true;
        out.mix = true;
    }
    crate::theme::kit::Fold::new("Keys & effects").show(ui, |ui| {
        crate::theme::note(
            ui,
            crate::theme::Tone::Teal,
            "Notes: Z to M, and Q to I one octave up. 1 = note off. Tab = next channel. Space plays.",
        );
        for (a, b) in FX_HELP {
            ui.label(egui::RichText::new(format!("{a}  {b}")).small());
        }
    });
}
