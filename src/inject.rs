use eframe::egui::{self, Event, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, TouchPhase, Vec2};
use serde_json::Value;
use std::path::PathBuf;

pub struct Script {
    events: Vec<(u64, Event, Modifiers, bool)>,
    shots: Vec<(u64, PathBuf)>,
    pub end_frame: u64,
    next: usize,
    last_pos: Pos2,
    cur_mods: Modifiers,
    frac: bool,
}

fn mods(v: &Value) -> Modifiers {
    let mut m = Modifiers::default();
    let list: Vec<String> = match v {
        Value::String(s) => s.split(['+', ',', ' ']).map(|x| x.to_lowercase()).collect(),
        Value::Array(a) => a.iter().filter_map(|x| x.as_str()).map(|x| x.to_lowercase()).collect(),
        _ => vec![],
    };
    for s in list {
        match s.as_str() {
            "ctrl" | "control" | "cmd" | "command" => {
                m.ctrl = true;
                m.command = true;
            }
            "shift" => m.shift = true,
            "alt" => m.alt = true,
            _ => {}
        }
    }
    m
}
fn button(v: &Value) -> PointerButton {
    match v.as_str().unwrap_or("primary") {
        "secondary" | "right" => PointerButton::Secondary,
        "middle" => PointerButton::Middle,
        "extra1" => PointerButton::Extra1,
        "extra2" => PointerButton::Extra2,
        _ => PointerButton::Primary,
    }
}
fn f(v: &Value, k: &str) -> Option<f32> {
    v.get(k).and_then(|x| x.as_f64()).map(|x| x as f32)
}
fn pt(v: &Value, k: &str) -> Option<Pos2> {
    let a = v.get(k)?.as_array()?;
    Some(Pos2::new(a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32))
}

