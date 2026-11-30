    use super::*;
    fn at(r: &(usize, usize, Vec<u8>), x: usize, y: usize) -> [u8; 4] { let i = (y * r.0 + x) * 4; [r.2[i], r.2[i + 1], r.2[i + 2], r.2[i + 3]] }
    #[test] fn shapes_fill_and_transparent_corners() {
        let r = rasterize("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 20 20'><rect x='0' y='0' width='10' height='20' fill='#ff0000'/><circle cx='15' cy='10' r='4' fill='blue'/></svg>", 100, 100).unwrap();
        assert_eq!((r.0, r.1), (100, 100)); assert_eq!(at(&r, 20, 50), [255, 0, 0, 255]); assert_eq!(at(&r, 75, 50), [0, 0, 255, 255]); assert_eq!(at(&r, 95, 2)[3], 0);
    }
    #[test] fn paths_with_curves_arcs_and_groups_render() {
        let r = rasterize("<svg width='40' height='40'><g transform='translate(10 10)' fill='green'><path d='M0 0 H20 V20 H0 Z'/></g><path d='M5 35 q5 -10 10 0' stroke='black' fill='none' stroke-width='2'/><path d='M30 5 a5 5 0 1 0 0.1 0z' fill='red'/></svg>", 80, 80).unwrap();
        assert_eq!(at(&r, 40, 40), [0, 128, 0, 255]); assert!(r.2.chunks(4).any(|p| p[0] > 200 && p[1] < 50 && p[3] > 200)); assert!(r.2.chunks(4).filter(|p| p[3] > 0).count() > 200);
    }
    #[test] fn not_an_svg_gives_nothing() { assert!(rasterize("hello", 10, 10).is_none()); }
