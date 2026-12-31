//! Clone stamp: what it copies, and from where.
use super::super::Modelling;
use super::{Does, ELSEWHERE, WHOLE};
use crate::{
    gfx::{
        brush::{model::Brush, wet::Flat},
        gfx3d::pick::Ray,
        picture::{
            coat,
            soft::{Paints, Source},
        },
    },
    modules::model::doc::Id,
    theme::{self, kit},
};
use eframe::egui::{self, Rect, vec2};
use glam::Vec2;
use rayon::prelude::*;
use std::sync::Arc;

/// How far from what Clone stamp copies the nearest pixel that shows it can be, in texels: a coarse view skips many.
const COPIED_NEAR: f32 = 64.0;

/// How Clone stamp copies.
#[derive(Default)]
pub(super) struct Copying {
    /// A sheet and the place on it, in texels.
    from: Option<(Id, Vec2)>,
    /// A stroke goes on from where the last one stopped.
    is_aligned: bool,
    /// Copies every layer as it shows, not the current one alone.
    is_whole: bool,
    /// How far from the brush the last stroke copied, and in which view.
    last: Option<((i32, i32), Seen)>,
}
/// The flat picture of a sheet, or the model as the camera shows it: the rays through two corners of the view, and its size.
#[derive(Clone, Copy, PartialEq)]
enum Seen {
    Flat(Id),
    Model(Ray, Ray, Vec2),
}

impl Copying {
    /// Another scene is open.
    pub(super) fn forget(&mut self) {
        (self.from, self.last) = (None, None);
    }
    pub(super) fn rows(&mut self, ui: &mut egui::Ui) {
        // Paint's words for the same choice.
        kit::prop_row(ui, "Copies", "", |ui| {
            let ways = [
                (false, "face", "This layer", "Copy the current layer alone"),
                (true, "layers", "All layers", "Copy the picture as it shows"),
            ];
            theme::segmented_icons(ui, &mut self.is_whole, &ways);
        });
        kit::prop_row(ui, "Aligned", "A stroke goes on from where the last one stopped, until you turn the view", |ui| {
            theme::named(ui.add(kit::Checkbox::without_text(&mut self.is_aligned)), "Aligned");
        });
    }
}

/// The pixel that shows what is nearest to `place`, a place on a sheet of `size`, which repeats.
pub(super) fn nearest(places: &[Vec2], place: Vec2, size: Vec2) -> Option<usize> {
    let far = |k: usize| {
        let way = places[k] - place;
        (way - (way / size).round() * size).length_squared()
    };
    let near = (0..places.len()).into_par_iter().filter(|k| places[*k].is_finite()).map(|k| (far(k), k));
    near.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|(far, _)| *far <= COPIED_NEAR * COPIED_NEAR).map(|(_, k)| k)
}

impl Modelling {
    /// The view that a stroke is drawn in.
    fn seen(&self, sheet: Id, is_flat: bool) -> Seen {
        if is_flat {
            return Seen::Flat(sheet);
        }
        let eye = self.view.eye();
        Seen::Model(eye.ray(Vec2::ZERO), eye.ray(eye.size), eye.size)
    }
    /// What a brush that copies reads, for a stroke that begins at `at`: one for each side, none for any other brush.
    /// `places` says what shows in the view, and is empty over the flat picture.
    pub(super) fn sources(&mut self, sheet: Id, at: (f32, f32), places: &[Vec<Vec2>], brush: &Brush) -> Result<Vec<Source>, &'static str> {
        if !Paints::of(brush).copies() {
            return Ok(vec![]);
        }
        let copying = &self.texture.copying;
        let place = copying.from.filter(|(of, _)| *of == sheet).map(|(_, place)| place).ok_or("Alt+click what to copy first")?;
        let seen = self.seen(sheet, places.is_empty());
        let goes_on = copying.last.filter(|(_, last)| copying.is_aligned && *last == seen).map(|(off, _)| off);
        let size = self.view.px();
        let size = (size.0 as i32, size.1 as i32);
        let off = match (goes_on, places.first()) {
            (Some(off), _) => off,
            (None, first) => {
                let from = match first {
                    None => place,
                    Some(places) => {
                        let k = nearest(places, place, self.sheet_size())
                            .ok_or("What Clone stamp copies is out of sight: turn to it, or Alt+click another place")?;
                        Vec2::new((k % size.0 as usize) as f32, (k / size.0 as usize) as f32)
                    }
                };
                let off = (from - Vec2::from(at)).round();
                (off.x as i32, off.y as i32)
            }
        };
        let whole = |places: Option<&Vec<Vec2>>| {
            let painting = self.view.paintings.get(sheet).filter(|_| copying.is_whole)?;
            let (px, (w, h)) = (painting.stack.flat(&painting.live), painting.size());
            Some(Arc::new(match places {
                None => Flat { w, h, px },
                Some(places) => Flat { w: size.0, h: size.1, px: coat::shown(size, places, (&px, (w, h))) },
            }))
        };
        let out = if places.is_empty() {
            vec![Source { off, all: whole(None) }]
        } else {
            places.iter().map(|places| Source { off, all: whole(Some(places)) }).collect()
        };
        self.texture.copying.last = Some((off, seen));
        Ok(out)
    }
    /// Remembers what Clone stamp copies.
    pub(super) fn copy_from(&mut self, sheet: Id, at: (f32, f32), is_flat: bool) {
        let place = if is_flat {
            Some(Vec2::from(at))
        } else {
            let Some(surface) = self.surface(sheet) else { return };
            let w = self.sheet_size().x as u32;
            self.texel_at(&surface, at.into()).map(|t| Vec2::new((t.i % w) as f32, (t.i / w) as f32) + 0.5)
        };
        match place {
            Some(place) => (self.texture.copying.from, self.texture.copying.last) = (Some((sheet, place)), None),
            None => self.refused = Some(ELSEWHERE),
        }
    }
    /// Where Clone stamp copies from, in either view: with Aligned it goes along with the mouse.
    pub(in super::super) fn copies_mark(&mut self, ui: &egui::Ui, rect: Rect, is_flat: bool) {
        let Some((sheet, place)) = self.texture.copying.from.filter(|_| self.texture.does == Does::Clone) else { return };
        if self.sheet() != Some(sheet) {
            return;
        }
        let seen = self.seen(sheet, is_flat);
        let copying = &self.texture.copying;
        let goes_on = copying.last.filter(|(_, last)| (copying.is_aligned || self.is_stroking()) && *last == seen);
        let mouse = ui.input(|i| i.pointer.hover_pos()).filter(|p| rect.contains(*p));
        let at = if let (Some((off, _)), Some(mouse)) = (goes_on, mouse) {
            // The distance is in texels, or in pixels of the view.
            let one = if is_flat {
                self.to_screen(Vec2::X, rect, true).x - self.to_screen(Vec2::ZERO, rect, true).x
            } else {
                rect.width() / self.view.px().0 as f32
            };
            mouse + vec2(off.0 as f32, off.1 as f32) * one
        } else if is_flat {
            let at = place / self.sheet_size();
            self.flat.view.to_screen(rect, WHOLE, vec2(at.x, at.y))
        } else {
            let Some(on) = self.surface(sheet).and_then(|surface| surface.sheet.on_mesh(place)) else { return };
            let (at, _, is_ahead) = self.view.cam.project(on, Vec2::new(rect.width(), rect.height()));
            if !is_ahead {
                return;
            }
            rect.min + vec2(at.x, at.y)
        };
        crate::ui::canvas2d::source_mark(&ui.painter_at(rect), at, self.texture.width() / 2.0);
    }
}
