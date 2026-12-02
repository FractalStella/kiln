use super::*;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kiln_aoc_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn civil_dates_round_trip() {
    for (y, m, d) in [(1970, 1, 1), (2000, 2, 29), (2024, 12, 1), (2025, 12, 12), (2100, 3, 1)] {
        assert_eq!(civil_from_days(days_from_civil(y, m, d)), (y, m, d));
    }
    assert_eq!(days_from_civil(1970, 1, 1), 0);
}

#[test]
fn puzzles_open_at_five_utc_on_their_day() {
    let open = unlock_at(2024, 3);
    assert_eq!(open, 1733202000);
    assert!(!unlocked(2024, 3, open - 1));
    assert!(unlocked(2024, 3, open));
    assert_eq!(latest_day(2024, open + 10), 3);
    assert_eq!(latest_day(2024, unlock_at(2024, 25) + 86400 * 30), 25);
    assert_eq!(latest_day(2025, unlock_at(2025, 12) + 86400 * 30), 12);
}

#[test]
fn the_year_is_this_december_or_last_one() {
    assert_eq!(current_year(unlock_at(2026, 2)), 2026);
    assert_eq!(current_year(days_from_civil(2026, 6, 1) * 86400), 2025);
    assert_eq!(days_in(2024), 25);
    assert_eq!(days_in(2026), 12);
}

#[test]
fn year_comes_from_the_folder_name() {
    assert_eq!(year_of(Path::new("/x/AdventOfCode2026")), Some(2026));
    assert_eq!(year_of(Path::new("/x/aoc")), None);
}

#[test]
fn scaffold_makes_a_runnable_layout_and_never_overwrites() {
    let dir = temp("scaffold").join("AdventOfCode2026");
    let made = scaffold(&dir, 2026).unwrap();
    assert!(dir.join(PROJECT).is_file());
    assert!(dir.join("Program.cs").is_file());
    assert!(dir.join("IDay.cs").is_file());
    assert!(day_file(&dir, 12).is_file());
    assert!(!day_file(&dir, 13).exists());
    assert!(sample_file(&dir, 1).is_file());
    assert!(dir.join("inputs").is_dir());
    assert!(std::fs::read_to_string(dir.join(".gitignore")).unwrap().contains("inputs/"));
    assert!(std::fs::read_to_string(dir.join(PROJECT)).unwrap().contains(crate::csharp::FRAMEWORK));
    assert!(std::fs::read_to_string(day_file(&dir, 7)).unwrap().contains("public class Day07 : IDay"));
    assert!(made.len() > 20);
    std::fs::write(day_file(&dir, 1), "mine").unwrap();
    assert!(scaffold(&dir, 2026).unwrap().is_empty());
    assert_eq!(std::fs::read_to_string(day_file(&dir, 1)).unwrap(), "mine");
    assert!(is_aoc(&dir));
}

#[test]
fn answer_lines_are_read_back() {
    let a = parse_answer("AOC|3|2|sample|161|0.25").unwrap();
    assert_eq!(a, Answer { day: 3, part: 2, sample: true, answer: "161".into(), ms: 0.25 });
    let b = parse_answer("AOC|3|1|input||1.5").unwrap();
    assert!(!b.sample);
    assert!(b.answer.is_empty());
    assert_eq!(parse_answer("AOC|x|1|input|1|1"), None);
    assert_eq!(parse_answer("hello"), None);
    assert_eq!(answers(&["noise".into(), "AOC|1|1|input|42|3".into()]).len(), 1);
}

#[test]
fn expected_sample_answers_are_kept_per_day() {
    let dir = temp("expected");
    write_expected(&dir, 4, &["18".into(), "9".into()]).unwrap();
    assert_eq!(read_expected(&dir, 4), ["18".to_string(), "9".to_string()]);
    assert_eq!(read_expected(&dir, 5), [String::new(), String::new()]);
}

#[test]
fn inputs_are_never_fetched_twice_or_early() {
    let dir = temp("fetch");
    std::fs::create_dir_all(dir.join("inputs")).unwrap();
    std::fs::write(input_file(&dir, 1), "1\n2\n").unwrap();
    assert_eq!(fetch_input(&dir, 2026, 1, 0).unwrap(), input_file(&dir, 1));
    let early = fetch_input(&dir, 2026, 2, unlock_at(2026, 2) - 60).unwrap_err();
    assert!(early.contains("opens at 05:00 UTC"));
}

#[test]
fn the_user_agent_carries_the_contact() {
    assert_eq!(user_agent(" me@example.com "), "Kiln Code by me@example.com");
}
