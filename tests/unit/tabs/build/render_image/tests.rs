    use super::*;
    #[test] fn sheets_lay_out_in_rows_of_eight_and_soft_edges_keep_their_colour() {
        assert_eq!([1, 4, 8, 16].map(sheet_cells), [(1, 1), (4, 1), (8, 1), (8, 2)]);
        let mut px = vec![100u8, 50, 0, 128, 9, 9, 9, 0, 10, 20, 30, 255]; straighten(&mut px);
        assert_eq!(px, vec![199, 100, 0, 128, 0, 0, 0, 0, 10, 20, 30, 255]);
        let mut sheet = vec![0u8; 4 * 2 * 4]; place(&mut sheet, 4, &[7u8; 2 * 2 * 4], (2, 2), (1, 0)); assert_eq!(sheet.iter().filter(|v| **v == 7).count(), 16); assert_eq!(&sheet[0..8], &[0; 8]); assert_eq!(&sheet[8..16], &[7; 8]);
    }
