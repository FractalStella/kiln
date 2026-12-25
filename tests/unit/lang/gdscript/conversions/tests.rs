use super::*;

#[test]
fn numbers_convert_both_ways_and_text_types_convert() {
    assert!(can_convert_strict("float", "int") && can_convert_strict("int", "float") && can_convert_strict("bool", "int"));
    assert!(
        can_convert_strict("String", "StringName")
            && can_convert_strict("StringName", "String")
            && can_convert_strict("String", "NodePath")
    );
    assert!(
        can_convert_strict("String", "Color") && can_convert_strict("Vector2i", "Vector2") && can_convert_strict("Basis", "Quaternion")
    );
}

#[test]
fn unrelated_types_do_not_convert() {
    assert!(
        !can_convert_strict("String", "int")
            && !can_convert_strict("Vector2", "Vector3")
            && !can_convert_strict("Array", "Dictionary")
            && !can_convert_strict("Callable", "String")
    );
    assert!(can_convert_strict("anything", "Variant") && can_convert_strict("Color", "Color"));
}
