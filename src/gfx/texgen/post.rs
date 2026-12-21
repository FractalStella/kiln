use super::{
    defs::{self, FilterDef},
    lab::{Lab, LabTex},
    ui::{self, Change, Vals},
};
use eframe::egui;
use serde::{Deserialize, Serialize};

const STACK: &[&str] = &["hsb", "levels", "blur", "sharpen", "posterize", "dither", "psx15", "palette", "noise", "seamless"];
fn fdef(id: &str) -> &'static FilterDef {
    defs::FILTERS.iter().find(|f| f.id == id).unwrap()
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Step {
    pub id: String,
    pub on: bool,
    pub vals: Vals,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct PostFx {
    pub steps: Vec<Step>,
}
impl Default for PostFx {
    fn default() -> Self {
        PostFx {
            steps: STACK
                .iter()
                .map(|id| {
                    let f = fdef(id);
                    Step { id: (*id).into(), on: false, vals: Vals::new(f.params, f.colors) }
                })
                .collect(),
        }
    }
}
impl PostFx {
    #[cfg(test)]
    pub fn any(&self) -> bool {
        self.steps.iter().any(|s| s.on)
    }
    pub fn fix(&mut self) {
        let d = PostFx::default();
        for (i, s) in d.steps.into_iter().enumerate() {
            match self.steps.iter_mut().find(|x| x.id == s.id) {
                Some(x) => x.vals.fit(fdef(&x.id).params, fdef(&x.id).colors),
                None => self.steps.insert(i.min(self.steps.len()), s),
            }
        }
    }
    pub fn apply(&self, lab: &Lab, bufs: [&LabTex; 3]) -> usize {
        let mut cur = 0usize;
        for s in self.steps.iter().filter(|s| s.on) {
            let f = fdef(&s.id);
            let other = |c: usize| if c == 1 { 2 } else { 1 };
            let pal: Vec<[u8; 3]> = if f.kind == defs::F_PALETTE {
                defs::PALETTES[(s.vals.p[0].round() as usize).min(defs::PALETTES.len() - 1)].1.iter().map(|h| defs::hex_rgb(h)).collect()
            } else {
                vec![]
            };
            if f.kind == defs::F_BLUR_H {
                let d1 = other(cur);
                lab.filter(defs::F_BLUR_H, &s.vals.p, &s.vals.c, &pal, 0, bufs[cur], bufs[d1]);
                let d2 = if cur == 0 { 2 } else { cur };
                let d2 = if d2 == d1 { other(d1) } else { d2 };
                lab.filter(defs::F_BLUR_V, &s.vals.p, &s.vals.c, &pal, 0, bufs[d1], bufs[d2]);
                cur = d2;
            } else {
                let d = other(cur);
                let seed = if f.kind == defs::F_NOISE { s.vals.p[1] as u32 } else { 0 };
                lab.filter(f.kind, &s.vals.p, &s.vals.c, &pal, seed, bufs[cur], bufs[d]);
                cur = d;
            }
        }
        cur
    }
    pub fn ui(&mut self, ui: &mut egui::Ui) -> Change {
        let mut ch = Change::default();
        for s in &mut self.steps {
            let f = fdef(&s.id);
            ui.horizontal(|ui| {
                let r = crate::theme::kit::checkbox(ui, &mut s.on, f.name);
                ch = ch.or(Change { changed: r.changed(), released: r.changed() });
            });
            if s.on {
                ui.indent(f.id, |ui| {
                    if f.kind == defs::F_PALETTE {
                        let mut i = s.vals.p[0].round() as usize;
                        crate::theme::kit::ComboBox::from_id_salt("pal_sel").selected_text(defs::PALETTES[i].0).show_ui(ui, |ui| {
                            for (k, p) in defs::PALETTES.iter().enumerate() {
                                if crate::theme::kit::selectable_value(ui, &mut i, k, p.0).clicked() {
                                    s.vals.p[0] = k as f32;
                                    ch = ch.or(Change { changed: true, released: true });
                                }
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for h in defs::PALETTES[i].1 {
                                let c = defs::hex_rgb(h);
                                let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                                ui.painter().rect_filled(r, 1.0, egui::Color32::from_rgb(c[0], c[1], c[2]));
                            }
                        });
                    } else {
                        ch = ch.or(ui::params_ui(ui, f.params, f.colors, &mut s.vals));
                    }
                });
            }
        }
        ch
    }
}
