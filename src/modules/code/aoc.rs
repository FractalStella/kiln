use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const PROJECT: &str = "AdventOfCode.csproj";

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub day: u32,
    pub part: u8,
    pub sample: bool,
    pub answer: String,
    pub ms: f64,
}

pub fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

pub fn unlock_at(year: i32, day: u32) -> i64 {
    days_from_civil(year as i64, 12, day as i64) * 86400 + 5 * 3600
}

pub fn unlocked(year: i32, day: u32, now: i64) -> bool {
    now >= unlock_at(year, day)
}

pub fn days_in(year: i32) -> u32 {
    if year >= 2025 { 12 } else { 25 }
}

pub fn current_year(now: i64) -> i32 {
    let (y, m, _) = civil_from_days((now - 5 * 3600).div_euclid(86400));
    if m == 12 { y as i32 } else { y as i32 - 1 }
}

pub fn latest_day(year: i32, now: i64) -> u32 {
    (1..=days_in(year)).rev().find(|d| unlocked(year, *d, now)).unwrap_or(1)
}

pub fn is_aoc(root: &Path) -> bool {
    root.join(PROJECT).is_file()
}

pub fn year_of(root: &Path) -> Option<i32> {
    let name = root.file_name()?.to_string_lossy().into_owned();
    let digits: String = name.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<char>>().into_iter().rev().collect();
    digits.parse::<i32>().ok().filter(|y| (2015..3000).contains(y))
}

pub fn day_file(root: &Path, day: u32) -> PathBuf {
    root.join("Days").join(format!("Day{day:02}.cs"))
}
pub fn input_file(root: &Path, day: u32) -> PathBuf {
    root.join("inputs").join(format!("day{day:02}.txt"))
}
pub fn sample_file(root: &Path, day: u32) -> PathBuf {
    root.join("samples").join(format!("day{day:02}.txt"))
}
pub fn expected_file(root: &Path, day: u32) -> PathBuf {
    root.join("samples").join(format!("day{day:02}.expected"))
}

pub fn read_expected(root: &Path, day: u32) -> [String; 2] {
    let text = std::fs::read_to_string(expected_file(root, day)).unwrap_or_default();
    let mut lines = text.lines().map(|l| l.trim().to_string());
    [lines.next().unwrap_or_default(), lines.next().unwrap_or_default()]
}

pub fn write_expected(root: &Path, day: u32, expected: &[String; 2]) -> Result<(), String> {
    let path = expected_file(root, day);
    std::fs::create_dir_all(path.parent().unwrap_or(root)).map_err(|e| e.to_string())?;
    std::fs::write(path, format!("{}\n{}\n", expected[0].trim(), expected[1].trim())).map_err(|e| e.to_string())
}

pub fn csproj() -> String {
    format!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    <TargetFramework>{}</TargetFramework>\n    <ImplicitUsings>enable</ImplicitUsings>\n    <Nullable>enable</Nullable>\n    <LangVersion>latest</LangVersion>\n    <RootNamespace>Aoc</RootNamespace>\n    <InvariantGlobalization>true</InvariantGlobalization>\n  </PropertyGroup>\n</Project>\n",
        crate::csharp::FRAMEWORK
    )
}

pub const IDAY: &str =
    "namespace Aoc;\n\npublic interface IDay\n{\n    object? Part1(string input);\n\n    object? Part2(string input);\n}\n";

pub const PROGRAM: &str = r#"using System.Diagnostics;
using System.Reflection;
using Aoc;

var root = Directory.GetCurrentDirectory();
var day = args.Length > 0 && int.TryParse(args[0], out var picked) ? picked : LatestDay(root);
var type = Assembly.GetExecutingAssembly().GetType($"Aoc.Day{day:00}");
if (type is null || Activator.CreateInstance(type) is not IDay solution)
{
    Console.WriteLine($"No class Aoc.Day{day:00}");
    return 1;
}
foreach (var (kind, file) in new[] { ("sample", $"samples/day{day:00}.txt"), ("input", $"inputs/day{day:00}.txt") })
{
    var path = Path.Combine(root, file);
    if (!File.Exists(path) || new FileInfo(path).Length == 0)
    {
        continue;
    }
    var text = File.ReadAllText(path).Replace("\r\n", "\n").TrimEnd('\n');
    for (var part = 1; part <= 2; part++)
    {
        var watch = Stopwatch.StartNew();
        object? answer;
        try
        {
            answer = part == 1 ? solution.Part1(text) : solution.Part2(text);
        }
        catch (NotImplementedException)
        {
            answer = null;
        }
        watch.Stop();
        Console.WriteLine($"AOC|{day}|{part}|{kind}|{answer}|{watch.Elapsed.TotalMilliseconds:0.###}");
    }
}
return 0;

static int LatestDay(string root) =>
    Enumerable.Range(1, 25).Where(n => File.Exists(Path.Combine(root, $"inputs/day{n:00}.txt")) || File.Exists(Path.Combine(root, $"samples/day{n:00}.txt"))).DefaultIfEmpty(1).Max();
