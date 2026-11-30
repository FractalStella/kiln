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
#[path = "../../../../tests/unit/modules/engine/runtime_xform/tests.rs"]
mod tests;
