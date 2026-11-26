const IMPLICIT_CONVERSIONS: &[(&str, &[&str])] = &[
    ("bool", &["int", "float"]),
    ("int", &["bool", "float"]),
    ("float", &["bool", "int"]),
    ("String", &["NodePath", "StringName"]),
    ("Vector2", &["Vector2i"]),
    ("Vector2i", &["Vector2"]),
    ("Rect2", &["Rect2i"]),
    ("Rect2i", &["Rect2"]),
    ("Transform2D", &["Transform3D"]),
    ("Vector3", &["Vector3i"]),
    ("Vector3i", &["Vector3"]),
    ("Vector4", &["Vector4i"]),
    ("Vector4i", &["Vector4"]),
    ("Quaternion", &["Basis"]),
    ("Basis", &["Quaternion"]),
    ("Transform3D", &["Transform2D", "Quaternion", "Basis", "Projection"]),
    ("Projection", &["Transform3D"]),
    ("Color", &["String", "int"]),
    ("RID", &["Object"]),
    ("Object", &[]),
    ("StringName", &["String"]),
    ("NodePath", &["String"]),
    ("Array", &["PackedByteArray", "PackedInt32Array", "PackedInt64Array", "PackedFloat32Array", "PackedFloat64Array", "PackedStringArray", "PackedColorArray", "PackedVector2Array", "PackedVector3Array", "PackedVector4Array"]),
    ("PackedByteArray", &["Array"]),
    ("PackedInt32Array", &["Array"]),
    ("PackedInt64Array", &["Array"]),
    ("PackedFloat32Array", &["Array"]),
    ("PackedFloat64Array", &["Array"]),
    ("PackedStringArray", &["Array"]),
    ("PackedVector2Array", &["Array"]),
    ("PackedVector3Array", &["Array"]),
    ("PackedColorArray", &["Array"]),
    ("PackedVector4Array", &["Array"]),
];

pub fn can_convert_strict(from: &str, to: &str) -> bool {
    from == to || to == "Variant" || IMPLICIT_CONVERSIONS.iter().find(|(target, _)| *target == to).is_some_and(|(_, sources)| sources.contains(&from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_convert_both_ways_and_text_types_convert() {
        assert!(can_convert_strict("float", "int") && can_convert_strict("int", "float") && can_convert_strict("bool", "int"));
        assert!(can_convert_strict("String", "StringName") && can_convert_strict("StringName", "String") && can_convert_strict("String", "NodePath"));
        assert!(can_convert_strict("String", "Color") && can_convert_strict("Vector2i", "Vector2") && can_convert_strict("Basis", "Quaternion"));
    }

    #[test]
    fn unrelated_types_do_not_convert() {
        assert!(!can_convert_strict("String", "int") && !can_convert_strict("Vector2", "Vector3") && !can_convert_strict("Array", "Dictionary") && !can_convert_strict("Callable", "String"));
        assert!(can_convert_strict("anything", "Variant") && can_convert_strict("Color", "Color"));
    }
}
