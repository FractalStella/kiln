use super::*;

fn png(w: u32, h: u32, rgba: &[u8]) -> Packed {
    Packed::new(crate::imgfmt::png(w, h, rgba, image::ExtendedColorType::Rgba8).unwrap())
}

fn wait(p: &mut Pictures, ctx: &egui::Context, items: &[Item]) {
    let start = std::time::Instant::now();
    while p.busy() {
        assert!(start.elapsed().as_secs() < 20, "the picture was never read");
        std::thread::sleep(std::time::Duration::from_millis(2));
        p.receive(ctx, items);
    }
}

#[test]
fn a_picture_is_read_in_the_background_and_a_broken_one_says_so() {
    let ctx = egui::Context::default();
    let mut p = Pictures::default();
    let good = png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255]);
    let bad = Packed::new(good.bytes()[..good.bytes().len() - 20].to_vec());
    let items = [
        Item { id: 1, w: 2, h: 1, file: Some(good), ..Item::default() },
        Item { id: 2, w: 2, h: 1, file: Some(bad), ..Item::default() },
        Item { id: 3, w: 2, h: 1, ..Item::default() },
    ];
    assert_eq!(p.view(&ctx, &items[0], true), View::Reading);
    assert_eq!(p.view(&ctx, &items[1], true), View::Reading);
    assert_eq!(p.view(&ctx, &items[2], true), View::Broken, "a picture without its file");
    wait(&mut p, &ctx, &items);
    assert!(matches!(p.view(&ctx, &items[0], true), View::Ready(_)));
    assert_eq!(p.view(&ctx, &items[1], true), View::Broken);
    assert_eq!(p.colours(1, 8).unwrap().len(), 2);
}

#[test]
fn a_new_look_shows_at_once_and_is_finished_when_the_slider_rests() {
    let ctx = egui::Context::default();
    let mut p = Pictures::default();
    let mut items = [Item { id: 1, w: 1, h: 1, file: Some(png(1, 1, &[200, 100, 50, 255])), ..Item::default() }];
    p.view(&ctx, &items[0], true);
    wait(&mut p, &ctx, &items);
    items[0].contrast = 40.0;
    assert!(matches!(p.view(&ctx, &items[0], false), View::Ready(_)));
    assert!(!p.busy(), "the full picture waits while the slider moves");
    p.view(&ctx, &items[0], true);
    assert!(p.busy());
}

#[test]
fn a_number_used_again_shows_its_new_picture() {
    let ctx = egui::Context::default();
    let mut p = Pictures::default();
    let mut items = [Item { id: 1, w: 1, h: 1, file: Some(png(1, 1, &[200, 0, 0, 255])), ..Item::default() }];
    p.view(&ctx, &items[0], true);
    wait(&mut p, &ctx, &items);
    items[0].file = Some(png(1, 1, &[0, 200, 0, 255]));
    assert_eq!(p.view(&ctx, &items[0], true), View::Reading);
}

#[test]
fn the_pixels_are_the_files_own() {
    let ctx = egui::Context::default();
    let mut p = Pictures::default();
    let items = [Item { id: 1, w: 2, h: 1, file: Some(png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 0])), ..Item::default() }];
    let file = items[0].file.clone().unwrap();
    assert!(p.pixels(&ctx, &file).is_none());
    wait(&mut p, &ctx, &items);
    let px = p.pixels(&ctx, &file).unwrap();
    assert_eq!((px.at(0.1, 0.5), px.at(1.0, 1.0)), (Some([255, 0, 0, 255]), Some([0, 0, 255, 0])));
}
