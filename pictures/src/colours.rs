//! Colour profiles. A photo from a phone or a camera can say that its numbers mean other colours than usual ("Display
//! P3", "Adobe RGB"). Shown as they are, they look pale.

use image::{DynamicImage, ImageBuffer};
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};

/// Converts a picture from the colours of its profile (the ICC data in its file) to normal screen colours (sRGB). A
/// picture stays as it is when its profile is damaged, is not for red, green and blue, or already gives screen colours.
pub fn to_screen(picture: DynamicImage, profile: &[u8]) -> DynamicImage {
    let from = ColorProfile::new_from_slice(profile).ok().filter(|from| from.color_space == DataColorSpace::Rgb);
    let Some(from) = from.filter(|from| !shows_the_same(from)) else { return picture };
    convert(&picture, &from).unwrap_or(picture)
}

/// Tells whether a profile gives the same colours as sRGB, give or take one step: many files carry sRGB itself, and
/// converting those would only add rounding.
fn shows_the_same(from: &ColorProfile) -> bool {
    // Nine steps of each channel, in every mix.
    let step = |i: u32| (i % 9 * 32).min(255) as u8;
    let colours: Vec<u8> = (0..9 * 9 * 9).flat_map(|i| [step(i), step(i / 9), step(i / 81)]).collect();
    let mut shown = vec![0; colours.len()];
    let screen = ColorProfile::new_srgb();
    let transform = from.create_transform_8bit(Layout::Rgb, &screen, Layout::Rgb, TransformOptions::default());
    transform.is_ok_and(|t| t.transform(&colours, &mut shown).is_ok()) && colours.iter().zip(&shown).all(|(a, b)| a.abs_diff(*b) <= 1)
}

/// Converts every pixel to sRGB and leaves the opacity. None for a picture without colours, or with decimal numbers.
fn convert(picture: &DynamicImage, from: &ColorProfile) -> Option<DynamicImage> {
    let screen = ColorProfile::new_srgb();
    let options = TransformOptions::default();
    let (w, h) = (picture.width(), picture.height());
    match picture {
        DynamicImage::ImageRgb8(pixels) => {
            let mut out = vec![0; pixels.len()];
            from.create_transform_8bit(Layout::Rgb, &screen, Layout::Rgb, options).ok()?.transform(pixels, &mut out).ok()?;
            ImageBuffer::from_raw(w, h, out).map(DynamicImage::ImageRgb8)
        }
        DynamicImage::ImageRgba8(pixels) => {
            let mut out = vec![0; pixels.len()];
            from.create_transform_8bit(Layout::Rgba, &screen, Layout::Rgba, options).ok()?.transform(pixels, &mut out).ok()?;
            ImageBuffer::from_raw(w, h, out).map(DynamicImage::ImageRgba8)
        }
        DynamicImage::ImageRgb16(pixels) => {
            let mut out = vec![0; pixels.len()];
            from.create_transform_16bit(Layout::Rgb, &screen, Layout::Rgb, options).ok()?.transform(pixels, &mut out).ok()?;
            ImageBuffer::from_raw(w, h, out).map(DynamicImage::ImageRgb16)
        }
        DynamicImage::ImageRgba16(pixels) => {
            let mut out = vec![0; pixels.len()];
            from.create_transform_16bit(Layout::Rgba, &screen, Layout::Rgba, options).ok()?.transform(pixels, &mut out).ok()?;
            ImageBuffer::from_raw(w, h, out).map(DynamicImage::ImageRgba16)
        }
        _ => None,
    }
}
