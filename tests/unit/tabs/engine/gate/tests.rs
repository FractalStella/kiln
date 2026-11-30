    use super::*;
    #[test] fn forge_follows_the_kiln_project() {
        let (a, b) = (PathBuf::from("/p/a/Game"), PathBuf::from("/elsewhere/Other")); let folder = PathBuf::from("/p/a"); let games = vec![a.clone()];
        assert_eq!(follow(true, false, Some(&b), Some(&folder), &games), Follow::Open(a.clone()), "a remembered game from elsewhere is replaced");
        assert_eq!(follow(false, true, Some(&a), Some(&folder), &games), Follow::Keep);
        assert_eq!(follow(false, true, Some(&b), Some(&folder), &[]), Follow::Close, "a project without a game shows none");
        assert_eq!(follow(true, false, Some(&b), None, &[]), Follow::Close, "with no project Forge does not pick a game by itself");
        assert_eq!(follow(true, true, Some(&b), None, &[]), Follow::Keep, "a game the user just opened stays");
        assert_eq!(follow(false, true, Some(&a), None, &[]), Follow::Close, "leaving a project closes its game");
        assert_eq!(follow(false, false, None, None, &[]), Follow::Keep);
    }
