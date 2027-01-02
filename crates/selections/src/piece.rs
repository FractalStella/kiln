//! A piece of a layer that was lifted from it, and how pixels are cleared, filled and laid over others.

use kiln_layers::{Area, Part, Pixel, Pixels, Square};

use crate::selection::Selection;

/// Pixels that are on no layer, and where their upper left corner is on the canvas.
#[derive(Clone, Debug)]
pub struct Piece {
    pub at: [i32; 2],
    pub pixels: Pixels,
}

impl Piece {
    /// What is selected of a layer, each pixel with the part of its opacity that is.
    pub fn of(pixels: &Pixels, selection: &Selection) -> Piece {
        let area = selection.area().meet(&pixels.area());
        let mut rows = pixels.read(area);
        if !selection.is_rectangle() {
            rows.iter_mut().zip(selection.covers(area)).for_each(|(pixel, cover)| *pixel = taken(*pixel, cover));
        }
        Piece {
            at: [area.x, area.y],
            pixels: Pixels::from_rows([area.w, area.h].map(|side| side as u32), &rows).unwrap_or(Pixels::new([0; 2])),
        }
    }

    /// Where it lies.
    pub fn area(&self) -> Area {
        let [w, h] = self.pixels.size().map(|side| side as i32);
        Area::new(self.at[0], self.at[1], w, h)
    }

    /// With its corner somewhere else.
    pub fn moved_to(&self, at: [i32; 2]) -> Piece {
        Piece { at, ..self.clone() }
    }
}

/// The part of a pixel that is selected.
fn taken(pixel: Pixel, cover: u8) -> Pixel {
    match cover {
        0 => [0; 4],
        u8::MAX => pixel,
        _ => [pixel[0], pixel[1], pixel[2], (u32::from(pixel[3]) * u32::from(cover) / 255) as u8],
    }
}

/// What stays of a pixel when the part of it that is selected is taken away.
fn left(pixel: Pixel, cover: u8) -> Pixel {
    match cover {
        0 => pixel,
        u8::MAX => [0; 4],
        _ => [pixel[0], pixel[1], pixel[2], (u32::from(pixel[3]) * (255 - u32::from(cover)) / 255) as u8],
    }
}

/// Changes what is selected, in an area. `f` gets each pixel and how much of it is selected, which is never nothing.
fn change(pixels: &mut Pixels, area: Area, selection: &Selection, f: impl Fn(Pixel, u8) -> Pixel + Sync) {
    let area = area.meet(&selection.area());
    // A square that stays as it was takes no room in undo.
    let changes = |pixels: &Pixels, part: &Part| {
        let square = pixels.square(part.square);
        part.rows().any(|([x, y], row)| {
            row.zip(x..).any(|(place, x)| {
                let (pixel, cover) = (square.map_or(pixels.empty(), |square| square[place]), selection.cover([x, y]));
                cover > 0 && f(pixel, cover) != pixel
            })
        })
    };
    let parts: Vec<Part> = pixels.parts(area).filter(|part| changes(pixels, part)).collect();
    pixels.change_where(
        area,
        |part| parts.iter().any(|other| other.square == part.square),
        |part, square: &mut Square| {
            for ([x, y], row) in part.rows() {
                for (pixel, x) in square[row].iter_mut().zip(x..) {
                    match selection.cover([x, y]) {
                        0 => {}
                        cover => *pixel = f(*pixel, cover),
                    }
                }
            }
        },
    );
    pixels.tidy(area);
}

/// Takes away what is selected.
pub fn clear(pixels: &mut Pixels, selection: &Selection) {
    clear_in(pixels, selection.area(), selection);
}

/// The same in an area only.
pub fn clear_in(pixels: &mut Pixels, area: Area, selection: &Selection) {
    change(pixels, area, selection, left);
}

/// Paints what is selected with a colour. With `lock_opacity` every pixel keeps its own.
pub fn fill(pixels: &mut Pixels, selection: &Selection, colour: Pixel, lock_opacity: bool) {
    if lock_opacity {
        recolour(pixels, selection, colour);
    } else {
        change(pixels, selection.area(), selection, |under, cover| over(under, taken(colour, cover)));
    }
}

/// Gives what is selected a colour, while every pixel keeps its opacity.
pub fn recolour(pixels: &mut Pixels, selection: &Selection, colour: Pixel) {
    change(pixels, selection.area(), selection, |pixel, cover| {
        let much = u32::from(cover) * u32::from(colour[3]) / 255;
        if much == 0 || pixel[3] == 0 {
            return pixel;
        }
        let [r, g, b] = [0, 1, 2].map(|n| ((u32::from(pixel[n]) * (255 - much) + u32::from(colour[n]) * much + 127) / 255) as u8);
        [r, g, b, pixel[3]]
    });
}

/// A pixel laid over another. Pieces always mixed like this, in the colours as they are stored: [`kiln_brushes::blend::over`],
/// which fills and strokes use, mixes as the canvas says.
fn over(under: Pixel, top: Pixel) -> Pixel {
    if top[3] == 0 {
        return under;
    }
    if top[3] == u8::MAX || under[3] == 0 {
        return top;
    }
    let part = f32::from(top[3]) / 255.0;
    let below = f32::from(under[3]) / 255.0 * (1.0 - part);
    let all = part + below;
    let [r, g, b] = [0, 1, 2].map(|n| ((f32::from(top[n]) * part + f32::from(under[n]) * below) / all).round() as u8);
    [r, g, b, (all * 255.0).round() as u8]
}

/// Lays a piece over the pixels of a layer.
pub fn lay(pixels: &mut Pixels, piece: &Piece) {
    lay_in(pixels, piece.area(), piece);
}

/// The same in an area only.
pub fn lay_in(pixels: &mut Pixels, area: Area, piece: &Piece) {
    let area = area.meet(&piece.area());
    let has_paint = |part: &Part| {
        let mut parts = piece.pixels.parts(from(piece, part.area));
        parts.any(|part| match piece.pixels.square(part.square) {
            Some(square) => part.rows().any(|(_, row)| square[row].iter().any(|pixel| pixel[3] > 0)),
            None => piece.pixels.empty()[3] > 0,
        })
    };
    pixels.change_where(area, has_paint, |part, square| {
        let rows = piece.pixels.read(from(piece, part.area));
        for (row, (_, to)) in rows.chunks_exact(part.area.w as usize).zip(part.rows()) {
            square[to].iter_mut().zip(row).for_each(|(under, top)| *under = over(*under, *top));
        }
    });
}

/// Puts a piece in the place of what is there, with its see-through pixels too.
pub fn put(pixels: &mut Pixels, piece: &Piece) {
    let area = piece.area().meet(&pixels.area());
    let changes = |pixels: &Pixels, part: &Part| pixels.read(part.area) != piece.pixels.read(from(piece, part.area));
    let parts: Vec<Part> = pixels.parts(area).filter(|part| changes(pixels, part)).collect();
    pixels.change_where(
        area,
        |part| parts.iter().any(|other| other.square == part.square),
        |part, square| {
            let rows = piece.pixels.read(from(piece, part.area));
            for (row, (_, to)) in rows.chunks_exact(part.area.w as usize).zip(part.rows()) {
                square[to].copy_from_slice(row);
            }
        },
    );
}

/// Where an area of the canvas is on a piece.
fn from(piece: &Piece, area: Area) -> Area {
    Area { x: area.x - piece.at[0], y: area.y - piece.at[1], ..area }
}
