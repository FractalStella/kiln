#[test]
#[ignore = "slow: drives the whole app headless, run by tools/test.sh window"]
fn panel_overflow() {
    use eframe::egui;
    let (gpu, rs) = crate::test_support::gpu::headless();
    for (sw, sh) in [(1600.0f32, 900.0f32), (1280.0, 720.0)] {
        for i in 0..crate::shell::n_tabs() {
            let mut tab = crate::shell::make_tab(i, &gpu, &rs);
            let mut shared = super::Shared::default();
            let title = crate::shell::tab_title(tab.id());
            for stage in ["empty", "sample"] {
                if stage == "sample" {
                    let mut cx = super::TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
                    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tab.example(&mut cx))).is_err() {
                        println!("{title}: sample content panicked, skipped");
                        continue;
                    }
                }
                let ctx = egui::Context::default();
                crate::theme::PANEL_OVERFLOW.lock().unwrap_or_else(|e| e.into_inner()).clear();
                for f in 0..6 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(sw, sh))),
                        time: Some(f as f64 * 0.016),
                        ..Default::default()
                    };
                    let out = crate::theme::run_headless(&ctx, input, |ui| {
                        let mut cx = super::TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
                        tab.ui(ui, &mut cx);
                    });
                    if f == 5 {
                        for c in &out.shapes {
                            if let egui::Shape::Text(t) = &c.shape {
                                let over = t.visual_bounding_rect().max.x - c.clip_rect.max.x;
                                if over > 1.0 {
                                    println!(
                                        "CUT {sw} {title} [{stage}] x{:.0} y{:.0} {over:.0}px: {:?}",
                                        c.clip_rect.min.x,
                                        t.pos.y,
                                        t.galley.text().chars().take(40).collect::<String>()
                                    );
                                }
                            }
                        }
                    }
                }
                let mut seen: Vec<(i32, i32)> = crate::theme::PANEL_OVERFLOW
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .map(|(x, o)| (*x as i32, *o as i32))
                    .collect();
                seen.sort();
                seen.dedup();
                for (x, o) in seen {
                    println!(
                        "OVERFLOW {sw} {title} [{stage}] {} panel: {o}px too wide",
                        if (x as f32) < sw / 2.0 { "left" } else { "right" }
                    );
                }
            }
        }
    }
    println!("panel check done");
}

