use super::model::*;
use eframe::egui::{Rect, pos2, vec2};

pub const ALL: [(&str, &str, &str); 6] = [
    ("mindmap", "Mind map", "A central idea with four branches; Tab adds a child, Enter a sibling"),
    ("kanban", "Kanban", "To do, Doing, Done columns: drag cards between them"),
    ("retro", "Retrospective", "Went well, To improve, Actions"),
    ("flow", "Flowchart", "Start, steps, a decision with Yes / No branches, end"),
    ("journey", "User journey", "Stages across, what people do, feel and struggle with below"),
    ("brainstorm", "Brainstorm", "A question in a frame with room for ideas"),
];

fn col(name: &str) -> Col {
    PALETTE.iter().find(|p| p.0 == name).map(|p| p.1).unwrap_or(PALETTE[3].1)
}
fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

pub fn build(id: &str) -> Doc {
    let mut d = Doc { version: VERSION, ..Doc::default() };
    match id {
        "mindmap" => {
            d.import_outline("- Central idea\n  - Goals\n  - Ideas\n  - Questions\n  - Next steps\n", pos2(0.0, 0.0));
        }
        "kanban" => {
            for (i, (name, cards)) in
                [("To do", vec!["First task", "Second task", "Third task"]), ("Doing", vec!["In progress"]), ("Done", vec!["Finished"])]
                    .iter()
                    .enumerate()
            {
                let x = i as f32 * 300.0;
                d.push(frame(r(x, 0.0, 280.0, 640.0), name));
                for (k, t) in cards.iter().enumerate() {
                    let mut s = sticky(pos2(x + 140.0, 90.0 + k as f32 * 170.0), col(["Cream", "Amber", "Moss"][i]));
                    s.text = t.to_string();
                    s.w = 240.0;
                    s.x = x + 20.0;
                    s.h = 140.0;
                    s.y = 20.0 + k as f32 * 160.0;
                    d.push(s);
                }
            }
        }
        "retro" => {
            for (i, (name, c, t)) in [
                ("Went well", "Moss", "Something that worked"),
                ("To improve", "Rose", "Something to change"),
                ("Actions", "Sky", "Who does what next"),
            ]
            .iter()
            .enumerate()
            {
                let x = i as f32 * 420.0;
                let f = d.push(frame(r(x, 0.0, 400.0, 520.0), name));
                if let Some(o) = d.get_mut(f) {
                    o.fill = [52, 40, 37, 255];
                }
                for k in 0..2 {
                    let mut s = sticky(pos2(x + 100.0 + k as f32 * 200.0, 110.0), col(c));
                    s.text = if k == 0 { t.to_string() } else { String::new() };
                    d.push(s);
                }
            }
        }
        "flow" => {
            let start = {
                let mut o = shape(r(0.0, 0.0, 180.0, 70.0), Form::Round);
                o.text = "Start".into();
                o.fill = col("Moss");
                o.stroke = NONE;
                d.push(o)
            };
            let step = {
                let mut o = shape(r(0.0, 140.0, 180.0, 80.0), Form::Rect);
                o.text = "Do something".into();
                d.push(o)
            };
            let dec = {
                let mut o = shape(r(-10.0, 290.0, 200.0, 130.0), Form::Diamond);
                o.text = "Did it work?".into();
                o.fill = col("Amber");
                o.stroke = NONE;
                d.push(o)
            };
            let fix = {
                let mut o = shape(r(300.0, 315.0, 180.0, 80.0), Form::Rect);
                o.text = "Fix it".into();
                d.push(o)
            };
            let end = {
                let mut o = shape(r(0.0, 500.0, 180.0, 70.0), Form::Round);
                o.text = "End".into();
                o.fill = col("Rose");
                o.stroke = NONE;
                d.push(o)
            };
            for (a, sa, b, sb, label) in [
                (start, Side::Bottom, step, Side::Top, ""),
                (step, Side::Bottom, dec, Side::Top, ""),
                (dec, Side::Bottom, end, Side::Top, "Yes"),
                (dec, Side::Right, fix, Side::Left, "No"),
                (fix, Side::Top, step, Side::Right, ""),
            ] {
                let c = d.link(End::on(a, sa), End::on(b, sb), false);
                if let Some(c) = d.conn_mut(c) {
                    c.route = Route::Elbow;
                    c.label = label.into();
                }
            }
        }
        "journey" => {
            let f = d.push(frame(r(0.0, 0.0, 1180.0, 600.0), "User journey"));
            let _ = f;
            for (i, st) in ["Discover", "Try", "Use", "Come back"].iter().enumerate() {
                let x = 140.0 + i as f32 * 260.0;
                let mut h = shape(r(x, 20.0, 240.0, 56.0), Form::Round);
                h.text = st.to_string();
                h.fill = col("Forge");
                h.stroke = NONE;
                h.bold = true;
                d.push(h);
                let mut s = sticky(pos2(x + 120.0, 170.0), col("Cream"));
                s.w = 220.0;
                s.h = 110.0;
                s.x = x + 10.0;
                s.y = 110.0;
                s.text = "What they do".into();
                d.push(s);
                d.push(stamp(pos2(x + 120.0, 330.0), ["☺", "☹", "☺", "♥"][i], col(["Moss", "Rose", "Amber", "Rose"][i])));
                let mut p = sticky(pos2(x + 120.0, 470.0), col("Rose"));
                p.w = 220.0;
                p.h = 110.0;
                p.x = x + 10.0;
                p.y = 420.0;
                p.text = "What gets in the way".into();
                d.push(p);
            }
            for (y, t) in [(150.0, "Doing"), (318.0, "Feeling"), (460.0, "Pain points")] {
                let mut o = text(pos2(24.0, y), t);
                o.w = 110.0;
                o.font = 16.0;
                o.bold = true;
                d.push(o);
            }
        }
        _ => {
            d.push(frame(r(0.0, 0.0, 900.0, 600.0), "Brainstorm"));
            let mut q = shape(r(330.0, 240.0, 240.0, 120.0), Form::Ellipse);
            q.text = "What could we try?".into();
            q.fill = col("Forge");
            q.stroke = NONE;
            q.bold = true;
            d.push(q);
            for (i, c) in ["Amber", "Teal", "Lilac", "Moss"].iter().enumerate() {
                let a = i as f32 * std::f32::consts::FRAC_PI_2 + 0.6;
                d.push(sticky(pos2(450.0 + a.cos() * 300.0, 300.0 + a.sin() * 200.0), col(c)));
            }
        }
    }
    d
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/mind/tabs/mind/templates/tests.rs"]
mod tests;
