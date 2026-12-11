//! A status note painted on a canvas (a timeline, a graph): an icon and a line of text on an opaque plate, so the
//! grid and guide lines drawn under it stop at its edge instead of running through the letters.
use super::*;

const PAD_X: f32 = 10.0;
const PAD_Y: f32 = 5.0;
const ICON_W: f32 = 16.0;
const ROUND: f32 = 6.0;
const EDGE_ALPHA: u8 = 140;

/// Paints the plate centred on `centre`, kept inside `room`; returns its rectangle.
pub fn note_plate(p: &Painter, room: Rect, centre: Pos2, glyph_id: &str, text: &str, colour: Color32) -> Rect {
    let font = FontId::new(text::BODY, medium());
    let most = (room.width() - 2.0 * PAD_X - ICON_W - SPACE_S).max(0.0);
    let galley = p.layout(text.to_string(), font, colour, most);
    let size = vec2(PAD_X * 2.0 + ICON_W + SPACE_S + galley.size().x, PAD_Y * 2.0 + galley.size().y.max(ICON_W));
    let mut plate = Rect::from_center_size(centre, size);
    plate = plate.translate(vec2((room.left() - plate.left()).max(0.0) + (room.right() - plate.right()).min(0.0), 0.0));
    p.rect_filled(plate, ROUND, SURFACE);
    p.rect_stroke(plate, ROUND, Stroke::new(1.0, a(colour, EDGE_ALPHA)), StrokeKind::Inside);
    glyph(p, glyph_id, pos2(plate.left() + PAD_X + ICON_W / 2.0, plate.center().y), colour);
    p.galley(pos2(plate.left() + PAD_X + ICON_W + SPACE_S, plate.center().y - galley.size().y / 2.0), galley, colour);
    plate
}
