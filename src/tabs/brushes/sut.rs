//! Clip Studio Paint sub tool (`.sut`): an SQLite file with Manager, Node, Variant and MaterialFile tables. Column names,
//! blob layouts and the rule that `VariantShowParam` must be present come from the csp-format project's writer, which was
//! checked by importing into CSP EX 5.1.4. CSP's own tip/paper pictures are encrypted material files nobody can write yet, so a
//! picture tip is exported as a round tip of the same settings and the PNGs go beside it for the user to register.
use super::model::Brush;
use super::settings::{Dyn, CSP, DIR, PRESS, RAND, SPEED, TILT};
use rusqlite::{params_from_iter, Connection};

fn records(size: u32, recs: &[Vec<u8>]) -> Vec<u8> { let mut o = vec![]; for v in [12u32, recs.len() as u32, size] { o.extend_from_slice(&v.to_be_bytes()); } for r in recs { o.extend_from_slice(r); } o }
fn points(p: &[(f64, f64)]) -> Vec<u8> { records(16, &p.iter().map(|(x, y)| [x.to_be_bytes(), y.to_be_bytes()].concat()).collect::<Vec<_>>()) }
/// The effector blob: which inputs drive a setting, their minimums and the pressure/tilt/velocity graphs.
fn effector(d: Dyn) -> Vec<u8> {
    let mut used = 0u32; if d.src & PRESS != 0 { used |= 0x10; } if d.src & TILT != 0 { used |= 0x20; } if d.src & SPEED != 0 { used |= 0x40; } if d.src & RAND != 0 { used |= 0x80; }
    let m = (d.min * 100.0).round() as u32; let rnd = if d.src & RAND != 0 { ((1.0 - d.jitter) * 100.0).round() as u32 } else { m };
    let press = if (d.curve - 1.0).abs() < 0.01 { points(&[(0.0, 0.0), (1.0, 1.0)]) } else { points(&(0..=4).map(|i| { let x = i as f64 / 4.0; (x, x.powf(d.curve as f64)) }).collect::<Vec<_>>()) };
    let tilt = points(&[(0.0, 1.0), (0.5, 1.0), (0.8, 0.0), (1.0, 0.0)]); let vel = points(&[(0.0, 1.0), (1.0, 0.0)]);
    let mut o = vec![]; for w in [48u32, 0xF0, used, m, m, m, rnd, 0, press.len() as u32, tilt.len() as u32, 150, vel.len() as u32] { o.extend_from_slice(&w.to_be_bytes()); }
    o.extend_from_slice(&press); o.extend_from_slice(&tilt); o.extend_from_slice(&vel); o
}
/// CSP's blend mode numbers (the .clip layer numbering) for our `BLENDS` list.
fn blend_no(i: usize) -> i64 { [0, 1, 2, 3, 4, 5, 6, 7, 9, 11, 12, 13, 17, 21, 22, 23, 24, 0, 0][i.min(18)] }

enum C { I(i64), R(f64), B(Vec<u8>) }