/// The layout rules (owner, 2026-12-15) on Paint at the four common widths: nothing cut or off screen, equal margins
/// left and right, every bar item on one centred line, a bar's centre slot centred, and no panel body wider than its
/// dock. Reads what the shared bar, rail and panel header record (theme::bars::PROBES) and the text shapes.
#[test]
#[ignore = "slow: drives Paint headless, run by tools/test.sh window"]
fn paint_layout_rules() {
    use crate::theme::size;
    use eframe::egui;
    let (gpu, rs) = crate::test_support::gpu::headless();
    let i = (0..crate::shell::n_tabs()).find(|i| crate::shell::make_tab(*i, &gpu, &rs).id() == "paint").expect("Paint tab");
    let mut fails: Vec<String> = Vec::new();
    for (sw, sh) in [(1366.0f32, 768.0f32), (1600.0, 900.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
        let mut tab = crate::shell::make_tab(i, &gpu, &rs);
        let mut shared = super::Shared::default();
        {
            let mut cx = super::TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
            tab.example(&mut cx);
        }
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(sw, sh));
        let mut last = None;
        for f in 0..8 {
            crate::theme::PANEL_OVERFLOW.lock().unwrap_or_else(|e| e.into_inner()).clear();
            crate::theme::bars::PROBES.with_borrow_mut(Vec::clear);
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(f as f64 * 0.016), ..Default::default() };
            last = Some(crate::theme::run_headless(&ctx, input, |ui| {
                let mut cx = super::TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
                tab.ui(ui, &mut cx);
            }));
        }
        let out = last.expect("a frame");
        let mut fail = |what: String| fails.push(format!("{sw}x{sh}: {what}"));
        // Text cut at a box's side is always a crop; cut at the top or bottom only counts in a one-line box (a row,
        // a control), since a scrolled list shows part of a row at its edge by design.
        for c in &out.shapes {
            let egui::Shape::Text(t) = &c.shape else { continue };
            let text = t.galley.text().trim().to_string();
            if text.is_empty() {
                continue;
            }
            let r = t.visual_bounding_rect();
            let clip = c.clip_rect;
            if !r.intersects(clip) {
                continue;
            }
            let side = r.left() < clip.left() - 1.0 || r.right() > clip.right() + 1.0;
            let row = clip.height() <= size::ROW_TALL && (r.top() < clip.top() - 1.0 || r.bottom() > clip.bottom() + 1.0);
            if side || row {
                fail(format!("text cut: {text:?} at {r:?} by its box {clip:?}"));
            }
        }
        for (x, over) in crate::theme::PANEL_OVERFLOW.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            fail(format!("a panel body at x {x:.0} is {over:.0} px wider than its dock"));
        }
        let probes = crate::theme::bars::PROBES.with_borrow(Vec::clone);
        assert!(probes.iter().any(|p| p.kind == "bar"), "no bar drawn at {sw}");
        for p in &probes {
            let o = p.outer;
            if !screen.expand(0.5).contains_rect(o) {
                fail(format!("{} {} runs off the screen: {o:?}", p.kind, p.id));
            }
            for (role, r) in &p.items {
                // A rail scrolls when it is too short, so only its sides count.
                let tall = p.kind == "rail" || (r.top() >= o.top() - 0.5 && r.bottom() <= o.bottom() + 0.5);
                let inside = r.left() >= o.left() - 0.5 && r.right() <= o.right() + 0.5 && tall;
                if !inside {
                    fail(format!("{} {}: its {role} {r:?} is cut by {o:?}", p.kind, p.id));
                }
                if p.kind != "rail" && (r.center().y - o.center().y).abs() > 1.0 && r.height() > 0.0 {
                    fail(format!("{} {}: its {role} is off the centre line by {:.1} px", p.kind, p.id, r.center().y - o.center().y));
                }
            }
            match p.kind {
                "bar" => {
                    let left = p.items.iter().find(|i| i.0 == "left").map(|i| i.1.left() - o.left());
                    let right = p.items.iter().find(|i| i.0 == "right").map(|i| o.right() - i.1.right());
                    if let (Some(l), Some(r)) = (left, right)
                        && ((l - r).abs() > 1.0 || (l - size::INSET).abs() > 1.0)
                    {
                        fail(format!("bar {}: margins left {l:.1} and right {r:.1} px, both must be {}", p.id, size::INSET));
                    }
                    if let Some(c) = p.items.iter().find(|i| i.0 == "centre").map(|i| i.1) {
                        let lend = p.items.iter().find(|i| i.0 == "left").map_or(o.left(), |i| i.1.right());
                        let rstart = p.items.iter().find(|i| i.0 == "right").map_or(o.right(), |i| i.1.left());
                        let room = c.center().x - c.width() / 2.0 > lend + size::GAP_L && c.right() < rstart - size::GAP_L;
                        if room && (c.center().x - o.center().x).abs() > 1.0 {
                            fail(format!("bar {}: centre slot is {:.1} px off centre", p.id, c.center().x - o.center().x));
                        }
                    }
                }
                "rail" => {
                    for (_, r) in &p.items {
                        let (l, rr) = (r.left() - o.left(), o.right() - r.right());
                        if (l - rr).abs() > 1.0 {
                            fail(format!("rail {}: margins left {l:.1} and right {rr:.1} px", p.id));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    fails.sort();
    fails.dedup();
    assert!(fails.is_empty(), "{} layout rule(s) broken:\n{}", fails.len(), fails.join("\n"));
}

/// Paint in a small window (plan 2.6) and at large interface sizes: the tool rail is as wide as its buttons, the right
/// docks stay open with the canvas keeping its share, and no dock title is cut. A fresh layout, and one saved before
/// the two-dock layout with its docks narrower than today's least.
#[test]
fn paint_fits_a_small_window() {
    use crate::theme::size;
    use crate::ui::dock::tree::{Axis, Node, Side, Tree};
    use eframe::egui;
    let (gpu, rs) = crate::test_support::gpu::headless();
    let i = (0..crate::shell::n_tabs()).find(|i| crate::shell::make_tab(*i, &gpu, &rs).id() == "paint").expect("Paint tab");
    // Window sizes in pixels and interface sizes: 1024x700 up to 1920x1080.
    let windows = [(1024.0, 700.0), (1280.0, 720.0), (1600.0, 900.0), (1920.0, 1080.0)];
    for (px, zoom, saved) in
        windows.iter().flat_map(|w| [1.0, 1.25, 1.5, 2.0].map(|z| (*w, z))).flat_map(|(w, z)| [(w, z, false), (w, z, true)])
    {
        let at = format!("{}x{} at {zoom}, saved layout {saved}", px.0, px.1);
        let mut tab = crate::shell::make_tab(i, &gpu, &rs);
        let mut shared = super::Shared::default();
        tab.example(&mut super::TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 });
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        ctx.set_zoom_factor(zoom);
        if saved {
            let column = [&["colour", "palettes"][..], &["brushes"], &["layers", "history"]].map(Node::tabs);
            let mut tree = Tree::default();
            tree.set_edge(Side::Right, Node::split(Axis::Column, column.into()), 256.0);
            crate::ui::dock::host::write(&ctx, "paint", &tree);
        }
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(px.0, px.1) / zoom);
        let mut shapes = Vec::new();
        let mut rails = Vec::new();
        for f in 0..8 {
            crate::theme::bars::PROBES.with_borrow_mut(Vec::clear);
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(f as f64 * 0.016), ..Default::default() };
            shapes = crate::theme::run_headless(&ctx, input, |ui| {
                let mut cx = super::TabCtx { gpu: &gpu, rs: &rs, shared: &mut shared, dt: 0.016 };
                tab.ui(ui, &mut cx);
            })
            .shapes;
            rails.push(crate::theme::rail_width(&ctx, "paint_tools"));
        }
        let probes = crate::theme::bars::PROBES.with_borrow(Vec::clone);
        let rail = rails[7];
        assert!(rails[4..].iter().all(|w| *w == rail), "{at}: the rail's width keeps changing: {rails:?}");
        // Two columns: the buttons stand side by side and fill the rail, none past its edge.
        if let Some(p) = probes.iter().find(|p| p.kind == "rail_grid" && p.id == "paint_tools") {
            let buttons = p.items[0].1;
            assert!((buttons.width() - (rail - 2.0 * size::GAP_S)).abs() <= 1.0, "{at}: buttons {buttons:?} in a rail of {rail}");
            assert!(p.outer.expand(0.5).x_range().contains(buttons.right()), "{at}: a tool is cut: {buttons:?} by {:?}", p.outer);
        }
        // Narrower than this the docks fold to icon strips by design.
        let least = (rail + size::DOCK_SIDE.min) / (1.0 - size::WORK_SHARE);
        if screen.width() < least + size::GAP_S {
            continue;
        }
        let colour = probes.iter().rev().find(|p| p.kind == "header" && p.id == "paint:colour");
        let colour = colour.unwrap_or_else(|| panic!("{at}: the Colour dock is folded"));
        let dock = colour.outer.left() - size::SPLIT;
        assert!(dock - rail >= screen.width() * size::WORK_SHARE - size::GAP_S, "{at}: the canvas is {} px wide", dock - rail);
        let find = |name: &str| {
            shapes.iter().find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == name && t.pos.x >= dock => Some((t.visual_bounding_rect(), c.clip_rect)),
                _ => None,
            })
        };
        // In the two-dock layout Brushes is an icon tab beside Layers.
        let names: &[&str] = if saved { &["Colour", "Brushes", "Layers"] } else { &["Colour", "Layers"] };
        for name in names {
            let (text, clip) = find(name).unwrap_or_else(|| panic!("{at}: {name} is not shown"));
            assert!(clip.expand(0.5).contains_rect(text) && screen.contains_rect(text), "{at}: {name} is cut: {text:?} by {clip:?}");
        }
    }
}
