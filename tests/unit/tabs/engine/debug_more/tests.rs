    use super::*;

    #[test]
    fn remote_calls_add_up_per_node() {
        let mut state: MoreDebug = MoreDebug::default();
        let row: Vec<Var> = vec![Var::Int(6), Var::Int(9), Var::Str("/root/A".into()), Var::Int(1), Var::Int(10), Var::Int(2), Var::Int(20)];
        state.take_rpc(&row);
        state.take_rpc(&row);
        assert_eq!(state.rpc.get("/root/A"), Some(&[2, 20, 4, 40]));
        assert_eq!(bytes_text(2048), "2.0 KB");
    }