/// The Variant columns of a brush.
fn variant(b: &Brush) -> Vec<(&'static str, C)> {
    let n = |id: &str| b.num(CSP, id) as f64; let on = |id: &str| b.on(CSP, id) as i64; let dy = |id: &str| b.dynm(CSP, id); let i = |v: f64| C::I(v.round() as i64);
    let an = dy("angle_dyn"); let mut rot = 3i64; if an.src & DIR != 0 || b.on(CSP, "follow_line") { rot |= 0x40; } if an.src & RAND != 0 { rot |= 0x80; }
    let spray_dir = [1i64, 1 | 0x80, 1 | 0x40][b.pick(CSP, "spray_dir").min(2)];
    let show: Vec<Vec<u8>> = [1000u32, 10, 20, 40].iter().map(|v| v.to_be_bytes().to_vec()).collect();
    let mut v = vec![
        ("VariantShowSeparator", C::I(0)), ("VariantShowParam", C::B(records(4, &show))),
        ("BrushSize", C::R(n("size"))), ("BrushSizeUnit", C::I(0)), ("BrushSizeEffector", C::B(effector(dy("size_dyn")))),
        ("Opacity", i(n("opacity"))), ("BrushOpacityEffector", C::B(effector(dy("opacity_dyn")))), ("CompositeMode", C::I(blend_no(b.pick(CSP, "blend")))), ("AntiAlias", C::I(b.pick(CSP, "antialias") as i64)),
        ("BrushFlow", i(n("flow"))), ("BrushFlowEffector", C::B(effector(dy("flow_dyn")))),
        ("BrushHardness", i(n("hardness").max(1.0))), ("BrushThickness", i(n("roundness"))), ("BrushVerticalThicknes", C::I(b.pick(CSP, "thick_dir") as i64)), ("BrushRotation", C::R(n("angle"))), ("BrushRotationEffector", C::I(rot)),
        ("BrushRotationRandomScale", i(if an.src & RAND != 0 { an.jitter as f64 * 100.0 } else { 0.0 })),
        ("BrushUsePatternImage", C::I(0)), ("BrushPatternReverseHorizontal", C::I(on("flip_x"))), ("BrushPatternReverseVertical", C::I(on("flip_y"))),
        ("BrushAutoIntervalType", C::I([3, 2, 1, 0][b.pick(CSP, "gap_mode").min(3)])), ("BrushInterval", C::R(n("spacing").clamp(0.1, 300.0))),
        ("BrushUseSpray", C::I(on("spray_on"))), ("BrushSpraySize", C::R(n("spray_size"))), ("BrushSpraySizeEffector", C::B(effector(dy("spray_size_dyn")))), ("BrushSprayDensity", i((n("spray_density") / 100.0 * 15.0 + 1.0).clamp(1.0, 16.0))),
        ("BrushSprayDensityEffector", C::B(effector(dy("spray_density_dyn")))), ("BrushSprayBias", i((n("spray_dev") - 50.0) * 2.0)), ("BrushRotationInSpray", C::I(spray_dir)),
        ("BrushUseWaterColor", C::I(on("mix_on"))), ("BrushWaterColor", C::I(b.pick(CSP, "mix_mode") as i64)), ("BrushMixColor", i(n("paint_amount"))), ("BrushMixAlpha", i(n("paint_density"))), ("BrushMixColorExtension", i(n("color_stretch"))),
        ("BrushUseWaterEdge", C::I(on("wc_on"))), ("BrushWaterEdgeRadius", C::R((n("wc_range") / 50.0 * 8.5).clamp(0.1, 8.5))), ("BrushWaterEdgeAlphaPower", i(n("wc_opacity"))), ("BrushWaterEdgeValuePower", i(n("wc_dark"))), ("BrushWaterEdgeBlur", C::R(n("wc_blur"))), ("BrushWaterEdgeAfterDrag", C::I(on("wc_release"))),
        ("FlickerReduction", i(n("stabilize"))), ("FlickerReductionBySpeed", C::I(on("csp_speed_adj"))), ("BrushUseRevision", C::I((n("csp_post") > 0.0) as i64)), ("BrushRevision", i(n("csp_post"))), ("BrushUseVectorMagnet", C::I(on("csp_vector_snap"))),
        ("BrushChangePatternColor", C::I((n("hue_jit") + n("sat_jit") + n("bri_jit") > 0.0 && b.on(CSP, "color_per_tip")) as i64)), ("BrushHueChange", i(n("hue_jit") * 1.8)), ("BrushSaturationChange", i(n("sat_jit"))), ("BrushValueChange", i(n("bri_jit"))),
        ("BrushChangeStrokeColor", C::I((n("hue_jit") + n("sat_jit") + n("bri_jit") > 0.0 && !b.on(CSP, "color_per_tip")) as i64)), ("BrushStrokeHueChange", i(n("hue_jit") * 1.8)), ("BrushStrokeSaturationChange", i(n("sat_jit"))), ("BrushStrokeValueChange", i(n("bri_jit"))),
    ];
    if n("taper_start") > 0.0 || n("taper_end") > 0.0 {
        let mode = b.pick(CSP, "taper_mode") as i64;
        let mut targets = vec![]; if b.on(CSP, "taper_size") { targets.push([1001u32.to_be_bytes(), 1u32.to_be_bytes(), 0u32.to_be_bytes()].concat()); }
        v.extend([("BrushUseIn", C::I(1)), ("BrushInOutType", C::I(mode)), ("BrushInLength", C::R(n("taper_start"))), ("BrushOutLength", C::R(n("taper_end"))), ("BrushInRatio", i(n("taper_start"))), ("BrushOutRatio", i(n("taper_end"))), ("BrushInOutBySpeed", C::I(on("taper_speed"))), ("BrushInOutTarget", C::B(records(12, &targets)))]);
    }
    v
}

