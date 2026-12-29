use super::*;
use crate::gfx::lettering::bubble::{Bubble, Shape, Tail};

fn letters(words: &str) -> Letters {
    let mut t = Letters::default();
    t.block.rewrite(words);
    t.at = Some((1, 0));
    t
}

#[test]
fn a_setting_changes_the_marked_letters_only() {
    let mut t = letters("one two");
    t.type_at(4);
    t.caret = 7;
    t.restyle(|l| l.bold = true);
    assert_eq!(t.block.stretches().filter(|(_, s)| s.look.bold).map(|(r, _)| r).collect::<Vec<_>>(), [4..7]);
    assert!(t.look().bold, "the settings show the marked letters");
    t.typing = false;
    t.restyle(|l| l.italic = true);
    assert!(t.block.spans.iter().all(|s| s.look.italic), "none marked: the whole text");
}

#[test]
fn the_next_text_starts_with_the_last_ones_look() {
    let mut t = letters("one\ntwo");
    t.restyle(|l| l.size = 80.0);
    t.set_bubble(Some(Bubble { tails: vec![Tail::default()], stretch: [2.0, 1.0], ..Bubble::of(Shape::Shout) }));
    t.block.turn = 30.0;
    t.unpick();
    assert!(t.at.is_none() && t.block.words.is_empty());
    assert_eq!((t.block.size(), t.block.turn, t.block.spans.len()), (80.0, 0.0, 1));
    let b = t.block.bubble.unwrap();
    assert_eq!((b.shape, b.stretch, b.tails.len()), (Shape::Shout, [1.0; 2], 0));
}

#[test]
fn a_bubble_sets_its_words_round_and_back() {
    let mut t = letters("hello there you");
    t.set_bubble(Some(Bubble::default()));
    assert_eq!((t.block.align, t.block.fit), (Align::Centre, Fit::Bubble));
    t.set_bubble(None);
    assert_eq!(t.block.fit, Fit::Free);
}

/// Text settings, panels and what they draw, with the real window.
#[test]
#[ignore = "screenshots: tools/shots.sh"]
fn shots_paint_lettering() {
    use super::super::*;
    use crate::gfx::lettering::{Lettering, panels, styles};
    let block = |words: &str, at: Pt, size: f32, style: &str| {
        let mut b = Block::new(at, Look { size, ..Look::default() });
        b.rewrite(words);
        if let Some(s) = styles::ready().iter().find(|s| s.name == style) {
            s.put(&mut b);
        }
        b
    };
    let bubble = |words: &str, at: Pt, shape: Shape, tip: Pt| {
        let mut b = block(words, at, 26.0, "Dialogue");
        let made = Bubble::of(shape);
        b.bubble = Some(Bubble { tails: vec![Tail { tip, kind: made.tail_kind(), ..Tail::default() }], ..made });
        (b.align, b.fit) = (Align::Centre, Fit::Bubble);
        b
    };
    let words = {
        let mut arc = block("Game title", [90.0, 100.0], 110.0, "Game title");
        (arc.warp, arc.bend) = (Warp::Arc, 35.0);
        let mut turned = block("KRAK!", [650.0, 420.0], 130.0, "Comic");
        turned.turn = -14.0;
        let mut column = block("これは縦書き", [940.0, 60.0], 44.0, "Plain");
        column.column = true;
        let blocks = vec![
            arc,
            turned,
            block("Gold", [60.0, 330.0], 100.0, "Gold"),
            block("Neon", [330.0, 330.0], 100.0, "Neon"),
            block("Pop art", [60.0, 480.0], 100.0, "Pop art"),
            block("Horror", [60.0, 640.0], 90.0, "Horror"),
            column,
            bubble("Did you hear that noise?", [520.0, 700.0], Shape::Oval, [-60.0, 130.0]),
            bubble("No, it was only the wind", [690.0, 760.0], Shape::Oval, [80.0, 120.0]),
            bubble("Run for it!", [880.0, 640.0], Shape::Shout, [-20.0, 150.0]),
            bubble("I wonder", [860.0, 880.0], Shape::Cloud, [-90.0, 70.0]),
        ];
        Lettering { blocks, ..Lettering::default() }
    };
    let page = {
        let mut sheet = panels::Sheet::sized(1000.0, 1000.0);
        sheet.arrange(&panels::LAYOUTS[12], 1000.0, 1000.0);
        Lettering { sheet: Some(sheet), blocks: vec![bubble("Panels!", [300.0, 180.0], Shape::Oval, [60.0, 110.0])], stale: false }
    };
    for (name, tool, panel, made) in [("paint_text", Tool::Text, TEXT, words), ("paint_panels", Tool::Panel, PANELS, page)] {
        crate::test_support::shots::window(name, |gpu, rs| {
            let mut paint = Paint::new(gpu, rs);
            let mut shared = Shared::default();
            let id = paint.add_tex(
                &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 },
                "t",
                1000,
                1000,
                [236, 220, 200, 255].repeat(1_000_000),
            );
            let (mut frame, made) = (0, made.clone());
            move |ui, gpu, rs| {
                frame += 1;
                if frame == 2 {
                    paint.tool = tool;
                    paint.show_panel(panel);
                    if let Some(d) = paint.canvases.docs.get_mut(&id) {
                        d.stack.add_text(&mut d.buf, made.clone());
                    }
                }
                paint.text.panel = Some(1);
                paint.ui(ui, &mut TabCtx { gpu, rs, shared: &mut shared, dt: 0.016 });
            }
        });
    }
    // All the settings, one part beside the next.
    let mut b = bubble("Boom", [0.0, 0.0], Shape::Cloud, [90.0, 90.0]);
    styles::ready().iter().filter(|s| s.name == "Game title").for_each(|s| s.put(&mut b));
    b.warp = Warp::Wave;
    crate::test_support::shots::window("paint_text_settings", |gpu, rs| {
        let mut paint = Paint::new(gpu, rs);
        paint.tool = Tool::Text;
        paint.text.block = b.clone();
        move |ui, _, _| {
            const COLUMNS: usize = 3;
            let tall = ui.available_height();
            ui.columns(COLUMNS, |columns| {
                for (n, ui) in columns.iter_mut().enumerate() {
                    let id = egui::Id::unique(("settings part", n));
                    ui.push_id(id, |ui| {
                        egui::ScrollArea::vertical().vertical_scroll_offset(tall * n as f32).show(ui, |ui| paint.text_drop(ui));
                    });
                }
            });
        }
    });
}
