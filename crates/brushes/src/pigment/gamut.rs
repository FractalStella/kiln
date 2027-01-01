//! Gamut mapping, ported from spectral.js (MIT): a mix that leaves sRGB loses chroma at constant OKLab lightness
//! until it fits, instead of each channel being clamped (which shifts the brightness and the hue).

/// A colour, or a row of a table.
type V = [f32; 3];

/// The ways between the spaces: linear sRGB, CIE XYZ, LMS and OKLab.
const RGB_XYZ: [V; 3] =
    [[0.412_390_8, 0.357_584_34, 0.180_480_8], [0.212_639, 0.715_168_7, 0.072_192_32], [0.019_330_82, 0.119_194_78, 0.950_532_15]];
const XYZ_RGB: [V; 3] =
    [[3.240_97, -1.537_383_2, -0.498_610_76], [-0.969_243_65, 1.875_967_5, 0.041_555_06], [0.055_630_08, -0.203_976_96, 1.056_971_5]];
const XYZ_LMS: [V; 3] =
    [[0.819_022_4, 0.361_906_26, -0.128_873_78], [0.032_983_654, 0.929_286_86, 0.036_144_666], [0.048_177_19, 0.264_239_53, 0.633_547_83]];
const LMS_XYZ: [V; 3] =
    [[1.226_88, -0.557_814_97, 0.281_391_05], [-0.040_575_745, 1.112_286_8, -0.071_711_06], [-0.076_372_94, -0.421_493_33, 1.586_924]];
const LMS_LAB: [V; 3] =
    [[0.210_454_27, 0.793_617_8, -0.004_072_043], [1.977_998_5, -2.428_592_3, 0.450_593_7], [0.025_904_04, 0.782_771_7, -0.808_675_75]];
const LAB_LMS: [V; 3] = [[1.0, 0.396_337_78, 0.215_803_76], [1.0, -0.105_561_346, -0.063_854_17], [1.0, -0.089_484_18, -1.291_485_5]];

/// Colours closer than this in OKLab (the just noticeable difference) are simply clamped.
const JND: f32 = 0.03;
/// The chroma search stops when its bracket is this narrow.
const SEARCH_EPS: f32 = 0.0001;

/// A table times a colour.
fn mul(m: &[V; 3], v: V) -> V {
    std::array::from_fn(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}
/// Whether a screen can show this linear colour.
fn in_gamut(l: V) -> bool {
    l.iter().all(|v| (0.0..=1.0).contains(v))
}
/// Linear sRGB as OKLab.
fn lab_of(lin: V) -> V {
    let lms = mul(&XYZ_LMS, mul(&RGB_XYZ, lin)).map(f32::cbrt);
    mul(&LMS_LAB, lms)
}
/// OKLab as linear sRGB.
fn lin_of(lab: V) -> V {
    let lms = mul(&LAB_LMS, lab).map(|v| v * v * v);
    mul(&XYZ_RGB, mul(&LMS_XYZ, lms))
}
/// How far apart two OKLab colours are.
fn delta(a: V, b: V) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}
/// The nearest colour with each channel from 0 to 1.
fn clamp01(l: V) -> V {
    l.map(|v| v.clamp(0.0, 1.0))
}

/// The linear sRGB colour `lin` brought into the gamut by reducing its chroma at constant lightness and hue.
pub fn map(lin: V) -> V {
    if in_gamut(lin) {
        return lin;
    }
    let lab = lab_of(lin);
    let (l, a, b) = (lab[0], lab[1], lab[2]);
    if l >= 1.0 {
        return [1.0; 3];
    }
    if l <= 0.0 {
        return [0.0; 3];
    }
    let hue = b.atan2(a);
    let mut clipped = lab_of(clamp01(lin));
    if delta(clipped, lab) < JND {
        return clamp01(lin_of(clipped));
    }
    let (mut min, mut max) = (0.0f32, (a * a + b * b).sqrt());
    let mut min_in = true;
    while max - min > SEARCH_EPS {
        let chroma = (min + max) / 2.0;
        let cand = [l, chroma * hue.cos(), chroma * hue.sin()];
        let cur = lin_of(cand);
        if min_in && in_gamut(cur) {
            min = chroma;
        } else {
            clipped = lab_of(clamp01(cur));
            let e = delta(clipped, cand);
            if e < JND {
                if JND - e < SEARCH_EPS {
                    break;
                }
                min_in = false;
                min = chroma;
            } else {
                max = chroma;
            }
        }
    }
    clamp01(lin_of(clipped))
}
