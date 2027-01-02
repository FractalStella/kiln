//! The window that makes a canvas larger or smaller.
use crate::module::Paint;
use crate::size::{LEAST_SIDE, MOST_SIDE};
use egui::{Context, Grid, Sense, Ui, Vec2, ViewportId, vec2};
use kiln_controls::choice::{self, Choice};
use kiln_controls::dialog::{Answer, Dialog};
use kiln_controls::tip::{self, group_on_if};
use kiln_controls::{Button, Number, Tick, by_hand};
use kiln_layers::{Area, Reshape};
use kiln_look::Icon;
use kiln_look::colours::CONTROL;
use kiln_look::sizes::gap;
use kiln_look::states::{self, State};
use kiln_nodes::board::Place;
use kiln_window::Requests;

/// Sizes that are one click away, in percent of the canvas.
const PERCENTS: [u32; 3] = [25, 50, 200];
/// A field of the picture that says which part stays.
const FIELD: f32 = 18.0;
/// How wide a number is.
const NUMBER: f32 = 120.0;

/// What happens to the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Smooth,
    Pixels,
    /// It stays as it is, and edges are cut or added.
    Room,
}

/// The open window.
pub struct Resizing {
    pub canvas: Place,
    pub window: ViewportId,
    /// As large as the canvas is, and as it is to be.
    was: [u32; 2],
    size: [u32; 2],
    how: How,
    /// Both sides change together.
    keeps_shape: bool,
    /// Which part stays when edges are cut: across and down, 0 to 2.
    stays: [i32; 2],
}

/// A size scaled to fit where no side can be longer than the most.
pub fn fitted(size: [f64; 2]) -> [u32; 2] {
    let most = f64::from(MOST_SIDE);
    let by = (most / size[0]).min(most / size[1]).min(1.0);
    size.map(|side| (side * by).round().clamp(1.0, most) as u32)
}

/// What was typed, in the shape of the canvas as it `was`: the side that changed leads.
pub fn in_shape(was: [u32; 2], before: [u32; 2], now: [u32; 2]) -> [u32; 2] {
    let Some(lead) = (0..2).find(|n| now[*n] != before[*n]) else { return now };
    let by = f64::from(now[lead]) / f64::from(was[lead].max(1));
    fitted(was.map(|side| f64::from(side) * by))
}

impl Resizing {
    pub fn new(canvas: Place, size: [u32; 2], window: ViewportId) -> Resizing {
        Resizing { canvas, window, was: size, size, how: How::Smooth, keeps_shape: true, stays: [1; 2] }
    }

    /// What is done to the canvas.
    pub fn reshape(&self) -> Reshape {
        match self.how {
            How::Smooth | How::Pixels => Reshape::Size { size: self.size, smooth: self.how == How::Smooth },
            How::Room => {
                let sides = self.size.map(|side| side as i32);
                // By how much the picture moves to the right and down.
                let [x, y] = [0, 1].map(|n| (sides[n] - self.was[n] as i32) * self.stays[n] / 2);
                Reshape::Frame(Area::new(-x, -y, sides[0], sides[1]))
            }
        }
    }

    fn show(&mut self, ctx: &Context) -> Answer {
        let is_possible = self.size.iter().all(|side| (LEAST_SIDE..=MOST_SIDE).contains(side));
        let dialog = Dialog::new("Resize the canvas").main("Resize").icon(Icon::Fit).tip("All its layers, guides and rulers go along");
        dialog.show(ctx, |ui, buttons| {
            buttons.off_when(!is_possible, format!("Each side has to have {LEAST_SIDE} to {MOST_SIDE} pixels"));
            ui.spacing_mut().item_spacing.y = gap::M;
            let before = self.size;
            ui.horizontal(|ui| {
                for (n, name) in ["Width", "Height"].into_iter().enumerate() {
                    let number = Number::new(&mut self.size[n], name).range(1..=MOST_SIDE).before(if n == 0 { "W " } else { "H " });
                    number.unit(" px").size(vec2(NUMBER, 0.0)).show(ui);
                }
            });
            let scales = self.how != How::Room;
            if scales && self.keeps_shape {
                self.size = in_shape(self.was, before, self.size);
            }
            group_on_if(ui, scales, "Only when the picture is scaled", |ui| {
                ui.horizontal(|ui| {
                    Tick::new(&mut self.keeps_shape, "Keep its shape").show(ui);
                    for percent in PERCENTS {
                        let tip = format!("Of the canvas as it is now, and at most {MOST_SIDE} px a side");
                        if Button::quiet(format!("{percent} %")).tip(tip).show(ui).clicked() {
                            self.size = fitted(self.was.map(|side| f64::from(side * percent) / 100.0));
                        }
                    }
                });
            });
            let ways = [
                Choice::new(How::Smooth, "Scale smooth").with_icon(Icon::Blend).tip("Scales the picture smoothly"),
                Choice::new(How::Pixels, "Scale hard pixels").with_icon(Icon::Pixels).tip("Every pixel keeps its edges, for pixel art"),
                Choice::new(How::Room, "Cut or add room").with_icon(Icon::Crop).tip("The picture stays as it is"),
            ];
            choice::even_row(ui, &mut self.how, &ways);
            // Always there, so that nothing moves when another way is picked.
            group_on_if(ui, !scales, "Only for Cut or add room", |ui| {
                ui.horizontal(|ui| {
                    stays(ui, &mut self.stays);
                    ui.label("Which part of the picture stays where it is");
                });
            });
        })
    }
}

/// Nine fields: which part of the picture stays where it is.
fn stays(ui: &mut Ui, stays: &mut [i32; 2]) {
    const NAMES: [[&str; 3]; 3] =
        [["Upper left", "Top", "Upper right"], ["Left", "Middle", "Right"], ["Lower left", "Bottom", "Lower right"]];
    Grid::new("paint_resize_stays").spacing(Vec2::splat(gap::XS)).min_col_width(FIELD).min_row_height(FIELD).show(ui, |ui| {
        for (down, names) in NAMES.iter().enumerate() {
            for (across, name) in names.iter().enumerate() {
                let own = [across as i32, down as i32];
                let hit = by_hand::area_chosen(ui, Vec2::splat(FIELD), Sense::click(), name, *stays == own);
                states::tile(ui.painter(), hit.rect, State::row(*stays == own, hit.hovered()), CONTROL);
                states::focus_ring(ui, &hit);
                if tip::titled(hit, name, "This part of the picture stays where it is").clicked() {
                    *stays = own;
                }
            }
            ui.end_row();
        }
    });
}

impl Paint {
    /// Draws the window while it is open.
    pub(crate) fn resize_window(&mut self, ctx: &Context, kiln: &mut Requests) {
        let Some(resizing) = &mut self.resizing else { return };
        match resizing.show(ctx) {
            Answer::Waiting => return,
            Answer::Main if resizing.size != resizing.was => {
                let (canvas, how) = (resizing.canvas, resizing.reshape());
                self.reshape(canvas, &how, "Resize the canvas", kiln);
            }
            _ => {}
        }
        self.resizing = None;
    }
}
