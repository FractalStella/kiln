use super::*;

#[test]
fn a_picture_is_read_on_a_worker_and_handed_over_once() {
    let dir = std::env::temp_dir().join(format!("kiln_paint_load_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("dot.png");
    let px = [10, 20, 30, 255, 0, 0, 0, 0];
    std::fs::write(&p, crate::imgfmt::png(2, 1, &px, image::ExtendedColorType::Rgba8).unwrap()).unwrap();
    let mut loads = Loads::default();
    loads.start(&p, Want::Layer { into: 1 });
    loads.start(&dir.join("missing.png"), Want::Asset);
    let mut done = vec![];
    for _ in 0..500 {
        done.extend(loads.poll());
        if !loads.busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(done.len(), 2);
    let read = done.iter().find(|l| l.want == Want::Layer { into: 1 }).unwrap();
    match &read.got {
        Ok(Picture::Flat { w, h, d, .. }) => assert_eq!((*w, *h, &d[..]), (2, 1, &px[..])),
        _ => panic!("the picture was not read"),
    }
    assert!(done.iter().find(|l| l.want == Want::Asset).unwrap().got.is_err(), "a missing file says so");
    assert!(loads.poll().is_empty(), "each load is handed over once");
    let _ = std::fs::remove_dir_all(dir);
}
