use super::model::Brush;
use super::settings::{CSP, DIR, Dyn, PRESS, RAND, SPEED, TILT};
use crate::gfx::brush::settings::key;
use rusqlite::{Connection, params_from_iter};

fn records(size: u32, recs: &[Vec<u8>]) -> Vec<u8> {
    let mut o = vec![];
    for v in [12u32, recs.len() as u32, size] {
        o.extend_from_slice(&v.to_be_bytes());
    }
    for r in recs {
        o.extend_from_slice(r);
    }
    o
}
fn points(p: &[(f64, f64)]) -> Vec<u8> {
    records(16, &p.iter().map(|(x, y)| [x.to_be_bytes(), y.to_be_bytes()].concat()).collect::<Vec<_>>())
}
fn effector(d: Dyn) -> Vec<u8> {
    let mut used = 0u32;
    if d.src & PRESS != 0 {
        used |= 0x10;
    }
    if d.src & TILT != 0 {
        used |= 0x20;
    }
    if d.src & SPEED != 0 {
        used |= 0x40;
    }
    if d.src & RAND != 0 {
        used |= 0x80;
    }
    let m = (d.min * 100.0).round() as u32;
    let rnd = if d.src & RAND != 0 { ((1.0 - d.jitter) * 100.0).round() as u32 } else { m };
    // A reversed dynamic (QA-0267) is a falling curve.
    let press = if (d.curve - 1.0).abs() < 0.01 && !d.reverse {
        points(&[(0.0, 0.0), (1.0, 1.0)])
    } else {
        points(
            &(0..=4)
                .map(|i| {
                    let x = i as f64 / 4.0;
                    (x, (if d.reverse { 1.0 - x } else { x }).powf(d.curve as f64))
                })
                .collect::<Vec<_>>(),
        )
    };
    let tilt = points(&[(0.0, 1.0), (0.5, 1.0), (0.8, 0.0), (1.0, 0.0)]);
    let vel = points(&[(0.0, 1.0), (1.0, 0.0)]);
    let mut o = vec![];
    for w in [48u32, 0xF0, used, m, m, m, rnd, 0, press.len() as u32, tilt.len() as u32, 150, vel.len() as u32] {
        o.extend_from_slice(&w.to_be_bytes());
    }
    o.extend_from_slice(&press);
    o.extend_from_slice(&tilt);
    o.extend_from_slice(&vel);
    o
}
fn blend_no(i: usize) -> i64 {
    [0, 1, 2, 3, 4, 5, 6, 7, 9, 11, 12, 13, 17, 21, 22, 23, 24, 0, 0][i.min(18)]
}

enum C {
    I(i64),
    R(f64),
    B(Vec<u8>),
}

