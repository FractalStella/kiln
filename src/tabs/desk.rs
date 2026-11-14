//! Planning modules: Board (tasks), Notes (linked notes) and Mind (canvas of ideas). The date helpers stay in the engine; the three
//! workspaces are separate module files in the `plugins` build.
#[cfg(not(feature = "plugins"))] pub mod board;
#[cfg(not(feature = "plugins"))] pub mod mind;
#[cfg(not(feature = "plugins"))] pub mod notes;

/// Today as (year, month, day), from the system clock (UTC).
pub fn today() -> (i32, u32, u32) { civil(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 / 86400)) }
/// Days since 1970-01-01 to a calendar date.
pub fn civil(days: i64) -> (i32, u32, u32) {
    let z = days + 719468; let era = z.div_euclid(146097); let doe = z.rem_euclid(146097); let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let d = (doy - (153 * mp + 2) / 5 + 1) as u32; let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as i32, m, d)
}
/// "2026-03-09" style dates compare correctly as text; this only says whether the text is such a date.
pub fn is_date(s: &str) -> bool { let b = s.as_bytes(); b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) }

#[cfg(test)]
mod tests { #[test] fn dates() { assert_eq!(super::civil(0), (1970, 1, 1)); assert_eq!(super::civil(19782), (2024, 2, 29)); assert_eq!(super::civil(20770), (2026, 11, 13)); assert!(super::is_date("2026-11-13") && !super::is_date("13/11/2026")); } }
