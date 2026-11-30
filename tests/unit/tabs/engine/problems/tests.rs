    use super::*;

    #[test]
    fn common_engine_messages_get_plain_words() {
        let (title, _) = explain("Node not found: \"Door\" (relative to \"/root/Level\").").unwrap();
        assert_eq!(title, "There is no node called Door");
        assert_eq!(explain("Invalid call. Nonexistent function 'open' in base 'Node2D'.").unwrap().0, "Node2D has no function called open");
        assert_eq!(explain("Cannot call method 'play' on a null value.").unwrap().0, "Used play on something empty");
        assert!(explain("some other message").is_none());
    }
