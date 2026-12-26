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
    UnassignedVariable,
    UnassignedVariableOpAssign,
    UnusedPrivateClassVariable,
    UnusedSignal,
    UnreachablePattern,
    StandaloneExpression,
    StandaloneTernary,
    IncompatibleTernary,
    UntypedDeclaration,
    InferredDeclaration,
    UnsafeCast,
    UnsafeCallArgument,
    UnsafeVoidReturn,
    ReturnValueDiscarded,
    StaticCalledOnInstance,
    MissingTool,
    RedundantStaticUnload,
    RedundantAwait,
    MissingAwait,
    AssertAlwaysTrue,
    AssertAlwaysFalse,
    IntegerDivision,
    NarrowingConversion,
    IntAsEnumWithoutCast,
    IntAsEnumWithoutMatch,
    EnumVariableWithoutDefault,
    EmptyFile,
    DeprecatedKeyword,
    ConfusableIdentifier,
    ConfusableLocalDeclaration,
    ConfusableLocalUsage,
    ConfusableCaptureReassignment,
    ConfusableTemporaryModification,
    InferenceOnVariant,
    NativeMethodOverride,
    GetNodeDefaultWithoutOnready,
    OnreadyWithExport,
    PropertyUsedAsFunction,
    ConstantUsedAsFunction,
    FunctionUsedAsProperty,
}

