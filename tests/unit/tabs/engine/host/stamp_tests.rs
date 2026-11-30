    use super::*;
    #[test] fn every_repeat_keeps_its_own_time() {
        let line = "stamp-test-line-only";
        stamp(line); std::thread::sleep(std::time::Duration::from_millis(20)); stamp(line);
        let (first, last) = (stamp_of(line, 1).unwrap(), stamp_of(line, 0).unwrap());
        assert!(first < last);
        assert_eq!(stamp_of(line, 2), None);
    }
