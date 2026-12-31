use super::*;

#[test]
fn it_goes_out_and_comes_back() {
    let red = Part {
        points: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 2.0, 0.0], [0.0, 2.0, 3.0]],
        colours: vec![[1.0, 0.0, 0.0]; 4],
        faces: vec![Face { points: vec![0, 1, 2, 3], ..Default::default() }],
        ..Default::default()
    };
    let file = write(&[red.clone(), red.clone()]);
    let back = read(&file).unwrap();
    assert_eq!((back.points.len(), back.faces.len()), (8, 2));
    assert_eq!((&back.points[4..], &back.colours[4..]), (red.points.as_slice(), red.colours.as_slice()));
    assert_eq!(back.faces[1].points, [4, 5, 6, 7]);
    assert!(read(&file[..file.len() - 1]).is_err());
}
#[test]
fn it_reads_text_and_points_without_faces() {
    let head = "ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\n";
    let points = "end_header\n0 0 0\n1 0 0\n0 1 0\n";
    let part = read(format!("{head}element face 1\nproperty list uchar int vertex_indices\n{points}3 0 1 2\n").as_bytes()).unwrap();
    assert_eq!((part.faces.len(), part.points[2]), (1, [0.0, 0.0, -1.0]));
    let cloud = read(format!("{head}{points}").as_bytes()).unwrap();
    assert_eq!((cloud.points.len(), cloud.faces.len()), (3, 0));
}
