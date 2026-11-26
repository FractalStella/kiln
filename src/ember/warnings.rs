use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Ignore,
    Warn,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Code {
    UnusedVariable,
    UnusedLocalConstant,
    UnusedParameter,
    ShadowedVariable,
    ShadowedVariableBaseClass,
    ShadowedGlobalIdentifier,
    UnreachableCode,
    UnsafePropertyAccess,
    UnsafeMethodAccess,
}

impl Code {
    pub const ALL: [Code; 9] = [Code::UnusedVariable, Code::UnusedLocalConstant, Code::UnusedParameter, Code::ShadowedVariable, Code::ShadowedVariableBaseClass, Code::ShadowedGlobalIdentifier, Code::UnreachableCode, Code::UnsafePropertyAccess, Code::UnsafeMethodAccess];

    pub fn name(self) -> &'static str {
        match self {
            Code::UnusedVariable => "UNUSED_VARIABLE",
            Code::UnusedLocalConstant => "UNUSED_LOCAL_CONSTANT",
            Code::UnusedParameter => "UNUSED_PARAMETER",
            Code::ShadowedVariable => "SHADOWED_VARIABLE",
            Code::ShadowedVariableBaseClass => "SHADOWED_VARIABLE_BASE_CLASS",
            Code::ShadowedGlobalIdentifier => "SHADOWED_GLOBAL_IDENTIFIER",
            Code::UnreachableCode => "UNREACHABLE_CODE",
            Code::UnsafePropertyAccess => "UNSAFE_PROPERTY_ACCESS",
            Code::UnsafeMethodAccess => "UNSAFE_METHOD_ACCESS",
        }
    }

    pub fn from_name(name: &str) -> Option<Code> {
        let wanted: String = name.to_ascii_uppercase();
        Code::ALL.into_iter().find(|code| code.name() == wanted)
    }

    pub fn default_level(self) -> Level {
        match self {
            Code::UnsafePropertyAccess | Code::UnsafeMethodAccess => Level::Ignore,
            _ => Level::Warn,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Levels {
    pub enabled: bool,
    overrides: HashMap<Code, Level>,
    excluded_directories: Vec<(String, bool)>,
}

impl Default for Levels {
    fn default() -> Levels {
        Levels { enabled: true, overrides: HashMap::new(), excluded_directories: vec![("res://addons/".to_string(), true)] }
    }
}

fn level_from_number(number: i64) -> Option<Level> {
    match number {
        0 => Some(Level::Ignore),
        1 => Some(Level::Warn),
        2 => Some(Level::Error),
        _ => None,
    }
}

fn directory_key(path: &str) -> String {
    if path.ends_with('/') { path.to_string() } else { format!("{path}/") }
}

fn parse_directory_rules(body: &str) -> Vec<(String, bool)> {
    let mut rules: Vec<(String, bool)> = Vec::new();
    for entry in body.split(['\n', ',']) {
        let entry: &str = entry.trim().trim_start_matches('{').trim_end_matches('}').trim();
        let Some((key, value)) = entry.rsplit_once(':') else { continue };
        let path: &str = key.trim().trim_matches('"');
        let Ok(number) = value.trim().parse::<i64>() else { continue };
        if path.starts_with("res://") {
            rules.push((directory_key(path), number == 0));
        }
    }
    rules
}

#[derive(Default, Debug)]
pub struct RawSettings {
    pub enable: Option<bool>,
    pub levels: Vec<(String, i64)>,
    pub exclude_addons: Option<bool>,
    pub rules: Option<Vec<(String, bool)>>,
}

pub fn raw_settings(project_text: &str) -> RawSettings {
    let mut raw: RawSettings = RawSettings::default();
    let mut in_debug_section: bool = false;
    let mut lines = project_text.lines();
    while let Some(line) = lines.next() {
        let line: &str = line.trim();
        if line.starts_with('[') {
            in_debug_section = line == "[debug]";
            continue;
        }
        if !in_debug_section {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let Some(setting) = key.trim().strip_prefix("gdscript/warnings/") else { continue };
        let value: &str = value.trim();
        match setting {
            "enable" => raw.enable = Some(value != "false"),
            "exclude_addons" => raw.exclude_addons = Some(value != "false"),
            "directory_rules" => {
                let mut body: String = value.to_string();
                while body.matches('{').count() > body.matches('}').count() {
                    let Some(next) = lines.next() else { break };
                    body.push('\n');
                    body.push_str(next);
                }
                raw.rules = Some(parse_directory_rules(&body));
            }
            other => {
                if let Ok(number) = value.parse::<i64>() {
                    raw.levels.push((other.to_string(), number));
                }
            }
        }
    }
    raw
}

pub fn engine_settings(project_text: &str) -> serde_json::Value {
    let raw: RawSettings = raw_settings(project_text);
    let mut rules: Option<Vec<(String, bool)>> = raw.rules;
    if let Some(exclude) = raw.exclude_addons {
        let mut list: Vec<(String, bool)> = rules.unwrap_or_default();
        list.retain(|(directory, _)| directory != "res://addons/");
        list.push(("res://addons/".to_string(), exclude));
        rules = Some(list);
    }
    let levels: serde_json::Map<String, serde_json::Value> = raw.levels.into_iter().map(|(name, number)| (name, serde_json::json!(number))).collect();
    let rule_map: Option<serde_json::Map<String, serde_json::Value>> = rules.map(|list| list.into_iter().map(|(directory, excluded)| (directory.trim_end_matches('/').to_string(), serde_json::json!(if excluded { 0 } else { 1 }))).collect());
    serde_json::json!({"enable": raw.enable.unwrap_or(true), "levels": levels, "rules": rule_map})
}

impl Levels {
    pub fn all(level: Level) -> Levels {
        Levels { enabled: true, overrides: Code::ALL.into_iter().map(|code| (code, level)).collect(), excluded_directories: Vec::new() }
    }

    pub fn from_project(project_text: &str) -> Levels {
        let raw: RawSettings = raw_settings(project_text);
        let mut levels: Levels = Levels::default();
        if let Some(enabled) = raw.enable {
            levels.enabled = enabled;
        }
        for (name, number) in &raw.levels {
            if let (Some(code), Some(level)) = (Code::from_name(name), level_from_number(*number)) {
                levels.overrides.insert(code, level);
            }
        }
        if let Some(rules) = raw.rules {
            levels.excluded_directories = rules;
        }
        if let Some(exclude) = raw.exclude_addons {
            levels.excluded_directories.retain(|(directory, _)| directory != "res://addons/");
            levels.excluded_directories.push(("res://addons/".to_string(), exclude));
        }
        levels
    }

    pub fn level(&self, code: Code) -> Level {
        self.overrides.get(&code).copied().unwrap_or_else(|| code.default_level())
    }

    pub fn is_excluded(&self, resource_path: &str) -> bool {
        let deepest: Option<&(String, bool)> = self.excluded_directories.iter().filter(|(directory, _)| resource_path.starts_with(directory.as_str())).max_by_key(|(directory, _)| directory.matches('/').count());
        deepest.is_some_and(|(_, excluded)| *excluded)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct IgnoreRange {
    pub first: u32,
    pub last: u32,
    pub codes: Vec<Code>,
}

impl IgnoreRange {
    pub fn covers(&self, line: u32, code: Code) -> bool {
        line >= self.first && line <= self.last && self.codes.contains(&code)
    }
}

fn codes_in(annotation: &str) -> Vec<Code> {
    annotation.split('"').skip(1).step_by(2).filter_map(Code::from_name).collect()
}

fn depth_after(line: &str, depth: i32) -> i32 {
    let mut depth: i32 = depth;
    let mut quote: Option<char> = None;
    let mut escaped: bool = false;
    for character in line.chars() {
        if let Some(open) = quote {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == open {
                quote = None;
            }
            continue;
        }
        match character {
            '"' | '\'' => quote = Some(character),
            '#' => break,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
    }
    depth
}

pub fn statement_start(lines: &[&str], line: usize) -> usize {
    let mut depth: i32 = 0;
    let mut continued: bool = false;
    let mut start: usize = 0;
    for (index, text) in lines.iter().enumerate().take(line + 1) {
        if depth <= 0 && !continued {
            start = index;
        }
        depth = depth_after(text, depth);
        continued = text.trim_end().ends_with('\\');
    }
    start
}

fn head_last(lines: &[&str], first: usize) -> usize {
    let mut depth: i32 = 0;
    let mut last: usize = first;
    for (index, line) in lines.iter().enumerate().skip(first) {
        last = index;
        let mut quote: Option<char> = None;
        let mut escaped: bool = false;
        for character in line.chars() {
            if let Some(open) = quote {
                if escaped {
                    escaped = false;
                } else if character == '\\' {
                    escaped = true;
                } else if character == open {
                    quote = None;
                }
                continue;
            }
            match character {
                '"' | '\'' => quote = Some(character),
                '#' => break,
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
        }
        if depth <= 0 && !line.trim_end().ends_with('\\') {
            break;
        }
    }
    last
}

pub fn ignore_ranges(source: &str) -> Vec<IgnoreRange> {
    let lines: Vec<&str> = source.lines().collect();
    let mut ranges: Vec<IgnoreRange> = Vec::new();
    let mut open_starts: Vec<(u32, Code)> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed: &str = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("@warning_ignore_start(") {
            for code in codes_in(rest) {
                open_starts.push((index as u32, code));
            }
        } else if let Some(rest) = trimmed.strip_prefix("@warning_ignore_restore(") {
            for code in codes_in(rest) {
                if let Some(position) = open_starts.iter().rposition(|(_, open)| *open == code) {
                    let (first, _) = open_starts.remove(position);
                    ranges.push(IgnoreRange { first, last: index as u32, codes: vec![code] });
                }
            }
        } else if let Some(rest) = trimmed.strip_prefix("@warning_ignore(") {
            let codes: Vec<Code> = codes_in(rest);
            let after: &str = rest.split_once(')').map_or("", |(_, tail)| tail.trim());
            let target: Option<usize> = if !after.is_empty() && !after.starts_with('#') {
                Some(index)
            } else {
                (index + 1..lines.len()).find(|candidate| {
                    let text: &str = lines[*candidate].trim();
                    !text.is_empty() && !text.starts_with('#') && !text.starts_with('@')
                })
            };
            if let Some(first) = target {
                ranges.push(IgnoreRange { first: index as u32, last: head_last(&lines, first) as u32, codes });
            }
        }
    }
    for (first, code) in open_starts {
        ranges.push(IgnoreRange { first, last: lines.len() as u32, codes: vec![code] });
    }
    ranges
}

pub fn unused_variable(name: &str) -> String {
    format!(r#"The local variable "{name}" is declared but never used in the block. If this is intended, prefix it with an underscore: "_{name}"."#)
}

pub fn unused_local_constant(name: &str) -> String {
    format!(r#"The local constant "{name}" is declared but never used in the block. If this is intended, prefix it with an underscore: "_{name}"."#)
}

pub fn unused_parameter(function: &str, name: &str) -> String {
    format!(r#"The parameter "{name}" is never used in the function "{function}()". If this is intended, prefix it with an underscore: "_{name}"."#)
}

pub fn shadowed_variable(context: &str, name: &str, member_kind: &str, member_line: u32) -> String {
    format!(r#"The local {context} "{name}" is shadowing an already-declared {member_kind} at line {member_line} in the current class."#)
}

pub fn shadowed_in_script_base(context: &str, name: &str, member_kind: &str, member_line: u32, base: &str) -> String {
    format!(r#"The local {context} "{name}" is shadowing an already-declared {member_kind} at line {member_line} in the base class "{base}"."#)
}

pub fn shadowed_in_native_base(context: &str, name: &str, member_kind: &str, base: &str) -> String {
    format!(r#"The local {context} "{name}" is shadowing an already-declared {member_kind} in the base class "{base}"."#)
}

pub fn shadowed_global(context: &str, name: &str, what: &str) -> String {
    format!(r#"The {context} "{name}" has the same name as a {what}."#)
}

pub fn unreachable_code(function: &str) -> String {
    format!(r#"Unreachable code (statement after return) in function "{function}()"."#)
}

pub fn unsafe_property(name: &str, base: &str) -> String {
    format!(r#"The property "{name}" is not present on the inferred type "{base}" (but may be present on a subtype)."#)
}

pub fn unsafe_method(name: &str, base: &str) -> String {
    format!(r#"The method "{name}()" is not present on the inferred type "{base}" (but may be present on a subtype)."#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_follow_godot() {
        let levels: Levels = Levels::default();
        assert!(levels.enabled);
        for code in [Code::UnusedVariable, Code::UnusedLocalConstant, Code::UnusedParameter, Code::ShadowedVariable, Code::ShadowedVariableBaseClass, Code::ShadowedGlobalIdentifier, Code::UnreachableCode] {
            assert_eq!(levels.level(code), Level::Warn, "{}", code.name());
        }
        assert_eq!(levels.level(Code::UnsafePropertyAccess), Level::Ignore);
        assert_eq!(levels.level(Code::UnsafeMethodAccess), Level::Ignore);
        assert!(levels.is_excluded("res://addons/plugin/a.gd") && !levels.is_excluded("res://scripts/a.gd"));
    }

    #[test]
    fn names_round_trip_and_match_the_setting_names() {
        for code in Code::ALL {
            assert_eq!(Code::from_name(code.name()), Some(code));
            assert_eq!(Code::from_name(&code.name().to_lowercase()), Some(code));
        }
        assert_eq!(Code::from_name("not_a_code"), None);
    }

    #[test]
    fn project_settings_override_levels() {
        let project: &str = "config_version=5\n\n[application]\n\nconfig/name=\"x\"\n\n[debug]\n\ngdscript/warnings/unsafe_property_access=1\ngdscript/warnings/unused_variable=2\ngdscript/warnings/unreachable_code=0\ngdscript/warnings/shadowed_variable=7\n\n[display]\n\ngdscript/warnings/unused_parameter=2\n";
        let levels: Levels = Levels::from_project(project);
        assert_eq!(levels.level(Code::UnsafePropertyAccess), Level::Warn);
        assert_eq!(levels.level(Code::UnusedVariable), Level::Error);
        assert_eq!(levels.level(Code::UnreachableCode), Level::Ignore);
        assert_eq!(levels.level(Code::ShadowedVariable), Level::Warn);
        assert_eq!(levels.level(Code::UnusedParameter), Level::Warn);
    }

    #[test]
    fn warnings_can_be_switched_off_for_the_project() {
        assert!(!Levels::from_project("[debug]\n\ngdscript/warnings/enable=false\n").enabled);
        assert!(Levels::from_project("[debug]\n\ngdscript/warnings/enable=true\n").enabled);
    }

    #[test]
    fn directory_rules_and_the_old_exclude_addons_setting() {
        let rules: Levels = Levels::from_project("[debug]\n\ngdscript/warnings/directory_rules={\n\"res://addons\": 1,\n\"res://addons/noisy\": 0,\n\"res://third_party\": 0\n}\n");
        assert!(!rules.is_excluded("res://addons/kit/a.gd"));
        assert!(rules.is_excluded("res://addons/noisy/a.gd"));
        assert!(rules.is_excluded("res://third_party/x/a.gd"));
        assert!(!rules.is_excluded("res://game/a.gd"));
        assert!(!Levels::from_project("[debug]\n\ngdscript/warnings/exclude_addons=false\n").is_excluded("res://addons/a.gd"));
        assert!(Levels::from_project("[debug]\n\ngdscript/warnings/exclude_addons=true\n").is_excluded("res://addons/a.gd"));
    }

    #[test]
    fn the_messages_match_godots_wording() {
        assert_eq!(unused_variable("unused"), r#"The local variable "unused" is declared but never used in the block. If this is intended, prefix it with an underscore: "_unused"."#);
        assert_eq!(unused_parameter("function_with_unused_argument", "p_arg2"), r#"The parameter "p_arg2" is never used in the function "function_with_unused_argument()". If this is intended, prefix it with an underscore: "_p_arg2"."#);
        assert_eq!(shadowed_variable("variable", "foo", "variable", 1), r#"The local variable "foo" is shadowing an already-declared variable at line 1 in the current class."#);
        assert_eq!(shadowed_in_native_base("variable", "reference", "method", "RefCounted"), r#"The local variable "reference" is shadowing an already-declared method in the base class "RefCounted"."#);
        assert_eq!(shadowed_global("variable", "Node", "native class"), r#"The variable "Node" has the same name as a native class."#);
        assert_eq!(unreachable_code("test"), r#"Unreachable code (statement after return) in function "test()"."#);
        assert_eq!(unsafe_property("layers", "Node"), r#"The property "layers" is not present on the inferred type "Node" (but may be present on a subtype)."#);
        assert_eq!(unsafe_method("get_instance", "Node"), r#"The method "get_instance()" is not present on the inferred type "Node" (but may be present on a subtype)."#);
    }

    #[test]
    fn a_warning_ignore_covers_the_statement_head_but_not_its_body() {
        let source: &str = "func a():\n\t@warning_ignore(\"unused_variable\")\n\tif true:\n\t\tvar z = 1\n\n\t@warning_ignore(\"unused_variable\")\n\tvar x = 1\n\tvar y = 2\n";
        let ranges: Vec<IgnoreRange> = ignore_ranges(source);
        assert_eq!(ranges.len(), 2);
        assert!(ranges[0].covers(1, Code::UnusedVariable) && ranges[0].covers(2, Code::UnusedVariable) && !ranges[0].covers(3, Code::UnusedVariable));
        assert!(ranges[1].covers(6, Code::UnusedVariable) && !ranges[1].covers(7, Code::UnusedVariable));
        assert!(!ranges[0].covers(2, Code::UnreachableCode));
    }

    #[test]
    fn a_warning_ignore_before_a_function_covers_only_its_signature() {
        let source: &str = "@warning_ignore(\"unused_parameter\")\nfunc a(first,\n\t\tsecond):\n\tvar x = 1\n\nfunc b(third):\n\tpass\n";
        let ranges: Vec<IgnoreRange> = ignore_ranges(source);
        assert!(ranges[0].covers(0, Code::UnusedParameter) && ranges[0].covers(1, Code::UnusedParameter) && ranges[0].covers(2, Code::UnusedParameter));
        assert!(!ranges[0].covers(3, Code::UnusedParameter) && !ranges[0].covers(5, Code::UnusedParameter));
    }

    #[test]
    fn a_multi_line_initializer_and_the_same_line_form_are_covered() {
        let source: &str = "func a():\n\t@warning_ignore(\"unused_variable\") var x = [\n\t\t1,\n\t\t2\n\t]\n\tvar y = 2\n";
        let ranges: Vec<IgnoreRange> = ignore_ranges(source);
        let covered = |line: u32| ranges.iter().any(|range| range.covers(line, Code::UnusedVariable));
        assert!(covered(1) && covered(2) && covered(3) && covered(4) && !covered(5));
    }

    #[test]
    fn start_and_restore_cover_every_line_between_them() {
        let source: &str = "func a():\n\tvar before = 0\n\t@warning_ignore_start(\"unused_variable\")\n\tvar p = 1\n\tvar q = 2\n\t@warning_ignore_restore(\"unused_variable\")\n\tvar r = 3\n";
        let ranges: Vec<IgnoreRange> = ignore_ranges(source);
        let covered = |line: u32| ranges.iter().any(|range| range.covers(line, Code::UnusedVariable));
        assert!(!covered(1) && covered(2) && covered(3) && covered(4) && covered(5) && !covered(6));
    }

    #[test]
    fn engine_settings_carry_every_warning_level_and_the_rules() {
        let project: &str = "[debug]\n\ngdscript/warnings/enable=true\ngdscript/warnings/unused_variable=2\ngdscript/warnings/untyped_declaration=1\ngdscript/warnings/directory_rules={\n\"res://addons\": 1,\n\"res://vendor\": 0\n}\n";
        let settings: serde_json::Value = engine_settings(project);
        assert_eq!(settings["enable"], serde_json::json!(true));
        assert_eq!(settings["levels"]["unused_variable"], serde_json::json!(2));
        assert_eq!(settings["levels"]["untyped_declaration"], serde_json::json!(1));
        assert_eq!(settings["rules"]["res://addons"], serde_json::json!(1));
        assert_eq!(settings["rules"]["res://vendor"], serde_json::json!(0));
    }

    #[test]
    fn engine_settings_without_rules_or_levels_fall_back_to_the_defaults() {
        let settings: serde_json::Value = engine_settings("config_version=5\n");
        assert_eq!(settings["enable"], serde_json::json!(true));
        assert!(settings["levels"].as_object().unwrap().is_empty());
        assert!(settings["rules"].is_null());
        let legacy: serde_json::Value = engine_settings("[debug]\n\ngdscript/warnings/exclude_addons=false\n");
        assert_eq!(legacy["rules"]["res://addons"], serde_json::json!(1));
        assert_eq!(engine_settings("[debug]\n\ngdscript/warnings/enable=false\n")["enable"], serde_json::json!(false));
    }

    #[test]
    fn the_start_of_a_multi_line_statement_is_found() {
        let lines: Vec<&str> = "func a():\n\tvar x = [\n\t\t1,\n\t\t2\n\t]\n\tvar y = 1\n\tprint(1, \\\n\t\t2)\n".lines().collect();
        assert_eq!(statement_start(&lines, 0), 0);
        assert_eq!(statement_start(&lines, 2), 1);
        assert_eq!(statement_start(&lines, 4), 1);
        assert_eq!(statement_start(&lines, 5), 5);
        assert_eq!(statement_start(&lines, 7), 6);
    }

    #[test]
    fn an_unclosed_start_runs_to_the_end_of_the_file() {
        let ranges: Vec<IgnoreRange> = ignore_ranges("@warning_ignore_start(\"unused_variable\")\nfunc a():\n\tvar x = 1\n");
        assert!(ranges.iter().any(|range| range.covers(2, Code::UnusedVariable)));
    }
}
