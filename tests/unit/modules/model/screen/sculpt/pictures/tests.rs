use super::*;

#[test]
fn the_picture_of_every_brush_shows_what_it_does() {
    let (w, h) = (SIZE.x as usize * PER_POINT, SIZE.y as usize * PER_POINT);
    let all: Vec<_> = Does::all().map(|(does, id, _)| (id, draw(*does, w, h))).collect();
    for (id, px) in &all {
        let greys = || px.chunks_exact(4).map(|p| p[1]);
        assert!(px.chunks_exact(4).filter(|p| p[3] == 255).count() > w * h * 9 / 10, "{id} is full");
        assert!(greys().max().unwrap() - greys().min().unwrap() > 20, "{id} shows something");
    }
    for (i, (a, pa)) in all.iter().enumerate() {
        assert!(all[..i].iter().all(|(_, pb)| pa != pb), "{a} looks like another");
    }
}
