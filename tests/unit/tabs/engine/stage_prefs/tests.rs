    use super::*;

    #[test]
    fn equal_values_hash_equal() {
        assert_eq!(Engine::hash_of(&json!({"a": 1})), Engine::hash_of(&json!({"a": 1})));
        assert_ne!(Engine::hash_of(&json!({"a": 1})), Engine::hash_of(&json!({"a": 2})));
    }
