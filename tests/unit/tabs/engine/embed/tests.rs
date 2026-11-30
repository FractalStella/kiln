    use super::*;

    #[test]
    fn an_embedded_editor_counts_as_unsaved_until_it_is_written() {
        assert!(!pending(false, false, Some(3), Some(3)));
        assert!(pending(false, false, Some(4), Some(3)));
        assert!(pending(false, true, None, Some(3)));
        assert!(pending(true, false, Some(3), Some(3)));
        assert!(!pending(false, false, None, Some(9)));
    }

    #[test]
    fn the_entry_stamp_ignores_order_and_sees_changes() {
        let a = vec![("a".to_string(), vec![1u8]), ("b".to_string(), vec![2u8])];
        let mut b = a.clone(); b.reverse();
        assert_eq!(entries_stamp(&a), entries_stamp(&b));
        b[0].1.push(3);
        assert_ne!(entries_stamp(&a), entries_stamp(&b));
    }
