use super::*;

#[test]
fn the_total_is_read_from_meminfo() {
    assert_eq!(from_meminfo("MemTotal:        8000 kB\nMemFree:          100 kB\n"), Some(8000 * 1024));
    assert_eq!(from_meminfo("MemFree: 100 kB\n"), None);
}
