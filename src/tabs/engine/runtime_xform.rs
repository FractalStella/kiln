pub(crate) struct Base {
    pub path: String,
    pub position: [f64; 2],
    pub rotation: f64,
    pub scale: [f64; 2],
    pub touched: Option<&'static str>,
}

pub(super) fn numbers_in(text: &str) -> Vec<f64> {
    let inner: &str = match (text.find('('), text.rfind(')')) {
        (Some(open), Some(close)) if close > open => &text[open + 1..close],
        _ => text,
    };
    inner.split(',').filter_map(|part| part.trim().parse::<f64>().ok()).collect()
}

fn pair(text: &str) -> Option<[f64; 2]> {
    if !text.trim_start().starts_with("Vector2(") {
        return None;
    }
    match numbers_in(text).as_slice() {
        [x, y] => Some([*x, *y]),
        _ => None,
    }
}

fn vector_text(x: f64, y: f64) -> String {
    format!("Vector2({x:.4}, {y:.4})")
}

pub(super) fn base_from(path: &str, props: &[(String, String)]) -> Option<Base> {
    let find = |name: &str| props.iter().find(|(prop, _)| prop == name).map(|(_, value)| value.as_str());
    Some(Base {
        path: path.to_string(),
        position: pair(find("position")?)?,
        rotation: find("rotation")?.trim().parse::<f64>().ok()?,
        scale: pair(find("scale")?)?,
        touched: None,
    })
}

pub(super) fn dragged(mode: &str, base: &Base, first: f64, second: f64) -> Option<(&'static str, String)> {
    match mode {
        "move" => Some(("position", vector_text(base.position[0] + first, base.position[1] + second))),
        "rotate" => Some(("rotation", format!("{:.6}", base.rotation + first * 0.01))),
        "scale" => {
            let factor: f64 = (1.0 + first * 0.005).max(0.01);
            Some(("scale", vector_text(base.scale[0] * factor, base.scale[1] * factor)))
        }
        _ => None,
    }
}

pub(super) fn original(base: &Base, name: &str) -> Option<String> {
    match name {
        "position" => Some(vector_text(base.position[0], base.position[1])),
        "rotation" => Some(format!("{:.6}", base.rotation)),
        "scale" => Some(vector_text(base.scale[0], base.scale[1])),
        _ => None,
    }
}

fn short(value: f64) -> String {
    let text: String = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub(super) fn watch_value(expression: &str, props: &[(String, String)]) -> Option<String> {
    let expression: &str = expression.trim();
    let find = |name: &str| props.iter().find(|(prop, _)| prop == name).map(|(_, value)| value.as_str());
    if let Some(value) = find(expression) {
        return Some(value.to_string());
    }
    let (name, tail): (&str, &str) = expression.rsplit_once('.')?;
    let value: &str = find(name)?;
    let parts: Vec<f64> = numbers_in(value);
    if !value.contains('(') || parts.is_empty() {
        return None;
    }
    match tail {
        "x" => parts.first().map(|n| short(*n)),
        "y" => parts.get(1).map(|n| short(*n)),
        "z" => parts.get(2).map(|n| short(*n)),
        "length()" => Some(short(parts.iter().map(|n| n * n).sum::<f64>().sqrt())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props() -> Vec<(String, String)> {
        vec![("position".into(), "Vector2(7, 9)".into()), ("rotation".into(), "0.5".into()), ("scale".into(), "Vector2(1.500, 2)".into()), ("visible".into(), "true".into())]
    }

    #[test]
    fn a_2d_part_gives_a_base() {
        let base: Base = base_from("Main/Ball", &props()).unwrap();
        assert_eq!(base.position, [7.0, 9.0]);
        assert_eq!(base.rotation, 0.5);
        assert_eq!(base.scale, [1.5, 2.0]);
    }

    #[test]
    fn parts_without_a_2d_transform_give_none() {
        assert!(base_from("Cam", &[("position".into(), "Vector3(1, 2, 3)".into()), ("rotation".into(), "Vector3(0, 0, 0)".into())]).is_none());
        assert!(base_from("Node", &[("name".into(), "\"x\"".into())]).is_none());
        let mut half: Vec<(String, String)> = props();
        half.retain(|(name, _)| name != "scale");
        assert!(base_from("Main", &half).is_none());
    }

    #[test]
    fn moving_adds_the_drag_to_the_start_position() {
        let base: Base = base_from("Main", &props()).unwrap();
        assert_eq!(dragged("move", &base, 20.0, -4.0), Some(("position", "Vector2(27.0000, 5.0000)".into())));
    }

    #[test]
    fn rotating_turns_a_hundredth_of_a_radian_per_pixel() {
        let base: Base = base_from("Main", &props()).unwrap();
        assert_eq!(dragged("rotate", &base, 100.0, 0.0), Some(("rotation", "1.500000".into())));
    }

    #[test]
    fn scaling_never_flips_or_vanishes() {
        let base: Base = base_from("Main", &props()).unwrap();
        assert_eq!(dragged("scale", &base, 200.0, 0.0), Some(("scale", "Vector2(3.0000, 4.0000)".into())));
        assert_eq!(dragged("scale", &base, -5000.0, 0.0), Some(("scale", "Vector2(0.0150, 0.0200)".into())));
        assert_eq!(dragged("shear", &base, 1.0, 1.0), None);
    }

    #[test]
    fn watches_read_a_property_or_a_component_of_it() {
        let mut list: Vec<(String, String)> = props();
        list.push(("velocity".into(), "Vector2(3, 4)".into()));
        list.push(("health".into(), "12".into()));
        assert_eq!(watch_value("health", &list).as_deref(), Some("12"));
        assert_eq!(watch_value(" position ", &list).as_deref(), Some("Vector2(7, 9)"));
        assert_eq!(watch_value("position.y", &list).as_deref(), Some("9"));
        assert_eq!(watch_value("scale.x", &list).as_deref(), Some("1.5"));
        assert_eq!(watch_value("velocity.length()", &list).as_deref(), Some("5"));
        assert_eq!(watch_value("health.x", &list), None);
        assert_eq!(watch_value("missing", &list), None);
        assert_eq!(watch_value("velocity.w", &list), None);
    }

    #[test]
    fn the_original_value_can_be_written_back() {
        let base: Base = base_from("Main", &props()).unwrap();
        assert_eq!(original(&base, "position").as_deref(), Some("Vector2(7.0000, 9.0000)"));
        assert_eq!(original(&base, "rotation").as_deref(), Some("0.500000"));
        assert_eq!(original(&base, "scale").as_deref(), Some("Vector2(1.5000, 2.0000)"));
        assert_eq!(original(&base, "name"), None);
    }
}