fn variant(b: &Brush) -> Vec<(&'static str, C)> {
    let n = |id: crate::gfx::brush::settings::Key| b.num(CSP, id) as f64;
    let on = |id: crate::gfx::brush::settings::Key| b.on(CSP, id) as i64;
    let dy = |id: crate::gfx::brush::settings::Key| b.dynm(CSP, id);
    let i = |v: f64| C::I(v.round() as i64);
    let an = dy(key::ANGLE_DYN);
    let mut rot = 3i64;
    if an.src & DIR != 0 || b.on(CSP, key::FOLLOW_LINE) {
        rot |= 0x40;
    }
    if an.src & RAND != 0 {
        rot |= 0x80;
    }
    let spray_dir = [1i64, 1 | 0x80, 1 | 0x40][b.pick(CSP, key::SPRAY_DIR).min(2)];
    let show: Vec<Vec<u8>> = [1000u32, 10, 20, 40].iter().map(|v| v.to_be_bytes().to_vec()).collect();
    let mut v = vec![
        ("VariantShowSeparator", C::I(0)),
        ("VariantShowParam", C::B(records(4, &show))),
        ("BrushSize", C::R(n(key::SIZE))),
        ("BrushSizeUnit", C::I(0)),
        ("BrushSizeEffector", C::B(effector(dy(key::SIZE_DYN)))),
        ("Opacity", i(n(key::OPACITY))),
        ("BrushOpacityEffector", C::B(effector(dy(key::OPACITY_DYN)))),
        ("CompositeMode", C::I(blend_no(b.pick(CSP, key::BLEND)))),
        ("AntiAlias", C::I(b.pick(CSP, key::ANTIALIAS) as i64)),
        ("BrushFlow", i(n(key::FLOW))),
        ("BrushFlowEffector", C::B(effector(dy(key::FLOW_DYN)))),
        ("BrushHardness", i(n(key::HARDNESS).max(1.0))),
        ("BrushThickness", i(n(key::ROUNDNESS))),
        ("BrushVerticalThicknes", C::I(b.pick(CSP, key::THICK_DIR) as i64)),
        ("BrushRotation", C::R(n(key::ANGLE))),
        ("BrushRotationEffector", C::I(rot)),
        ("BrushRotationRandomScale", i(if an.src & RAND != 0 { an.jitter as f64 * 100.0 } else { 0.0 })),
        ("BrushUsePatternImage", C::I(0)),
        ("BrushPatternReverseHorizontal", C::I(on(key::FLIP_X))),
        ("BrushPatternReverseVertical", C::I(on(key::FLIP_Y))),
        ("BrushAutoIntervalType", C::I([3, 2, 1, 0][b.pick(CSP, key::GAP_MODE).min(3)])),
        ("BrushInterval", C::R(n(key::SPACING).clamp(0.1, 300.0))),
        ("BrushUseSpray", C::I(on(key::SPRAY_ON))),
        ("BrushSpraySize", C::R(n(key::SPRAY_SIZE))),
        ("BrushSpraySizeEffector", C::B(effector(dy(key::SPRAY_SIZE_DYN)))),
        ("BrushSprayDensity", i((n(key::SPRAY_DENSITY) / 100.0 * 15.0 + 1.0).clamp(1.0, 16.0))),
        ("BrushSprayDensityEffector", C::B(effector(dy(key::SPRAY_DENSITY_DYN)))),
        ("BrushSprayBias", i((n(key::SPRAY_DEV) - 50.0) * 2.0)),
        ("BrushRotationInSpray", C::I(spray_dir)),
        ("BrushUseWaterColor", C::I(on(key::MIX_ON))),
        ("BrushWaterColor", C::I(b.pick(CSP, key::MIX_MODE) as i64)),
        ("BrushMixColor", i(n(key::PAINT_AMOUNT))),
        ("BrushMixAlpha", i(n(key::PAINT_DENSITY))),
        ("BrushMixColorExtension", i(n(key::COLOR_STRETCH))),
        ("BrushUseWaterEdge", C::I(on(key::WC_ON))),
        ("BrushWaterEdgeRadius", C::R((n(key::WC_RANGE) / 50.0 * 8.5).clamp(0.1, 8.5))),
        ("BrushWaterEdgeAlphaPower", i(n(key::WC_OPACITY))),
        ("BrushWaterEdgeValuePower", i(n(key::WC_DARK))),
        ("BrushWaterEdgeBlur", C::R(n(key::WC_BLUR))),
        ("BrushWaterEdgeAfterDrag", C::I(on(key::WC_RELEASE))),
        ("FlickerReduction", i(n(key::STABILIZE))),
        ("FlickerReductionBySpeed", C::I(on(key::CSP_SPEED_ADJ))),
        ("BrushUseRevision", C::I((n(key::CSP_POST) > 0.0) as i64)),
        ("BrushRevision", i(n(key::CSP_POST))),
        ("BrushUseVectorMagnet", C::I(on(key::CSP_VECTOR_SNAP))),
        (
            "BrushChangePatternColor",
            C::I((n(key::HUE_JIT) + n(key::SAT_JIT) + n(key::BRI_JIT) > 0.0 && b.on(CSP, key::COLOR_PER_TIP)) as i64),
        ),
        ("BrushHueChange", i(n(key::HUE_JIT) * 1.8)),
        ("BrushSaturationChange", i(n(key::SAT_JIT))),
        ("BrushValueChange", i(n(key::BRI_JIT))),
        (
            "BrushChangeStrokeColor",
            C::I((n(key::HUE_JIT) + n(key::SAT_JIT) + n(key::BRI_JIT) > 0.0 && !b.on(CSP, key::COLOR_PER_TIP)) as i64),
        ),
        ("BrushStrokeHueChange", i(n(key::HUE_JIT) * 1.8)),
        ("BrushStrokeSaturationChange", i(n(key::SAT_JIT))),
        ("BrushStrokeValueChange", i(n(key::BRI_JIT))),
    ];
    if n(key::TAPER_START) > 0.0 || n(key::TAPER_END) > 0.0 {
        let mode = b.pick(CSP, key::TAPER_MODE) as i64;
        let mut targets = vec![];
        if b.on(CSP, key::TAPER_SIZE) {
            targets.push([1001u32.to_be_bytes(), 1u32.to_be_bytes(), 0u32.to_be_bytes()].concat());
        }
        v.extend([
            ("BrushUseIn", C::I(1)),
            ("BrushInOutType", C::I(mode)),
            ("BrushInLength", C::R(n(key::TAPER_START))),
            ("BrushOutLength", C::R(n(key::TAPER_END))),
            ("BrushInRatio", i(n(key::TAPER_START))),
            ("BrushOutRatio", i(n(key::TAPER_END))),
            ("BrushInOutBySpeed", C::I(on(key::TAPER_SPEED))),
            ("BrushInOutTarget", C::B(records(12, &targets))),
        ]);
    }
    v
}

