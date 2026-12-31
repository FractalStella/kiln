//! Face sets: parts of the surface with a number, to work on one alone. Faces without one have 0.
use super::super::{
    Mesh,
    choice::{Choice, Element},
    layers::{FACE_SET, MASK, Role},
};

/// A face belongs to the mask when its points are covered more than this, on average.
const COVERED: f32 = 0.5;

impl Mesh {
    pub fn face_set(&self, face: u32) -> i32 {
        self.layer(FACE_SET, "").map_or(0, |sets| sets[face as usize])
    }
    /// A number that no set has yet.
    pub fn next_face_set(&self) -> i32 {
        self.layer(FACE_SET, "").into_iter().flatten().copied().max().unwrap_or(0).max(0) + 1
    }
    /// Makes one set of what the mask covers. False when that is no whole face.
    pub fn set_from_mask(&mut self) -> bool {
        let Some(mask) = self.layer(MASK, "") else { return false };
        let is_covered = |f: &u32| {
            let points = self.face(*f);
            points.iter().map(|p| mask[*p as usize]).sum::<f32>() > COVERED * points.len() as f32
        };
        let faces: Vec<u32> = (0..self.face_count() as u32).filter(is_covered).collect();
        let set = self.next_face_set();
        self.put_in_set(&faces, set);
        !faces.is_empty()
    }
    fn put_in_set(&mut self, faces: &[u32], set: i32) {
        if faces.is_empty() {
            return;
        }
        let sets = self.layer_mut(FACE_SET, "");
        faces.iter().for_each(|f| sets[*f as usize] = set);
    }
    /// A set for each part that hangs together.
    pub fn sets_from_parts(&mut self) {
        let mut part = vec![0; self.points().len()];
        let mut count = 0;
        for p in 0..part.len() {
            if part[p] == 0 {
                count += 1;
                self.linked([p as u32]).into_iter().for_each(|q| part[q as usize] = count);
            }
        }
        let sets: Vec<i32> = (0..self.face_count() as u32).map(|f| part[self.face(f)[0] as usize]).collect();
        self.layer_mut(FACE_SET, "").copy_from_slice(&sets);
    }
    pub fn clear_sets(&mut self) {
        self.remove_layer(Role::FaceSet, "");
    }
    /// Puts all but one set aside.
    pub fn show_only_set(&mut self, set: i32) {
        let faces = (0..self.face_count() as u32).filter(|f| self.face_set(*f) == set).collect::<Vec<_>>();
        self.hide(&Choice::new(Element::Face, faces), true);
    }
    /// Covers all but one set with the mask.
    pub fn mask_all_but_set(&mut self, set: i32) {
        let mut mask = vec![1.0; self.points().len()];
        for f in (0..self.face_count() as u32).filter(|f| self.face_set(*f) == set) {
            self.face(f).iter().for_each(|p| mask[*p as usize] = 0.0);
        }
        self.layer_mut(MASK, "").copy_from_slice(&mask);
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/gfx/gfx3d/mesh/sculpt/sets/tests.rs"]
mod tests;
