use super::*;

#[test]
fn defaults_follow_godot() {
    let levels: Levels = Levels::default();
    assert!(levels.enabled);
    for code in [
        Code::UnusedVariable,
        Code::UnusedLocalConstant,
        Code::UnusedParameter,
        Code::ShadowedVariable,
        Code::ShadowedVariableBaseClass,
        Code::ShadowedGlobalIdentifier,
        Code::UnreachableCode,
    ] {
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
fn a_warning_can_be_set_on_or_off_as_older_versions_wrote_it() {
    let settings = raw_settings("[debug]\n\ngdscript/warnings/narrowing_conversion=false\ngdscript/warnings/shadowed_variable=true\n");
    assert_eq!(settings.levels, vec![("narrowing_conversion".to_string(), 0), ("shadowed_variable".to_string(), 1)]);
}

#[test]
fn directory_rules_and_the_old_exclude_addons_setting() {
    let rules: Levels = Levels::from_project(
        "[debug]\n\ngdscript/warnings/directory_rules={\n\"res://addons\": 1,\n\"res://addons/noisy\": 0,\n\"res://third_party\": 0\n}\n",
    );
    assert!(!rules.is_excluded("res://addons/kit/a.gd"));
    assert!(rules.is_excluded("res://addons/noisy/a.gd"));
    assert!(rules.is_excluded("res://third_party/x/a.gd"));
    assert!(!rules.is_excluded("res://game/a.gd"));
    assert!(!Levels::from_project("[debug]\n\ngdscript/warnings/exclude_addons=false\n").is_excluded("res://addons/a.gd"));
    assert!(Levels::from_project("[debug]\n\ngdscript/warnings/exclude_addons=true\n").is_excluded("res://addons/a.gd"));
}

#[test]
fn the_messages_match_godots_wording() {
    assert_eq!(
        unused_variable("unused"),
        r#"The local variable "unused" is declared but never used in the block. If this is intended, prefix it with an underscore: "_unused"."#
    );
    assert_eq!(
        unused_parameter("function_with_unused_argument", "p_arg2"),
        r#"The parameter "p_arg2" is never used in the function "function_with_unused_argument()". If this is intended, prefix it with an underscore: "_p_arg2"."#
    );
    assert_eq!(
        shadowed_variable("variable", "foo", "variable", 1),
        r#"The local variable "foo" is shadowing an already-declared variable at line 1 in the current class."#
    );
    assert_eq!(
        shadowed_in_native_base("variable", "reference", "method", "RefCounted"),
        r#"The local variable "reference" is shadowing an already-declared method in the base class "RefCounted"."#
    );
    assert_eq!(shadowed_global("variable", "Node", "native class"), r#"The variable "Node" has the same name as a native class."#);
    assert_eq!(unreachable_code("test"), r#"Unreachable code (statement after return) in function "test()"."#);
    assert_eq!(
        unsafe_property("layers", "Node"),
        r#"The property "layers" is not present on the inferred type "Node" (but may be present on a subtype)."#
    );
    assert_eq!(
        unsafe_method("get_instance", "Node"),
        r#"The method "get_instance()" is not present on the inferred type "Node" (but may be present on a subtype)."#
    );
}

#[test]
fn a_warning_ignore_covers_the_statement_head_but_not_its_body() {
    let source: &str = "func a():\n\t@warning_ignore(\"unused_variable\")\n\tif true:\n\t\tvar z = 1\n\n\t@warning_ignore(\"unused_variable\")\n\tvar x = 1\n\tvar y = 2\n";
    let ranges: Vec<IgnoreRange> = ignore_ranges(source);
    assert_eq!(ranges.len(), 2);
    assert!(
        ranges[0].covers(1, Code::UnusedVariable)
            && ranges[0].covers(2, Code::UnusedVariable)
            && !ranges[0].covers(3, Code::UnusedVariable)
    );
    assert!(ranges[1].covers(6, Code::UnusedVariable) && !ranges[1].covers(7, Code::UnusedVariable));
    assert!(!ranges[0].covers(2, Code::UnreachableCode));
}

#[test]
fn a_warning_ignore_before_a_function_covers_only_its_signature() {
    let source: &str = "@warning_ignore(\"unused_parameter\")\nfunc a(first,\n\t\tsecond):\n\tvar x = 1\n\nfunc b(third):\n\tpass\n";
    let ranges: Vec<IgnoreRange> = ignore_ranges(source);
    assert!(
        ranges[0].covers(0, Code::UnusedParameter)
            && ranges[0].covers(1, Code::UnusedParameter)
            && ranges[0].covers(2, Code::UnusedParameter)
    );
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