impl Script {
    pub fn load(path: &str) -> Result<Script, String> {
        let t = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        Script::parse(&serde_json::from_str::<Value>(&t).map_err(|e| format!("{path}: {e}"))?)
    }
    pub fn parse(v: &Value) -> Result<Script, String> {
        let list = v.get("events").unwrap_or(v).as_array().ok_or("script must be a JSON list of {frame, event}")?;
        let mut s = Script {
            events: vec![],
            shots: vec![],
            end_frame: 0,
            next: 0,
            last_pos: Pos2::new(100.0, 100.0),
            cur_mods: Modifiers::default(),
            frac: v.get("coords").and_then(|c| c.as_str()) == Some("fraction"),
        };
        let mut pos = s.last_pos;
        for (n, e) in list.iter().enumerate() {
            let frame = e.get("frame").and_then(|x| x.as_u64()).ok_or(format!("entry {n}: missing frame"))?;
            let ev = e.get("event").ok_or(format!("entry {n}: missing event"))?;
            let ty = ev.get("type").and_then(|x| x.as_str()).ok_or(format!("entry {n}: missing event.type"))?;
            let m = mods(ev.get("modifiers").unwrap_or(&Value::Null));
            let at = |pos: &mut Pos2, ev: &Value| {
                if let (Some(x), Some(y)) = (f(ev, "x"), f(ev, "y")) {
                    *pos = Pos2::new(x, y);
                }
            };
            let rel = s.frac || ev.get("frac").and_then(|x| x.as_bool()) == Some(true);
            let push = |fr: u64, e: Event, m: Modifiers, s: &mut Script| {
                s.events.push((fr, e, m, rel));
                s.end_frame = s.end_frame.max(fr);
            };
            match ty {
                "pointer_move" => {
                    at(&mut pos, ev);
                    push(frame, Event::PointerMoved(pos), m, &mut s);
                }
                "pointer_down" | "pointer_up" => {
                    let before = pos;
                    at(&mut pos, ev);
                    if pos != before {
                        push(frame, Event::PointerMoved(pos), m, &mut s);
                    }
                    push(
                        frame,
                        Event::PointerButton {
                            pos,
                            button: button(ev.get("button").unwrap_or(&Value::Null)),
                            pressed: ty == "pointer_down",
                            modifiers: m,
                        },
                        m,
                        &mut s,
                    );
                }
                "click" => {
                    at(&mut pos, ev);
                    let b = button(ev.get("button").unwrap_or(&Value::Null));
                    push(frame, Event::PointerMoved(pos), m, &mut s);
                    push(frame + 1, Event::PointerButton { pos, button: b, pressed: true, modifiers: m }, m, &mut s);
                    push(frame + 2, Event::PointerButton { pos, button: b, pressed: false, modifiers: m }, m, &mut s);
                }
                "double_click" => {
                    at(&mut pos, ev);
                    let b = button(ev.get("button").unwrap_or(&Value::Null));
                    push(frame, Event::PointerMoved(pos), m, &mut s);
                    for (k, pressed) in [(1, true), (2, false), (3, true), (4, false)] {
                        push(frame + k, Event::PointerButton { pos, button: b, pressed, modifiers: m }, m, &mut s);
                    }
                }
                "drag" => {
                    let from = pt(ev, "from").ok_or(format!("entry {n}: drag needs from"))?;
                    let to = pt(ev, "to").ok_or(format!("entry {n}: drag needs to"))?;
                    let steps = ev.get("steps").and_then(|x| x.as_u64()).unwrap_or(10).max(1);
                    let b = button(ev.get("button").unwrap_or(&Value::Null));
                    push(frame, Event::PointerMoved(from), m, &mut s);
                    push(frame + 1, Event::PointerButton { pos: from, button: b, pressed: true, modifiers: m }, m, &mut s);
                    for k in 1..=steps {
                        let p = from + (to - from) * (k as f32 / steps as f32);
                        push(frame + 1 + k, Event::PointerMoved(p), m, &mut s);
                    }
                    push(frame + 2 + steps, Event::PointerButton { pos: to, button: b, pressed: false, modifiers: m }, m, &mut s);
                    pos = to;
                }
                "pointer_gone" => push(frame, Event::PointerGone, m, &mut s),
                "scroll" => {
                    at(&mut pos, ev);
                    push(frame, Event::PointerMoved(pos), m, &mut s);
                    push(
                        frame,
                        Event::MouseWheel {
                            unit: if ev.get("unit").and_then(|x| x.as_str()) == Some("line") {
                                MouseWheelUnit::Line
                            } else {
                                MouseWheelUnit::Point
                            },
                            source: egui::MouseWheelSource::Unknown,
                            delta: Vec2::new(f(ev, "dx").unwrap_or(0.0), f(ev, "dy").unwrap_or(0.0)),
                            phase: TouchPhase::Move,
                            modifiers: m,
                        },
                        m,
                        &mut s,
                    );
                }
                "zoom" => push(frame, Event::Zoom(f(ev, "factor").unwrap_or(1.0)), m, &mut s),
                "key_down" | "key_up" | "key" => {
                    let name = ev.get("key").and_then(|x| x.as_str()).ok_or(format!("entry {n}: key event needs key"))?;
                    let key = egui::Key::from_name(name).ok_or(format!("entry {n}: unknown key '{name}'"))?;
                    let mk = |pressed| Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: m };
                    match ty {
                        "key_down" => push(frame, mk(true), m, &mut s),
                        "key_up" => push(frame, mk(false), m, &mut s),
                        _ => {
                            push(frame, mk(true), m, &mut s);
                            push(frame + 1, mk(false), m, &mut s);
                        }
                    }
                }
                "text" => push(frame, Event::Text(ev.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string()), m, &mut s),
                "shot" => {
                    s.shots.push((
                        frame,
                        PathBuf::from(ev.get("path").and_then(|x| x.as_str()).ok_or(format!("entry {n}: shot needs path"))?),
                    ));
                    s.end_frame = s.end_frame.max(frame);
                }
                other => return Err(format!("entry {n}: unknown event type '{other}'")),
            }
        }
        s.events.sort_by_key(|e| e.0);
        s.last_pos = pos;
        Ok(s)
    }
    pub fn inject(&mut self, frame: u64, raw: &mut RawInput, screen: Vec2) {
        while self.next < self.events.len() && self.events[self.next].0 <= frame {
            let (_, mut e, m, rel) = self.events[self.next].clone();
            if rel {
                let sc = |p: &mut Pos2| *p = Pos2::new(p.x * screen.x, p.y * screen.y);
                match &mut e {
                    Event::PointerMoved(p) => sc(p),
                    Event::PointerButton { pos, .. } => sc(pos),
                    _ => {}
                }
            }
            if m != self.cur_mods {
                self.cur_mods = m;
                raw.events.push(Event::ModifiersChanged(m));
            }
            raw.events.push(e);
            self.next += 1;
        }
    }
    pub fn shots_at(&self, frame: u64) -> Vec<PathBuf> {
        self.shots.iter().filter(|(f, _)| *f == frame).map(|(_, p)| p.clone()).collect()
    }
    #[cfg(test)]
    pub fn done(&self) -> bool {
        self.next >= self.events.len()
    }
}

#[cfg(test)]
#[path = "../tests/unit/inject/tests.rs"]
mod tests;