fn uuid_bytes() -> Vec<u8> {
    super::model::new_uuid()
        .replace('-', "")
        .as_bytes()
        .chunks(2)
        .map(|h| u8::from_str_radix(std::str::from_utf8(h).unwrap_or("0"), 16).unwrap_or(0))
        .collect()
}

pub fn write(b: &Brush) -> anyhow::Result<Vec<u8>> {
    let tmp = std::env::temp_dir().join(format!("kiln-sut-{}.sut", super::model::new_uuid()));
    let _ = std::fs::remove_file(&tmp);
    let r = (|| -> rusqlite::Result<()> {
        let c = Connection::open(&tmp)?;
        let cols = variant(b);
        let mut sql = String::from("CREATE TABLE Manager(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, ToolType INTEGER DEFAULT NULL, Version INTEGER DEFAULT NULL, RootUuid BLOB DEFAULT NULL, CurrentNodeUuid BLOB DEFAULT NULL, MaxVariantID INTEGER DEFAULT NULL, CommonVariantID INTEGER DEFAULT NULL, ObjectNodeUuid BLOB DEFAULT NULL, SavedCount INTEGER DEFAULT NULL, PressureGraph NULL DEFAULT NULL, PressureGraphInitialized INTEGER DEFAULT NULL, UsePressureFile INTEGER DEFAULT NULL);
CREATE TABLE Node(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, NodeUuid BLOB DEFAULT NULL, NodeName TEXT DEFAULT NULL, NodeShortCutKey INTEGER DEFAULT NULL, NodeIcon INTEGER DEFAULT NULL, NodeIconColor INTEGER DEFAULT NULL, NodeHidden INTEGER DEFAULT NULL, NodeInstalledState INTEGER DEFAULT NULL, NodeInstalledVersion INTEGER DEFAULT NULL, NodeLock INTEGER DEFAULT NULL, NodeInputOp INTEGER DEFAULT NULL, NodeOutputOp INTEGER DEFAULT NULL, NodeRangeOp INTEGER DEFAULT NULL, NodeNextUuid BLOB DEFAULT NULL, NodeFirstChildUuid BLOB DEFAULT NULL, NodeSelectedUuid BLOB DEFAULT NULL, NodeVariantID INTEGER DEFAULT NULL, NodeInitVariantID INTEGER DEFAULT NULL, NodeCustomIcon NULL DEFAULT NULL, NodeHideByGrade INTEGER DEFAULT NULL, NodeDefaultIdentifier INTEGER DEFAULT NULL);
CREATE TABLE MaterialFile(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, InstallFolder INTEGER DEFAULT NULL, OriginalPath TEXT DEFAULT NULL, OldMaterial INTEGER DEFAULT NULL, FileData BLOB DEFAULT NULL, CatalogPath TEXT DEFAULT NULL, MaterialUuid TEXT DEFAULT NULL);
CREATE TABLE Variant(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, VariantID INTEGER DEFAULT NULL");
        for (k, v) in &cols {
            sql += &format!(
                ", {k} {} DEFAULT NULL",
                match v {
                    C::I(_) => "INTEGER",
                    C::R(_) => "REAL",
                    C::B(_) => "BLOB",
                }
            );
        }
        sql += ");";
        c.execute_batch(&sql)?;
        let node = uuid_bytes();
        let none = vec![0u8];
        c.execute("INSERT INTO Manager(ToolType, Version, RootUuid, CurrentNodeUuid, MaxVariantID, CommonVariantID, ObjectNodeUuid, SavedCount, PressureGraphInitialized, UsePressureFile) VALUES (0, 126, ?1, ?2, 1, 0, ?3, 1, 0, 0)", rusqlite::params![node, none, node])?;
        c.execute("INSERT INTO Node(NodeUuid, NodeName, NodeShortCutKey, NodeIcon, NodeIconColor, NodeHidden, NodeInstalledState, NodeInstalledVersion, NodeLock, NodeInputOp, NodeOutputOp, NodeRangeOp, NodeNextUuid, NodeFirstChildUuid, NodeSelectedUuid, NodeVariantID, NodeInitVariantID, NodeHideByGrade, NodeDefaultIdentifier) VALUES (?1, ?2, 0, 128, 0, 0, 0, 0, 0, 1, 10, 0, ?3, ?3, ?3, 1, 1, 0, 0)",
            rusqlite::params![node, b.name, none])?;
        let names: Vec<&str> = cols.iter().map(|(k, _)| *k).collect();
        let q = format!("INSERT INTO Variant(VariantID, {}) VALUES (1{})", names.join(", "), ", ?".repeat(names.len()));
        let vals: Vec<rusqlite::types::Value> = cols
            .into_iter()
            .map(|(_, v)| match v {
                C::I(i) => rusqlite::types::Value::Integer(i),
                C::R(r) => rusqlite::types::Value::Real(r),
                C::B(b) => rusqlite::types::Value::Blob(b),
            })
            .collect();
        c.execute(&q, params_from_iter(vals))?;
        Ok(())
    })();
    let out = r.map_err(anyhow::Error::from).and_then(|_| Ok(std::fs::read(&tmp)?));
    let _ = std::fs::remove_file(&tmp);
    out
}

pub fn picture_note(b: &Brush) -> Option<String> {
    let tip = b.vals.pick(key::TIP_KIND) != 1;
    let grain = b.on(CSP, key::GRAIN_ON);
    let dual = b.on(CSP, key::DUAL_ON);
    if !tip && !grain && !dual {
        return None;
    }
    Some(format!(
        "Clip Studio stores brush pictures in its own encrypted material format, so this .sut uses a round tip with all the other settings.\nTo get the picture back in Clip Studio:\n1. Open the PNG next to this file ({}).\n2. Edit > Register Material > Image, tick \"Use for brush tip shape\"{}.\n3. In the sub tool's Brush tip, choose Material and pick it.\n",
        [tip.then_some("tip"), grain.then_some("grain (paper texture)"), dual.then_some("dual tip")]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", "),
        if grain { " (for the grain: \"Use for paper texture\")" } else { "" }
    ))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/brushes/tabs/brushes/sut/tests.rs"]
mod tests;
