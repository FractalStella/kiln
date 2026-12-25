//! On or off, and one of a few round marks: the box with a tick that `Checkbox`, `RadioButton` and `switch` all draw.
use crate::theme::{self, look};
use eframe::egui::*;

/// How far a tick box is filled in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Off,
    On,
    /// On for some of the things it stands for.
    Some,
}

impl From<bool> for Mark {
    fn from(on: bool) -> Self {
        if on { Mark::On } else { Mark::Off }
    }
}

/// The corner of a tick box.
const CORNER: f32 = 3.0;

/// Draws the box alone (`round` for one of several), for a row that lays out its own label.
pub fn tick(p: &Painter, rect: Rect, round: bool, mark: Mark, state: look::State) {
    let corner = if round { rect.width() / 2.0 } else { CORNER };
    if mark == Mark::Off {
        p.rect_filled(rect, corner, state.control_fill());
        // The fill alone is nearly invisible on a bar or in a menu.
        p.rect_stroke(rect, corner, Stroke::new(theme::BORDER_WIDTH, theme::a(theme::TEXT_MUTED, 130)), StrokeKind::Inside);
        return;
    }
    p.rect_filled(rect, corner, theme::ACCENT_FILL);
    match (round, mark) {
        (true, _) => {
            p.circle_filled(rect.center(), rect.width() * 0.2, theme::TEXT_ON_ACCENT);
        }
        (_, Mark::Some) => theme::glyph_sized(p, "minus", rect.center(), theme::TEXT_ON_ACCENT, theme::size::BADGE),
        _ => theme::glyph_sized(p, "check", rect.center(), theme::TEXT_ON_ACCENT, theme::size::BADGE),
    }
}

/// How a marked control lays out its label.
pub(super) struct Label<'a> {
    pub atoms: Atoms<'a>,
    /// What screen readers hear when there is no label.
    pub name: &'a str,
    /// Cut the label with "…" where the room ends, whole on hover.
    pub cut: bool,
}

/// A mark with its label: `clicked` changes the value on a click and says what to show.
pub(super) fn marked(ui: &mut Ui, label: Label<'_>, round: bool, clicked: impl FnOnce(&mut Response) -> Mark) -> Response {
    let Label { mut atoms, name, cut } = label;
    let side = ui.spacing().icon_width;
    let text = atoms.text().map(String::from).filter(|t| !t.is_empty()).unwrap_or_else(|| name.to_owned());
    let spot = IdSalt::new("mark");
    let line = ui.spacing().interact_size.y;
    // A box with no label beside it (an empty one too) is easier to hit as wide as its row is high.
    let bare = atoms.iter_kinds().all(|k| matches!(k, AtomKind::Text(t) if t.is_empty()));
    if bare {
        atoms = Atoms::default();
    }
    let wide = if bare { side.max(line) } else { side };
    atoms.push_left(Atom::custom(spot, vec2(wide, line)));
    let mut layout = WidgetAtom::new(atoms).sense(Sense::click());
    if cut {
        layout = layout.wrap_mode(TextWrapMode::Truncate);
    }
    let mut made = layout.allocate(ui);
    let mark = clicked(&mut made.response);
    let role = if round { Role::RadioButton } else { Role::CheckBox };
    made.response.widget_info(|| match mark {
        Mark::Some => WidgetInfo::labeled(role, ui.is_enabled(), &text),
        _ => WidgetInfo::selected(role, ui.is_enabled(), mark == Mark::On, &text),
    });
    let elided = cut && made.container.iter_texts().any(|g| g.elided);
    let state = look::State::of(&made.response, false);
    made.container.fallback_text_color = if state == look::State::Off { theme::TEXT_MUTED } else { theme::TEXT };
    let out = made.paint(ui);
    if let Some(r) = out.rect(spot) {
        tick(ui.painter(), Rect::from_center_size(pos2(r.left() + side / 2.0, r.center().y), Vec2::splat(side)), round, mark, state);
    }
    theme::focus_ring(ui, &out.response);
    if elided { out.response.on_hover_text(text) } else { out.response }
}

/// The one switch: turns `on` over on a click (`changed()` is then set). `label` may be empty where a row already
/// names it; `tip` then names it for screen readers.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str, tip: &str) -> Response {
    let atoms = if label.is_empty() { Atoms::default() } else { Atoms::new(label) };
    let name = if tip.is_empty() { "On / off" } else { tip };
    let resp = marked(ui, Label { atoms, name, cut: true }, false, |r| {
        if r.clicked() {
            *on = !*on;
            r.mark_changed();
        }
        (*on).into()
    });
    let resp = super::finish(ui, resp);
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
