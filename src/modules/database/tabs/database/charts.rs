use super::{
    Sheet,
    formula::{self, Area, Val},
};
use crate::theme;
use eframe::egui::{self, Color32, FontId, Rect, Stroke, pos2, vec2};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Chart {
    pub kind: u8,
    pub area: Area,
    pub title: String,
    pub at: [f32; 4],
}

const COLOURS: [Color32; 7] = [
    Color32::from_rgb(232, 132, 72),
    Color32::from_rgb(92, 160, 232),
    Color32::from_rgb(130, 196, 100),
    Color32::from_rgb(214, 96, 150),
    Color32::from_rgb(236, 186, 72),
    Color32::from_rgb(72, 170, 180),
    Color32::from_rgb(168, 120, 220),
];

pub struct Data {
    pub labels: Vec<String>,
    pub series: Vec<(String, Vec<f64>)>,
}

pub fn read(sheet: &Sheet, area: Area) -> Data {
    let book = formula::Book::new(&sheet.rows);
    let last_row = area.1.0.min(sheet.rows.len().saturating_sub(1));
    let last_col = area.1.1.min(sheet.cols.len().saturating_sub(1));
    let (r0, c0) = (area.0.0.min(last_row), area.0.1.min(last_col));
    let words = |r: usize, c: usize| matches!(book.value(r, c), Ok(Val::Text(_)));
    let headed = last_row > r0 && (c0..=last_col).skip(usize::from(last_col > c0)).any(|c| words(r0, c));
    let first = r0 + usize::from(headed);
    let named =
        last_col > c0 && (first..=last_row).any(|r| words(r, c0) || matches!(book.value(r, c0), Ok(Val::Num(_, formula::Unit::Date))));
    let rows: Vec<usize> = (first..=last_row).filter(|r| (c0..=last_col).any(|c| !book.raw(*r, c).trim().is_empty())).take(200).collect();
    let labels = rows.iter().map(|r| if named { book.shown(*r, c0) } else { format!("{}", r + 1) }).collect();
    let series = (c0 + usize::from(named)..=last_col)
        .take(7)
        .filter_map(|c| {
            let values: Vec<f64> = rows
                .iter()
                .map(|r| match book.value(*r, c) {
                    Ok(Val::Num(n, _)) if n.is_finite() => n,
                    _ => 0.0,
                })
                .collect();
            rows.iter().any(|r| matches!(book.value(*r, c), Ok(Val::Num(..)))).then(|| {
                let heading = if headed { book.shown(r0, c) } else { String::new() };
                (
                    if heading.is_empty() {
                        if sheet.cols[c].is_empty() { formula::column_name(c) } else { sheet.cols[c].clone() }
                    } else {
                        heading
                    },
                    values,
                )
            })
        })
        .collect();
    Data { labels, series }
}

