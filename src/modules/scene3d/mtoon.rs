use serde_json::Value;

#[derive(Debug, Default, PartialEq)]
pub struct Toon {
    pub color: Option<[f32; 3]>,
    pub shade: Option<[f32; 3]>,
    pub cutout: bool,
    pub double_sided: bool,
}

fn rgb(v: &Value) -> Option<[f32; 3]> {
    let a = v.as_array()?;
    Some([a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32, a.get(2)?.as_f64()? as f32])
}

fn encode(c: [f32; 3]) -> [f32; 3] {
    c.map(|x| {
        let x = x.clamp(0.0, 1.0);
        if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
    })
}

pub fn read(root: &Value, material: usize) -> Option<Toon> {
    let one = &root["materials"][material]["extensions"]["VRMC_materials_mtoon"];
    if one.is_object() {
        return Some(Toon { color: None, shade: rgb(&one["shadeColorFactor"]).map(encode), cutout: false, double_sided: false });
    }
    let old = &root["extensions"]["VRM"]["materialProperties"][material];
    if !old["shader"].as_str().is_some_and(|s| s.contains("MToon")) {
        return None;
    }
    Some(Toon {
        color: rgb(&old["vectorProperties"]["_Color"]),
        shade: rgb(&old["vectorProperties"]["_ShadeColor"]),
        cutout: old["floatProperties"]["_BlendMode"].as_f64() == Some(1.0),
        double_sided: old["floatProperties"]["_CullMode"].as_f64() == Some(0.0),
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/modules/scene3d/mtoon/tests.rs"]
mod tests;