fn uuid_bytes() -> Vec<u8> { super::model::new_uuid().replace('-', "").as_bytes().chunks(2).map(|h| u8::from_str_radix(std::str::from_utf8(h).unwrap_or("0"), 16).unwrap_or(0)).collect() }

/// One brush as `.sut` bytes (written through a temporary file: SQLite needs one).
pub fn write(b: &Brush) -> Result<Vec<u8>, String> {
    let tmp = std::env::temp_dir().join(format!("kiln-sut-{}.sut", super::model::new_uuid())); let _ = std::fs::remove_file(&tmp);
    let r = (|| -> rusqlite::Result<()> {
        let c = Connection::open(&tmp)?; let cols = variant(b);
        let mut sql = String::from("CREATE TABLE Manager(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, ToolType INTEGER DEFAULT NULL, Version INTEGER DEFAULT NULL, RootUuid BLOB DEFAULT NULL, CurrentNodeUuid BLOB DEFAULT NULL, MaxVariantID INTEGER DEFAULT NULL, CommonVariantID INTEGER DEFAULT NULL, ObjectNodeUuid BLOB DEFAULT NULL, SavedCount INTEGER DEFAULT NULL, PressureGraph NULL DEFAULT NULL, PressureGraphInitialized INTEGER DEFAULT NULL, UsePressureFile INTEGER DEFAULT NULL);
CREATE TABLE Node(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, NodeUuid BLOB DEFAULT NULL, NodeName TEXT DEFAULT NULL, NodeShortCutKey INTEGER DEFAULT NULL, NodeIcon INTEGER DEFAULT NULL, NodeIconColor INTEGER DEFAULT NULL, NodeHidden INTEGER DEFAULT NULL, NodeInstalledState INTEGER DEFAULT NULL, NodeInstalledVersion INTEGER DEFAULT NULL, NodeLock INTEGER DEFAULT NULL, NodeInputOp INTEGER DEFAULT NULL, NodeOutputOp INTEGER DEFAULT NULL, NodeRangeOp INTEGER DEFAULT NULL, NodeNextUuid BLOB DEFAULT NULL, NodeFirstChildUuid BLOB DEFAULT NULL, NodeSelectedUuid BLOB DEFAULT NULL, NodeVariantID INTEGER DEFAULT NULL, NodeInitVariantID INTEGER DEFAULT NULL, NodeCustomIcon NULL DEFAULT NULL, NodeHideByGrade INTEGER DEFAULT NULL, NodeDefaultIdentifier INTEGER DEFAULT NULL);
CREATE TABLE MaterialFile(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, InstallFolder INTEGER DEFAULT NULL, OriginalPath TEXT DEFAULT NULL, OldMaterial INTEGER DEFAULT NULL, FileData BLOB DEFAULT NULL, CatalogPath TEXT DEFAULT NULL, MaterialUuid TEXT DEFAULT NULL);
CREATE TABLE Variant(_PW_ID INTEGER PRIMARY KEY AUTOINCREMENT, VariantID INTEGER DEFAULT NULL");
        for (k, v) in &cols { sql += &format!(", {k} {} DEFAULT NULL", match v { C::I(_) => "INTEGER", C::R(_) => "REAL", C::B(_) => "BLOB" }); }
        sql += ");"; c.execute_batch(&sql)?;
        let node = uuid_bytes(); let none = vec![0u8];
        c.execute("INSERT INTO Manager(ToolType, Version, RootUuid, CurrentNodeUuid, MaxVariantID, CommonVariantID, ObjectNodeUuid, SavedCount, PressureGraphInitialized, UsePressureFile) VALUES (0, 126, ?1, ?2, 1, 0, ?3, 1, 0, 0)", rusqlite::params![node, none, node])?;
        c.execute("INSERT INTO Node(NodeUuid, NodeName, NodeShortCutKey, NodeIcon, NodeIconColor, NodeHidden, NodeInstalledState, NodeInstalledVersion, NodeLock, NodeInputOp, NodeOutputOp, NodeRangeOp, NodeNextUuid, NodeFirstChildUuid, NodeSelectedUuid, NodeVariantID, NodeInitVariantID, NodeHideByGrade, NodeDefaultIdentifier) VALUES (?1, ?2, 0, 128, 0, 0, 0, 0, 0, 1, 10, 0, ?3, ?3, ?3, 1, 1, 0, 0)",
            rusqlite::params![node, b.name, none])?;
        let names: Vec<&str> = cols.iter().map(|(k, _)| *k).collect(); let q = format!("INSERT INTO Variant(VariantID, {}) VALUES (1{})", names.join(", "), ", ?".repeat(names.len()));
        let vals: Vec<rusqlite::types::Value> = cols.into_iter().map(|(_, v)| match v { C::I(i) => rusqlite::types::Value::Integer(i), C::R(r) => rusqlite::types::Value::Real(r), C::B(b) => rusqlite::types::Value::Blob(b) }).collect();
        c.execute(&q, params_from_iter(vals))?; Ok(())
    })();
    let out = r.map_err(|e| e.to_string()).and_then(|_| std::fs::read(&tmp).map_err(|e| e.to_string())); let _ = std::fs::remove_file(&tmp); out
}

/// Notes for the user when the brush uses pictures Clip Studio can't take inside a .sut.
pub fn picture_note(b: &Brush) -> Option<String> {
    let tip = b.vals.pick("tip_kind") != 1; let grain = b.on(CSP, "grain_on"); let dual = b.on(CSP, "dual_on");
    if !tip && !grain && !dual { return None; }
    Some(format!("Clip Studio stores brush pictures in its own encrypted material format, so this .sut uses a round tip with all the other settings.\nTo get the picture back in Clip Studio:\n1. Open the PNG next to this file ({}).\n2. Edit > Register Material > Image, tick \"Use for brush tip shape\"{}.\n3. In the sub tool's Brush tip, choose Material and pick it.\n",
        [tip.then_some("tip"), grain.then_some("grain (paper texture)"), dual.then_some("dual tip")].into_iter().flatten().collect::<Vec<_>>().join(", "), if grain { " (for the grain: \"Use for paper texture\")" } else { "" }))
}

#[cfg(test)]
mod tests {
    #[test] fn writes_a_sqlite_sub_tool() {
        let b = super::super::model::preset("Inking pen"); let bytes = super::write(&b).unwrap(); assert!(bytes.starts_with(b"SQLite format 3\0"));
        let p = std::env::temp_dir().join("kiln-sut-test.sut"); std::fs::write(&p, &bytes).unwrap(); let c = rusqlite::Connection::open(&p).unwrap();
        let (size, show): (f64, Vec<u8>) = c.query_row("SELECT BrushSize, VariantShowParam FROM Variant", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap(); assert_eq!(size, 10.0); assert_eq!(&show[..4], &12u32.to_be_bytes());
        let eff: Vec<u8> = c.query_row("SELECT BrushSizeEffector FROM Variant", [], |r| r.get(0)).unwrap(); assert_eq!(u32::from_be_bytes(eff[8..12].try_into().unwrap()), 0x10); let _ = std::fs::remove_file(p);
    }
}