fn draw(ui: &mut egui::Ui, rect: Rect, kind: u8, data: &Data) {
    let p = ui.painter_at(rect);
    let small = FontId::proportional(crate::theme::text::SMALL);
    if data.series.is_empty() || data.labels.is_empty() {
        p.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No numbers in these cells",
            FontId::proportional(crate::theme::text::BODY),
            theme::BONE3,
        );
        return;
    }
    let hover = ui.rect_contains_pointer(rect).then(|| ui.input(|i| i.pointer.hover_pos())).flatten();
    let mut tip = None;
    let names: Vec<String> = if kind == 2 { data.labels.clone() } else { data.series.iter().map(|s| s.0.clone()).collect() };
    let mut x = rect.left();
    for (k, name) in names.iter().enumerate().take(12) {
        let g = p.layout_no_wrap(name.chars().take(18).collect(), small.clone(), theme::BONE2);
        if x + g.size().x + 20.0 > rect.right() {
            break;
        }
        p.rect_filled(Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(8.0, 8.0)), 2.0, COLOURS[k % 7]);
        let w = g.size().x;
        p.galley(pos2(x + 12.0, rect.top()), g, theme::BONE2);
        x += w + 24.0;
    }
    let body = Rect::from_min_max(pos2(rect.left(), rect.top() + 20.0), rect.max);
    if kind == 2 {
        let values: Vec<f64> = data.series[0].1.iter().map(|v| v.max(0.0)).collect();
        let sum: f64 = values.iter().sum();
        if sum <= 0.0 {
            p.text(
                body.center(),
                egui::Align2::CENTER_CENTER,
                "A pie needs numbers above zero",
                FontId::proportional(crate::theme::text::BODY),
                theme::BONE3,
            );
            return;
        }
        let radius = body.width().min(body.height()) * 0.46;
        let centre = body.center();
        let mut start = -std::f32::consts::FRAC_PI_2;
        for (k, v) in values.iter().enumerate() {
            let sweep = (*v / sum) as f32 * std::f32::consts::TAU;
            let steps = (sweep / 0.05).ceil().max(1.0) as usize;
            for step in 0..steps {
                let a = start + sweep * step as f32 / steps as f32;
                let b = start + sweep * (step + 1) as f32 / steps as f32;
                p.add(egui::Shape::convex_polygon(
                    vec![centre, centre + vec2(a.cos(), a.sin()) * radius, centre + vec2(b.cos(), b.sin()) * radius],
                    COLOURS[k % 7],
                    Stroke::NONE,
                ));
            }
            if let Some(q) = hover {
                let d = q - centre;
                let mut angle = d.y.atan2(d.x);
                while angle < start {
                    angle += std::f32::consts::TAU;
                }
                if d.length() <= radius && angle < start + sweep {
                    tip = Some(format!("{}: {} ({:.1}%)", data.labels[k], formula::plain(*v), v / sum * 100.0));
                }
            }
            start += sweep;
        }
    } else {
        let low = data.series.iter().flat_map(|s| s.1.iter().copied()).fold(0.0f64, f64::min);
        let high = data.series.iter().flat_map(|s| s.1.iter().copied()).fold(0.0f64, f64::max);
        let span = (high - low).max(1e-9);
        let plot = Rect::from_min_max(pos2(body.left() + 52.0, body.top() + 6.0), pos2(body.right() - 6.0, body.bottom() - 18.0));
        if plot.width() < 20.0 || plot.height() < 20.0 {
            return;
        }
        let y = |v: f64| plot.bottom() - ((v - low) / span) as f32 * plot.height();
        for k in 0..=4 {
            let v = low + span * k as f64 / 4.0;
            p.line_segment([pos2(plot.left(), y(v)), pos2(plot.right(), y(v))], Stroke::new(1.0, theme::LINE));
            p.text(
                pos2(plot.left() - 6.0, y(v)),
                egui::Align2::RIGHT_CENTER,
                formula::plain((v * 100.0).round() / 100.0),
                small.clone(),
                theme::BONE3,
            );
        }
        let n = data.labels.len();
        let slot = plot.width() / n as f32;
        let every = (56.0 / slot).ceil().max(1.0) as usize;
        for (i, label) in data.labels.iter().enumerate() {
            if i % every == 0 {
                p.text(
                    pos2(plot.left() + slot * (i as f32 + 0.5), plot.bottom() + 4.0),
                    egui::Align2::CENTER_TOP,
                    label.chars().take(((slot * every as f32 / 6.5) as usize).max(3)).collect::<String>(),
                    small.clone(),
                    theme::BONE3,
                );
            }
        }
        for (k, (name, values)) in data.series.iter().enumerate() {
            let mut last = None;
            for (i, v) in values.iter().enumerate() {
                let middle = plot.left() + slot * (i as f32 + 0.5);
                if kind == 0 {
                    let w = (slot * 0.8 / data.series.len() as f32).max(1.0);
                    let x = middle - slot * 0.4 + w * k as f32;
                    let bar = Rect::from_two_pos(pos2(x, y(0.0)), pos2(x + w - 1.0, y(*v)));
                    p.rect_filled(bar, 2.0, COLOURS[k % 7]);
                    if hover.is_some_and(|q| bar.expand(1.0).contains(q)) {
                        tip = Some(format!("{} · {name}: {}", data.labels[i], formula::plain(*v)));
                    }
                } else {
                    let point = pos2(middle, y(*v));
                    if let Some(before) = last {
                        p.line_segment([before, point], Stroke::new(2.0, COLOURS[k % 7]));
                    }
                    p.circle_filled(point, 3.0, COLOURS[k % 7]);
                    if hover.is_some_and(|q| q.distance(point) < 8.0) {
                        tip = Some(format!("{} · {name}: {}", data.labels[i], formula::plain(*v)));
                    }
                    last = Some(point);
                }
            }
        }
    }
    if let Some(tip) = tip {
        egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), egui::Id::unique("db_chart_tip"), egui::PopupAnchor::Pointer)
            .show(|ui| ui.label(tip));
    }
}

const SMALLEST: egui::Vec2 = vec2(260.0, 160.0);

