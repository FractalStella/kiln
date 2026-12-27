use super::*;
#[test]
#[ignore = "dev tool: prints counts"]
fn counts() {
    let mut p = figure_prop(1, 0.0, 0.0);
    p.look.top = 3;
    p.look.bottom = 2;
    p.look.shoes = 2;
    p.look.hair_style = 4;
    let h = body_of(&p).unwrap();
    let rest = bulged(&p, h);
    let mut hist = [0usize; 17];
    for d in &h.dom {
        hist[*d as usize] += 1;
    }
    eprintln!("dom histogram {:?} verts {} tris {}", hist, h.v.len(), h.t.len());
    eprintln!("jy {:?}", (0..17).map(|j| (j, (h.inv_bind[j].inverse().w_axis.y * 100.0).round() / 100.0)).collect::<Vec<_>>());
    for pc in look::pieces(&p, h, &rest) {
        eprintln!("{} tris {}", pc.name, pc.t.len());
    }
}
