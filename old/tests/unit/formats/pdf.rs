use super::*;

/// Every object stands where the table at the end says, and a page names its pictures.
#[test]
fn a_file_of_pictures_can_be_read() {
    let red = Picture::lossless(2, 2, &[255, 0, 0].repeat(4)).unwrap();
    let blue = Picture::jpeg(2, 2, &[0, 0, 255, 255].repeat(4), 90, 300).unwrap();
    let whole = Placed { picture: 1, at: [0.0, 0.0], size: [100.0, 200.0], window: None };
    let half = Placed { picture: 0, at: [-100.0, 0.0], size: [200.0, 200.0], window: Some([0.0, 0.0, 100.0, 200.0]) };
    let pages = [Page { size: [100.0, 200.0], placed: vec![whole, half] }, Page { size: [100.0, 200.0], placed: vec![] }];
    let pdf = write(&pages, vec![red, blue], Reading { facing: true, right_to_left: true });
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/Direction /R2L") && text.contains("/TwoPageRight") && text.contains("/Count 2"));
    assert!(text.contains("/Im0 8 0 R /Im1 7 0 R") && text.contains("0 0 100 200 re W n") && text.contains("/DCTDecode"));
    let start: usize = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
    let table = String::from_utf8_lossy(&pdf[start..]).to_string();
    let places: Vec<usize> = table.lines().filter(|l| l.ends_with("n ")).map(|l| l[..10].parse().unwrap()).collect();
    assert_eq!(places.len(), 2 + 2 * 2 + 2);
    for (k, at) in places.iter().enumerate() {
        assert!(pdf[*at..].starts_with(format!("{} 0 obj\n", k + 1).as_bytes()), "object {}", k + 1);
    }
}