impl Code {
    pub const ALL: [Code; 49] = [
        Code::UnusedVariable,
        Code::UnusedLocalConstant,
        Code::UnusedParameter,
        Code::ShadowedVariable,
        Code::ShadowedVariableBaseClass,
        Code::ShadowedGlobalIdentifier,
        Code::UnreachableCode,
        Code::UnsafePropertyAccess,
        Code::UnsafeMethodAccess,
        Code::UnassignedVariable,
        Code::UnassignedVariableOpAssign,
        Code::UnusedPrivateClassVariable,
        Code::UnusedSignal,
        Code::UnreachablePattern,
        Code::StandaloneExpression,
        Code::StandaloneTernary,
        Code::IncompatibleTernary,
        Code::UntypedDeclaration,
        Code::InferredDeclaration,
        Code::UnsafeCast,
        Code::UnsafeCallArgument,
        Code::UnsafeVoidReturn,
        Code::ReturnValueDiscarded,
        Code::StaticCalledOnInstance,
        Code::MissingTool,
        Code::RedundantStaticUnload,
        Code::RedundantAwait,
        Code::MissingAwait,
        Code::AssertAlwaysTrue,
        Code::AssertAlwaysFalse,
        Code::IntegerDivision,
        Code::NarrowingConversion,
        Code::IntAsEnumWithoutCast,
        Code::IntAsEnumWithoutMatch,
        Code::EnumVariableWithoutDefault,
        Code::EmptyFile,
        Code::DeprecatedKeyword,
        Code::ConfusableIdentifier,
        Code::ConfusableLocalDeclaration,
        Code::ConfusableLocalUsage,
        Code::ConfusableCaptureReassignment,
        Code::ConfusableTemporaryModification,
        Code::InferenceOnVariant,
        Code::NativeMethodOverride,
        Code::GetNodeDefaultWithoutOnready,
        Code::OnreadyWithExport,
        Code::PropertyUsedAsFunction,
        Code::ConstantUsedAsFunction,
        Code::FunctionUsedAsProperty,
    ];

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
            Code::UnassignedVariable => "UNASSIGNED_VARIABLE",
            Code::UnassignedVariableOpAssign => "UNASSIGNED_VARIABLE_OP_ASSIGN",
            Code::UnusedPrivateClassVariable => "UNUSED_PRIVATE_CLASS_VARIABLE",
            Code::UnusedSignal => "UNUSED_SIGNAL",
            Code::UnreachablePattern => "UNREACHABLE_PATTERN",
            Code::StandaloneExpression => "STANDALONE_EXPRESSION",
            Code::StandaloneTernary => "STANDALONE_TERNARY",
            Code::IncompatibleTernary => "INCOMPATIBLE_TERNARY",
            Code::UntypedDeclaration => "UNTYPED_DECLARATION",
            Code::InferredDeclaration => "INFERRED_DECLARATION",
            Code::UnsafeCast => "UNSAFE_CAST",
            Code::UnsafeCallArgument => "UNSAFE_CALL_ARGUMENT",
            Code::UnsafeVoidReturn => "UNSAFE_VOID_RETURN",
            Code::ReturnValueDiscarded => "RETURN_VALUE_DISCARDED",
            Code::StaticCalledOnInstance => "STATIC_CALLED_ON_INSTANCE",
            Code::MissingTool => "MISSING_TOOL",
            Code::RedundantStaticUnload => "REDUNDANT_STATIC_UNLOAD",
            Code::RedundantAwait => "REDUNDANT_AWAIT",
            Code::MissingAwait => "MISSING_AWAIT",
            Code::AssertAlwaysTrue => "ASSERT_ALWAYS_TRUE",
            Code::AssertAlwaysFalse => "ASSERT_ALWAYS_FALSE",
            Code::IntegerDivision => "INTEGER_DIVISION",
            Code::NarrowingConversion => "NARROWING_CONVERSION",
            Code::IntAsEnumWithoutCast => "INT_AS_ENUM_WITHOUT_CAST",
            Code::IntAsEnumWithoutMatch => "INT_AS_ENUM_WITHOUT_MATCH",
            Code::EnumVariableWithoutDefault => "ENUM_VARIABLE_WITHOUT_DEFAULT",
            Code::EmptyFile => "EMPTY_FILE",
            Code::DeprecatedKeyword => "DEPRECATED_KEYWORD",
            Code::ConfusableIdentifier => "CONFUSABLE_IDENTIFIER",
            Code::ConfusableLocalDeclaration => "CONFUSABLE_LOCAL_DECLARATION",
            Code::ConfusableLocalUsage => "CONFUSABLE_LOCAL_USAGE",
            Code::ConfusableCaptureReassignment => "CONFUSABLE_CAPTURE_REASSIGNMENT",
            Code::ConfusableTemporaryModification => "CONFUSABLE_TEMPORARY_MODIFICATION",
            Code::InferenceOnVariant => "INFERENCE_ON_VARIANT",
            Code::NativeMethodOverride => "NATIVE_METHOD_OVERRIDE",
            Code::GetNodeDefaultWithoutOnready => "GET_NODE_DEFAULT_WITHOUT_ONREADY",
            Code::OnreadyWithExport => "ONREADY_WITH_EXPORT",
            Code::PropertyUsedAsFunction => "PROPERTY_USED_AS_FUNCTION",
            Code::ConstantUsedAsFunction => "CONSTANT_USED_AS_FUNCTION",
            Code::FunctionUsedAsProperty => "FUNCTION_USED_AS_PROPERTY",
        }
    }

    pub fn from_name(name: &str) -> Option<Code> {
        let wanted: String = name.to_ascii_uppercase();
        Code::ALL.into_iter().find(|code| code.name() == wanted)
    }

    pub fn default_level(self) -> Level {
        match self {
            Code::UnsafePropertyAccess
            | Code::UnsafeMethodAccess
            | Code::UntypedDeclaration
            | Code::InferredDeclaration
            | Code::UnsafeCast
            | Code::UnsafeCallArgument
            | Code::ReturnValueDiscarded
            | Code::MissingAwait => Level::Ignore,
            Code::InferenceOnVariant | Code::NativeMethodOverride | Code::GetNodeDefaultWithoutOnready | Code::OnreadyWithExport => {
                Level::Error
            }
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
                // Games made with older versions say on or off, which the engine still reads as 1 or 0.
                let number = match value {
                    "true" => Some(1),
                    "false" => Some(0),
                    _ => value.parse::<i64>().ok(),
                };
                raw.levels.extend(number.map(|number| (other.to_string(), number)));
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
    let levels: serde_json::Map<String, serde_json::Value> =
        raw.levels.into_iter().map(|(name, number)| (name, serde_json::json!(number))).collect();
    let rule_map: Option<serde_json::Map<String, serde_json::Value>> = rules.map(|list| {
        list.into_iter()
            .map(|(directory, excluded)| (directory.trim_end_matches('/').to_string(), serde_json::json!(if excluded { 0 } else { 1 })))
            .collect()
    });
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
        let deepest: Option<&(String, bool)> = self
            .excluded_directories
            .iter()
            .filter(|(directory, _)| resource_path.starts_with(directory.as_str()))
            .max_by_key(|(directory, _)| directory.matches('/').count());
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
    annotation.split(['"', '\'']).skip(1).step_by(2).filter_map(Code::from_name).collect()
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
    format!(
        r#"The local variable "{name}" is declared but never used in the block. If this is intended, prefix it with an underscore: "_{name}"."#
    )
}

pub fn unused_local_constant(name: &str) -> String {
    format!(
        r#"The local constant "{name}" is declared but never used in the block. If this is intended, prefix it with an underscore: "_{name}"."#
    )
}

pub fn unused_parameter(function: &str, name: &str) -> String {
    format!(
        r#"The parameter "{name}" is never used in the function "{function}()". If this is intended, prefix it with an underscore: "_{name}"."#
    )
}

pub fn shadowed_variable(context: &str, name: &str, member_kind: &str, member_line: u32) -> String {
    format!(r#"The local {context} "{name}" is shadowing an already-declared {member_kind} at line {member_line} in the current class."#)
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
#[path = "../../../tests/unit/lang/gdscript/warnings/tests.rs"]
mod tests;
