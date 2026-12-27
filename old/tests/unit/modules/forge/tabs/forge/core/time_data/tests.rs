use super::*;

#[test]
fn the_calendar_survives_a_trip_through_the_tres() {
    let cal = json!({
        "start_day": 3, "start_time": "07:30", "year_start": 2,
        "weekdays": ["Lun", "Mar, bis"],
        "months": [{"name": "Spring", "days": 10}],
        "phases": [{"name": "Night", "from": "22:00", "tint": "#5060a0ff"}, {"name": "Day", "from": "06:00", "tint": ""}],
        "holidays": [{"name": "Fete", "month": 1, "day": 3}]
    });
    let file = to_tres(&cal);
    assert!(file.starts_with("[gd_resource type=\"Resource\" script_class=\"KilnCalendar\""), "{file}");
    let back = from_tres(&file);
    assert_eq!(back["start_day"], 3);
    assert_eq!(back["start_time"], "07:30");
    assert_eq!(back["year_start"], 2);
    assert_eq!(back["weekdays"], json!(["Lun", "Mar, bis"]));
    assert_eq!(back["months"][0]["days"], 10);
    assert_eq!(back["phases"][0]["tint"], "#5060a0ff");
    assert_eq!(back["phases"][1]["tint"], "");
    assert_eq!(back["holidays"][0]["name"], "Fete");
}

#[test]
fn no_file_means_no_calendar() {
    assert_eq!(read(std::path::Path::new("/nonexistent")), json!({}));
}