"#;

pub fn day_source(day: u32) -> String {
    format!(
        "namespace Aoc;\n\npublic class Day{day:02} : IDay\n{{\n    public object? Part1(string input)\n    {{\n        throw new NotImplementedException();\n    }}\n\n    public object? Part2(string input)\n    {{\n        throw new NotImplementedException();\n    }}\n}}\n"
    )
}

pub fn scaffold(root: &Path, year: i32) -> Result<Vec<PathBuf>, String> {
    let mut made = Vec::new();
    let mut put = |path: PathBuf, text: &str| -> Result<(), String> {
        if path.exists() {
            return Ok(());
        }
        std::fs::create_dir_all(path.parent().unwrap_or(root)).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        made.push(path);
        Ok(())
    };
    put(root.join(PROJECT), &csproj())?;
    put(root.join("Program.cs"), PROGRAM)?;
    put(root.join("IDay.cs"), IDAY)?;
    put(root.join(".gitignore"), "bin/\nobj/\ninputs/\n")?;
    for day in 1..=days_in(year) {
        put(day_file(root, day), &day_source(day))?;
        put(sample_file(root, day), "")?;
    }
    std::fs::create_dir_all(root.join("inputs")).map_err(|e| e.to_string())?;
    Ok(made)
}

pub fn parse_answer(line: &str) -> Option<Answer> {
    let rest = line.trim().strip_prefix("AOC|")?;
    let mut head = rest.splitn(4, '|');
    let (day, part, kind, tail) = (head.next()?, head.next()?, head.next()?, head.next()?);
    let (answer, ms) = tail.rsplit_once('|')?;
    Some(Answer {
        day: day.parse().ok()?,
        part: part.parse().ok()?,
        sample: kind == "sample",
        answer: answer.to_string(),
        ms: ms.trim().parse().ok()?,
    })
}

pub fn answers(lines: &[String]) -> Vec<Answer> {
    lines.iter().filter_map(|l| parse_answer(l)).collect()
}

fn secret_dir() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KILN_AOC_DIR") {
        return Some(PathBuf::from(p));
    }
    crate::shell::data_dir(false).map(|d| d.join("code"))
}

fn write_private(path: &Path, text: &str) -> Result<(), String> {
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn session() -> String {
    secret_dir().and_then(|d| std::fs::read_to_string(d.join("aoc_session")).ok()).map(|s| s.trim().to_string()).unwrap_or_default()
}
pub fn set_session(value: &str) -> Result<(), String> {
    let dir = secret_dir().ok_or("No data folder")?;
    write_private(&dir.join("aoc_session"), value.trim())
}
pub fn contact() -> String {
    secret_dir().and_then(|d| std::fs::read_to_string(d.join("aoc_contact")).ok()).map(|s| s.trim().to_string()).unwrap_or_default()
}
pub fn set_contact(value: &str) -> Result<(), String> {
    let dir = secret_dir().ok_or("No data folder")?;
    write_private(&dir.join("aoc_contact"), value.trim())
}

static LAST_FETCH: Mutex<Option<Instant>> = Mutex::new(None);

pub fn user_agent(contact: &str) -> String {
    format!("Kiln Code by {}", contact.trim())
}

pub fn fetch_input(root: &Path, year: i32, day: u32, now: i64) -> Result<PathBuf, String> {
    let target = input_file(root, day);
    if std::fs::metadata(&target).is_ok_and(|m| m.len() > 0) {
        return Ok(target);
    }
    if !unlocked(year, day, now) {
        return Err(format!("Day {day} opens at 05:00 UTC on {day} December {year}"));
    }
    let cookie = session();
    if cookie.is_empty() {
        return Err("Paste your session cookie in Advent of Code settings first".into());
    }
    let who = contact();
    if who.is_empty() {
        return Err("Fill in your contact (email or GitHub) in Advent of Code settings first".into());
    }
    {
        let mut last = LAST_FETCH.lock().map_err(|_| "busy")?;
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
            return Err("Wait a few seconds between downloads".into());
        }
        *last = Some(Instant::now());
    }
    let url = format!("https://adventofcode.com/{year}/day/{day}/input");
    let mut response = ureq::get(&url)
        .header("User-Agent", user_agent(&who))
        .header("Cookie", format!("session={cookie}"))
        .call()
        .map_err(|e| format!("Could not get the input: {e}"))?;
    let text = response.body_mut().read_to_string().map_err(|e| e.to_string())?;
    if text.trim().is_empty() || text.contains("Please log in") || text.contains("Puzzle inputs differ by user") {
        return Err("Advent of Code did not accept the session cookie".into());
    }
    std::fs::create_dir_all(target.parent().unwrap_or(root)).map_err(|e| e.to_string())?;
    std::fs::write(&target, text).map_err(|e| e.to_string())?;
    Ok(target)
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/code/aoc_tests.rs"]
mod tests;