fn place(sheet: &Sheet, k: usize, step: (f32, f32), margin: f32) -> [f32; 4] {
    let c = &sheet.charts[k];
    let beside = margin + (c.area.1.1 as f32 + 1.0) * step.0 + 12.0;
    let down = (c.area.0.0 as f32 + 1.0) * step.1;
    let taken = sheet
        .charts
        .iter()
        .take(k)
        .filter(|o| o.at[2] > 0.0 && (o.at[0] - beside).abs() < 24.0)
        .map(|o| o.at[1] + o.at[3] + 10.0)
        .fold(down, f32::max);
    [beside, taken, 400.0, 240.0]
}

pub fn float(ui: &mut egui::Ui, sheet: &mut Sheet, origin: egui::Pos2, step: (f32, f32), margin: f32) -> Vec<Rect> {
    let mut remove = None;
    let mut front = None;
    let mut taken = vec![];
    let clip = ui.clip_rect();
    for k in 0..sheet.charts.len() {
        if sheet.charts[k].at[2] <= 0.0 {
            sheet.charts[k].at = place(sheet, k, step, margin);
        }
        let data = read(sheet, sheet.charts[k].area);
        let chart = &mut sheet.charts[k];
        let [x, y, w, h] = chart.at;
        let rect = Rect::from_min_size(origin + vec2(x, y), vec2(w.max(SMALLEST.x), h.max(SMALLEST.y)));
        taken.push(rect);
        let id = ui.scope_id().with(("db_chart", k));
        let back = ui.interact(rect, id.with("body"), egui::Sense::click_and_drag());
        if back.dragged() {
            let d = back.drag_delta();
            chart.at[0] = (chart.at[0] + d.x).max(0.0);
            chart.at[1] = (chart.at[1] + d.y).max(0.0);
        }
        if back.drag_started() || back.clicked() {
            front = Some(k);
        }
        if back.hovered() || back.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let p = ui.painter().with_clip_rect(clip);
        p.rect_filled(rect.translate(vec2(0.0, 3.0)), 8.0, Color32::from_black_alpha(90));
        p.rect_filled(rect, 8.0, theme::INK0);
        p.rect_stroke(
            rect,
            8.0,
            Stroke::new(1.0, if back.hovered() || back.dragged() { theme::EMBER } else { theme::LINE }),
            egui::StrokeKind::Inside,
        );
        let inner = rect.shrink(8.0);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).id_salt(id));
        child.set_clip_rect(rect.intersect(clip));
        child.horizontal(|ui| {
            let a = chart.area;
            ui.add(
                egui::TextEdit::singleline(&mut chart.title)
                    .id(egui::Id::unique(("db_chart_title", k)))
                    .hint_text(format!("Chart of {}:{}", formula::name_of(a.0.0, a.0.1), formula::name_of(a.1.0, a.1.1)))
                    .desired_width((inner.width() - 150.0).max(60.0)),
            );
            for (kind, name) in [(0u8, "Bar"), (1, "Line"), (2, "Pie")] {
                if ui.selectable_label(chart.kind == kind, name).clicked() {
                    chart.kind = kind;
                }
            }
            if theme::icon_btn(ui, "close", "").on_hover_text("Remove this chart").clicked() {
                remove = Some(k);
            }
        });
        let plot = Rect::from_min_max(pos2(inner.left(), inner.top() + 30.0), inner.max);
        draw(&mut child, plot.intersect(clip), chart.kind, &data);
        let grip = Rect::from_min_max(rect.max - vec2(14.0, 14.0), rect.max);
        let size = ui.interact(grip, id.with("grip"), egui::Sense::drag());
        if size.hovered() || size.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
        }
        if size.dragged() {
            let d = size.drag_delta();
            chart.at[2] = (rect.width() + d.x).max(SMALLEST.x);
            chart.at[3] = (rect.height() + d.y).max(SMALLEST.y);
        }
        for n in 1..4 {
            let off = n as f32 * 3.5;
            child.painter().line_segment([rect.max - vec2(off, 2.0), rect.max - vec2(2.0, off)], Stroke::new(1.0, theme::BONE3));
        }
    }
    if let Some(far) = taken.iter().copied().reduce(|a, b| a.union(b)) {
        ui.expand_to_include_rect(far);
    }
    if let Some(k) = remove {
        sheet.charts.remove(k);
    } else if let Some(k) = front
        && k + 1 < sheet.charts.len()
    {
        let c = sheet.charts.remove(k);
        sheet.charts.push(c);
    }
    taken
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/database/tabs/database/charts/tests.rs"]
mod tests;
