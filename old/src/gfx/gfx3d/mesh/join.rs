//! Several meshes as one, each at a place of its own.
use super::{
    Mesh,
    choice::{Choice, count},
    draft::{Draft, Finished, Made},
    layers::{Layer, MATERIAL, Role, SHAPE},
};
use glam::Mat4;

impl Mesh {
    /// The meshes behind one another, moved by their matrices. `slots` says for a mesh, by its place in the list, which
    /// slot of the whole one of its material slots is.
    pub fn joined(parts: &[(&Mesh, Mat4)], slots: impl Fn(usize, i32) -> i32) -> Mesh {
        let parts: Vec<(Mesh, Mat4)> = parts.iter().map(|(m, place)| (m.placed(*place), *place)).collect();
        let (mut points, mut edges, mut face_start, mut corner_point) = (vec![], vec![], vec![0], vec![]);
        for (m, _) in &parts {
            let (first, corner) = (points.len() as u32, corner_point.len() as u32);
            points.extend_from_slice(m.points());
            edges.extend(m.edges().iter().map(|e| (e.0 + first, e.1 + first)));
            face_start.extend(m.face_start[1..].iter().map(|c| c + corner));
            corner_point.extend(m.corner_point.iter().map(|p| p + first));
        }
        // All edges come first, so that the layers on them need no new order.
        let mut out = Mesh::assemble(points, &edges, face_start, corner_point);
        let mut names: Vec<(Role, &str)> = vec![];
        for l in parts.iter().flat_map(|(m, _)| m.layers()) {
            if !names.contains(&(l.role, l.name.as_str())) {
                names.push((l.role, &l.name));
            }
        }
        if parts.iter().enumerate().any(|(i, _)| slots(i, 0) != 0) && !names.contains(&(Role::Material, "")) {
            names.push((Role::Material, ""));
        }
        for (role, name) in names {
            let of = |m: &'_ Mesh| m.layers().iter().position(|l| l.is(role, name));
            let lists: Vec<_> = parts.iter().map(|(m, _)| (m.size_of(role.domain()), of(m).map(|i| &m.layers()[i].values))).collect();
            out.layers.push(Layer { role, name: name.to_string(), values: role.line_up(&lists) });
        }
        if out.layer(MATERIAL, "").is_some() {
            let mut face = 0;
            let materials = out.layer_mut(MATERIAL, "");
            for (i, (m, _)) in parts.iter().enumerate() {
                for slot in &mut materials[face..face + m.face_count()] {
                    *slot = slots(i, *slot);
                }
                face += m.face_count();
            }
        }
        out
    }
    /// The mesh somewhere else. A matrix that mirrors turns the faces around, so that they still look out.
    pub fn placed(&self, place: Mat4) -> Mesh {
        if place == Mat4::IDENTITY {
            return self.clone();
        }
        let mut out = if place.determinant() < 0.0 { self.flip(&(0..self.face_count() as u32).collect()).mesh } else { self.clone() };
        for p in out.points_mut() {
            *p = place.transform_point3(*p);
        }
        let shapes: Vec<String> = self.layers().iter().filter(|l| l.role == Role::Shape).map(|l| l.name.clone()).collect();
        for name in shapes {
            for moved in out.layer_mut(SHAPE, &name) {
                *moved = place.transform_vector3((*moved).into()).to_array();
            }
        }
        out
    }
    /// Only the chosen pieces, with the points and edges they need.
    pub fn only(&self, chosen: &Choice) -> Finished {
        let (points, edges, faces) = (chosen.points(self), chosen.edges(self), chosen.faces(self));
        let mut draft = Draft::new(self);
        for f in (0..self.face_count() as u32).filter(|f| !faces.contains(f)) {
            draft.remove_face(f);
        }
        for (e, &(a, b)) in (0u32..).zip(self.edges()) {
            if edges.contains(&e) {
                draft.add_edge(a, b);
            } else {
                draft.remove_loose_edge(a, b);
            }
        }
        for p in 0..self.points().len() as u32 {
            if points.contains(&p) {
                draft.keep_point(p);
            } else {
                draft.remove_point(p);
            }
        }
        draft.finish()
    }
    /// Copies the chosen pieces to the same place. The copies are chosen.
    pub fn duplicate(&self, chosen: &Choice) -> Made {
        let copy = self.only(chosen);
        let mesh = Mesh::joined(&[(self, Mat4::IDENTITY), (&copy.mesh, Mat4::IDENTITY)], |_, slot| slot);
        let before = count(chosen.kind(), self);
        let choice = Choice::new(chosen.kind(), chosen.follow(self, &copy).pieces().iter().map(|p| p + before));
        let points = (0..self.points().len() as u32).map(Some).collect();
        let faces = (0..self.face_count() as u32).map(Some).collect();
        Made { done: Finished { mesh, points, faces }, choice }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/gfx/gfx3d/mesh/join/tests.rs"]
mod tests;
