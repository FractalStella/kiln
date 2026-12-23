//! The picture file types Paint exports (PNG, JPEG, WebP, TIFF, layered PSD) and the layered PSD it opens. The
//! encoders are `imgfmt` and `formats::psd`; the PSD reader is `formats::import::psd`. Here are only the choices of
//! type and the change between Paint's layer stack and the files' layer trees.
use super::buf::PixBuf;
use super::layers::{self, Layer, Stack};
use crate::formats::psd::Node;
use crate::gfx::rig2d::model::{Blend, ImpDoc, ImpNode, Mask};
use crate::gfx::sprite_sheet::{Frames, upscale};
use crate::modules::PictureTags;
use crate::util::colour_space::Space;

/// The colour profile and depth of an exported file (QA-0209). Paint works in sRGB, 8 bits per channel; Display P3,
/// Adobe RGB and Rec. 2020 are conversions on the way out.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ExportColour {
    pub space: Space,
    pub deep: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExportFmt {
    Png,
    Jpeg,
    Webp,
    Tiff,
    Psd,
    /// Every frame of an animated canvas.
    Gif,
    /// Every frame side by side as a PNG, with a JSON file beside it.
    Sheet,
}
impl ExportFmt {
    pub const ALL: [ExportFmt; 7] =
        [ExportFmt::Png, ExportFmt::Jpeg, ExportFmt::Webp, ExportFmt::Tiff, ExportFmt::Psd, ExportFmt::Gif, ExportFmt::Sheet];
    pub fn ext(self) -> &'static str {
        match self {
            ExportFmt::Png | ExportFmt::Sheet => "png",
            ExportFmt::Jpeg => "jpg",
            ExportFmt::Webp => "webp",
            ExportFmt::Tiff => "tif",
            ExportFmt::Psd => "psd",
            ExportFmt::Gif => "gif",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            ExportFmt::Png => "PNG",
            ExportFmt::Jpeg => "JPEG",
            ExportFmt::Webp => "WebP",
            ExportFmt::Tiff => "TIFF",
            ExportFmt::Psd => "PSD",
            ExportFmt::Gif => "GIF",
            ExportFmt::Sheet => "Sprite sheet",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            ExportFmt::Png => "paint",
            // QA-0266: "camera" drew a video camera, which made no sense on a still picture. "paint" is the picture icon PNG uses.
            ExportFmt::Jpeg => "paint",
            ExportFmt::Webp => "world",
            ExportFmt::Tiff => "grid",
            ExportFmt::Psd => "layers",
            ExportFmt::Gif => "animate",
            ExportFmt::Sheet => "grid",
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            ExportFmt::Png => "PNG: lossless, keeps transparency, one flat picture",
            ExportFmt::Jpeg => "JPEG: small photo-like file, no transparency (shown over white), quality set below",
            ExportFmt::Webp => "WebP: lossless, keeps transparency, small web file",
            ExportFmt::Tiff => "TIFF: lossless print file, keeps transparency",
            ExportFmt::Psd => "Layered PSD: every layer and folder with its opacity, visibility and blend mode",
            ExportFmt::Gif => "GIF: the animation, looping, at most 256 colours",
            ExportFmt::Sheet => "Sprite sheet: every frame side by side as a PNG, and a .frames.json file with their places and times",
        }
    }
    /// GIF and the sprite sheet hold the frames of an animated canvas; the others hold the frame that shows.
    pub fn has_frames(self) -> bool {
        matches!(self, ExportFmt::Gif | ExportFmt::Sheet)
    }
    /// JPEG is the one type with a quality to choose.
    pub fn has_quality(self) -> bool {
        self == ExportFmt::Jpeg
    }
    /// Every flat type can be converted to another colour profile; PSD and GIF keep Paint's sRGB.
    pub fn has_profile(self) -> bool {
        !matches!(self, ExportFmt::Psd | ExportFmt::Gif)
    }
    /// Every flat type can be saved bigger; a PSD's layers stay the canvas's size.
    pub fn has_times(self) -> bool {
        self != ExportFmt::Psd
    }
    /// PNG and TIFF can hold 16 bits per channel.
    pub fn has_deep(self) -> bool {
        matches!(self, ExportFmt::Png | ExportFmt::Tiff | ExportFmt::Sheet)
    }
    /// What an export takes from the canvas, on the UI thread: `ExportJob::encode` can then run on a worker (B8).
    /// `flat` is the picture as every shown layer makes it (`Stack::flat`).
    pub fn prepare(self, stack: &Stack, live: &PixBuf, flat: Vec<u8>, tags: PictureTags, quality: u8, colour: ExportColour) -> ExportJob {
        let nodes = (self == ExportFmt::Psd).then(|| psd_nodes(stack, live));
        let mut frames = if self.has_frames() { stack.animation(live) } else { None };
        let (mut w, mut flat) = (live.w as u32, flat);
        if self == ExportFmt::Sheet
            && let Some(f) = &mut frames
        {
            (w, flat) = (f.strip_w(), f.strip());
            f.pictures.clear();
        }
        ExportJob { fmt: self, w, h: live.h as u32, flat, nodes, frames, tags, quality, colour, times: 1 }
    }
}

/// A picture ready to encode, with nothing borrowed from the canvas.
pub struct ExportJob {
    fmt: ExportFmt,
    w: u32,
    h: u32,
    flat: Vec<u8>,
    nodes: Option<Vec<Node>>,
    /// The frames of a GIF; of a sprite sheet only their places and times, as the sheet itself is `flat`.
    frames: Option<Frames>,
    tags: PictureTags,
    quality: u8,
    colour: ExportColour,
    times: u32,
}

impl ExportJob {
    /// The file made `times` bigger with every pixel a hard square, for pixel art. PSD keeps the canvas's size.
    pub fn enlarged(mut self, times: u32) -> ExportJob {
        self.times = if self.fmt.has_times() { times.max(1) } else { 1 };
        self
    }
    /// The JSON file that goes beside a sprite sheet: where each frame is and how long it shows.
    pub fn beside(&self) -> Option<String> {
        if self.fmt == ExportFmt::Sheet { Some(self.frames.as_ref()?.json(self.times)) } else { None }
    }
    /// The picture in this format, with the colours converted to another profile and, for PNG and TIFF, 16 bits per
    /// channel (QA-0209). Linear data is never converted. The print resolution goes in wherever the format holds one.
    pub fn encode(self) -> anyhow::Result<Vec<u8>> {
        let ExportJob { fmt, w, h, flat, nodes, frames, tags, quality, colour, times } = self;
        if fmt == ExportFmt::Gif {
            return frames.ok_or_else(|| anyhow::anyhow!("this canvas has no frames"))?.gif(times);
        }
        let (w, h, flat) = if times > 1 { (w * times, h * times, upscale(&flat, w, h, times)) } else { (w, h, flat) };
        let space = if fmt.has_profile() && !tags.linear { colour.space } else { Space::Srgb };
        let deep = fmt.has_deep() && colour.deep;
        match fmt {
            ExportFmt::Png | ExportFmt::Gif | ExportFmt::Sheet => crate::imgfmt::png_in(w, h, &flat, tags, space, deep),
            ExportFmt::Jpeg => crate::imgfmt::jpeg(w, h, &flat, quality, tags.dpi, space),
            ExportFmt::Webp => crate::imgfmt::webp(w, h, &flat, space),
            ExportFmt::Tiff => crate::imgfmt::tiff(w, h, &flat, space, deep, tags.dpi),
            ExportFmt::Psd => {
                // Colours carry Paint's sRGB profile; linear data carries none, so no program colour-manages it.
                let mut res = vec![crate::psd::resolution_resource(tags.dpi)];
                if !tags.linear {
                    res.push(crate::psd::icc_resource(Space::Srgb.profile().to_icc()));
                }
                Ok(crate::psd::write_with(w, h, &nodes.unwrap_or_default(), Some(&flat), &res))
            }
        }
    }
}

/// Paint's blend mode number for a file's blend mode. PinLight and HardMix have no Paint mode and show as Normal.
pub fn mode_of(b: Blend) -> u8 {
    match b {
        Blend::Multiply => 1,
        Blend::Screen => 2,
        Blend::Overlay => 3,
        Blend::LinearDodge => 4,
        Blend::Darken => 5,
        Blend::Lighten => 6,
        Blend::ColorDodge => 7,
        Blend::ColorBurn => 8,
        Blend::LinearBurn => 9,
        Blend::SoftLight => 10,
        Blend::HardLight => 11,
        Blend::VividLight => 12,
        Blend::LinearLight => 13,
        Blend::Difference => 14,
        Blend::Exclusion => 15,
        Blend::Subtract => 16,
        Blend::Divide => 17,
        Blend::Hue => 18,
        Blend::Saturation => 19,
        Blend::Color => 20,
        Blend::Luminosity => 21,
        Blend::DarkerColor => 22,
        Blend::LighterColor => 23,
        Blend::Dissolve => 24,
        _ => 0,
    }
}
/// The file blend mode for a Paint mode number.
pub fn blend_of(mode: u8) -> Blend {
    match mode {
        1 => Blend::Multiply,
        2 => Blend::Screen,
        3 => Blend::Overlay,
        4 => Blend::LinearDodge,
        5 => Blend::Darken,
        6 => Blend::Lighten,
        7 => Blend::ColorDodge,
        8 => Blend::ColorBurn,
        9 => Blend::LinearBurn,
        10 => Blend::SoftLight,
        11 => Blend::HardLight,
        12 => Blend::VividLight,
        13 => Blend::LinearLight,
        14 => Blend::Difference,
        15 => Blend::Exclusion,
        16 => Blend::Subtract,
        17 => Blend::Divide,
        18 => Blend::Hue,
        19 => Blend::Saturation,
        20 => Blend::Color,
        21 => Blend::Luminosity,
        22 => Blend::DarkerColor,
        23 => Blend::LighterColor,
        24 => Blend::Dissolve,
        _ => Blend::Normal,
    }
}

/// Layer `k`'s mask as a PSD mask record over the whole canvas; a mask that is switched off goes out disabled.
fn mask_plane(stack: &Stack, k: usize, live: &PixBuf) -> Option<crate::psd::MaskPlane> {
    let a = stack.mask_px(k, live)?.px.chunks_exact(4).map(layers::mask_value).collect();
    Some(crate::psd::MaskPlane { x: 0, y: 0, w: live.w as u32, h: live.h as u32, a, init: 0, disabled: !stack.list[k].mask_on })
}

/// `b` as a plain PSD layer cut to the part that has paint (one clear pixel when it has none).
fn picture_layer(name: String, b: &PixBuf) -> Node {
    let r = b.drawn_area().unwrap_or(super::buf::Rect::new(0, 0, 1, 1));
    let mut rgba = Vec::with_capacity((r.w * r.h * 4) as usize);
    for y in r.y..r.y + r.h {
        let row = ((y * b.w + r.x) * 4) as usize;
        rgba.extend_from_slice(&b.px[row..row + (r.w * 4) as usize]);
    }
    Node::Layer {
        name,
        x: r.x,
        y: r.y,
        w: r.w as u32,
        h: r.h as u32,
        rgba,
        opacity: 1.0,
        hidden: false,
        blend: blend_of(0),
        clipped: false,
        mask: None,
    }
}

/// The stack as a PSD tree, top first: every layer cut to the part that has paint, a folder as a group.
pub fn psd_nodes(stack: &Stack, live: &PixBuf) -> Vec<Node> {
    fn level(stack: &Stack, live: &PixBuf, fx: &[Option<std::sync::Arc<Vec<u8>>>], parent: u32) -> Vec<Node> {
        let mut out = vec![];
        for (k, l) in stack.list.iter().enumerate() {
            // A ruler layer has no pixels and PSD has no rulers: it stays in Paint.
            if l.parent != parent || l.rulers.is_some() {
                continue;
            }
            if l.folder {
                // Of the frames only the one that shows is on; the folders inside a frame keep their own switch.
                let hidden = !l.shown || l.parent == 0 && stack.other_frame(k);
                let children = level(stack, live, fx, l.uid);
                let Some(f) = fx.get(k).and_then(|f| f.as_ref()) else {
                    out.push(Node::Group {
                        name: l.name.clone(),
                        children,
                        open: l.open,
                        hidden,
                        opacity: l.opacity,
                        blend: (!l.passes_through()).then(|| blend_of(l.mode)),
                        mask: mask_plane(stack, k, live),
                    });
                    continue;
                };
                // A folder with effects (QA-0262) goes out as a group holding its effects as a picture layer under an
                // inner group of its contents, which carries the mask: in Paint the mask cuts the contents, not the
                // effects, and the contents mix on their own before they go over the effects.
                let inner = Node::Group {
                    name: l.name.clone(),
                    children,
                    open: l.open,
                    hidden: false,
                    opacity: 1.0,
                    blend: Some(blend_of(0)),
                    mask: mask_plane(stack, k, live),
                };
                let effects = picture_layer(format!("{} (effects)", l.name), &PixBuf::new(live.w, live.h, f.to_vec()));
                out.push(Node::Group {
                    name: l.name.clone(),
                    children: vec![inner, effects],
                    open: l.open,
                    hidden,
                    opacity: l.opacity,
                    blend: Some(blend_of(l.mode)),
                    mask: None,
                });
                continue;
            }
            // With effects (outline, shadow, glow) the layer goes out as Paint draws it before its opacity and mode:
            // masked and tinted, the effects under it, one layer. A layer of its own under it would take the opacity
            // and mode a second time and, under a clipped layer, break the clipping. The mask is in the pixels then,
            // since in Paint it does not cut the effects.
            let pixels = stack.pixels(k, live);
            let baked = fx.get(k).and_then(|f| f.as_ref()).map(|f| {
                let mask = stack.mask_values(k, live);
                let px = (0..(live.w * live.h) as usize)
                    .flat_map(|i| {
                        let j = i * 4;
                        let mut top = [pixels.px[j], pixels.px[j + 1], pixels.px[j + 2], pixels.px[j + 3]];
                        if let Some(m) = &mask {
                            top[3] = (top[3] as u32 * m[i] as u32 / 255) as u8;
                        }
                        if l.tint_on {
                            top = layers::tinted(top, l.tint);
                        }
                        layers::mix([f[j], f[j + 1], f[j + 2], f[j + 3]], top, 1.0, 0, stack.blend)
                    })
                    .collect();
                PixBuf::new(live.w, live.h, px)
            });
            let b = baked.as_ref().unwrap_or(pixels);
            let tint = l.tint_on && baked.is_none();
            let mask = if baked.is_some() { None } else { mask_plane(stack, k, live) };
            let Some(r) = b.drawn_area() else {
                // One clear pixel, not 0 x 0: readers (Kiln's own included) drop a layer with no pixel data.
                out.push(Node::Layer {
                    name: l.name.clone(),
                    x: 0,
                    y: 0,
                    w: 1,
                    h: 1,
                    rgba: vec![0; 4],
                    opacity: l.opacity,
                    hidden: !l.shown,
                    blend: blend_of(l.mode),
                    clipped: l.clipped,
                    mask,
                });
                continue;
            };
            let mut rgba = Vec::with_capacity((r.w * r.h * 4) as usize);
            for y in r.y..r.y + r.h {
                let row = ((y * b.w + r.x) * 4) as usize;
                for px in b.px[row..row + (r.w * 4) as usize].chunks_exact(4) {
                    let px = [px[0], px[1], px[2], px[3]];
                    rgba.extend_from_slice(&if tint { layers::tinted(px, l.tint) } else { px });
                }
            }
            out.push(Node::Layer {
                name: l.name.clone(),
                x: r.x,
                y: r.y,
                w: r.w as u32,
                h: r.h as u32,
                rgba,
                opacity: l.opacity,
                hidden: !l.shown,
                blend: blend_of(l.mode),
                clipped: l.clipped,
                mask,
            });
        }
        out.reverse();
        out
    }
    level(stack, live, &stack.fx_images(live), 0)
}

/// How much of the layer's alpha its masks keep at layer pixel (x, y), 0 to 255. Outside a mask's box the mask's
/// own fill value counts.
fn mask_keep(masks: &[std::sync::Arc<Mask>], lx: i32, ly: i32, x: i32, y: i32) -> u32 {
    let mut keep = 255u32;
    for m in masks {
        let (mx, my) = (x + lx - m.x, y + ly - m.y);
        let v = if mx >= 0 && my >= 0 && (mx as u32) < m.w && (my as u32) < m.h {
            m.a.get(my as usize * m.w as usize + mx as usize).copied().unwrap_or(m.init)
        } else {
            m.init
        };
        keep = keep * v as u32 / 255;
    }
    keep
}

/// A canvas-size buffer with a file layer placed at its (x, y) and its masks baked into the alpha.
fn placed(w: i32, h: i32, x: i32, y: i32, lw: u32, lh: u32, rgba: &[u8], masks: &[std::sync::Arc<Mask>]) -> Vec<u8> {
    let mut px = vec![0u8; (w * h * 4) as usize];
    if rgba.len() < (lw as usize * lh as usize * 4) {
        return px;
    }
    for sy in 0..lh as i32 {
        let cy = y + sy;
        if cy < 0 || cy >= h {
            continue;
        }
        for sx in 0..lw as i32 {
            let cx = x + sx;
            if cx < 0 || cx >= w {
                continue;
            }
            let s = (sy as usize * lw as usize + sx as usize) * 4;
            let d = (cy as usize * w as usize + cx as usize) * 4;
            px[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
            if !masks.is_empty() {
                px[d + 3] = (px[d + 3] as u32 * mask_keep(masks, x, y, sx, sy) / 255) as u8;
            }
        }
    }
    px
}

/// The layers of an opened layered file as a Paint stack (and its current layer's pixels): groups become folders,
/// masks are baked into the layers, a layer clipped to the one below keeps its clipping. The top layer is current.
pub fn stack_from(doc: &ImpDoc) -> Option<(Stack, PixBuf)> {
    fn walk(nodes: &[ImpNode], parent: u32, uid: &mut u32, w: i32, h: i32, out: &mut Vec<Layer>) {
        for n in nodes {
            match n {
                ImpNode::Group { name, opacity, hidden, blend, children, isolated } => {
                    *uid += 1;
                    let mut f = Layer::plain(*uid, name.clone());
                    f.folder = true;
                    f.parent = parent;
                    f.shown = !*hidden;
                    f.opacity = *opacity;
                    f.mode = mode_of(*blend);
                    f.isolated = *isolated;
                    f.buf = Some(PixBuf::new(w, h, vec![0u8; (w * h * 4) as usize]));
                    let id = f.uid;
                    let before = out.len();
                    walk(children, id, uid, w, h, out);
                    if out.len() > before {
                        out.push(f);
                    }
                }
                ImpNode::Layer { name, opacity, hidden, blend, x, y, w: lw, h: lh, rgba, masks, clip_base } => {
                    *uid += 1;
                    let mut l = Layer::plain(*uid, name.clone());
                    l.parent = parent;
                    l.shown = !*hidden;
                    l.opacity = *opacity;
                    l.mode = mode_of(*blend);
                    l.clipped = clip_base.is_some();
                    l.buf = Some(PixBuf::new(w, h, placed(w, h, *x, *y, *lw, *lh, rgba, masks)));
                    out.push(l);
                }
            }
        }
    }
    // Each layer is a full canvas: a side past MAX_SIDE would not fit a texture, and w * h * 4 would overflow i32.
    let max = super::new_texture::MAX_SIDE as u32;
    if doc.width == 0 || doc.height == 0 || doc.width > max || doc.height > max {
        return None;
    }
    let (w, h) = (doc.width as i32, doc.height as i32);
    let mut list = vec![];
    walk(&doc.nodes, 0, &mut 0, w, h, &mut list);
    let active = list.iter().rposition(|l| !l.folder)?;
    Stack::assembled(list, active)
}

/// The file types Paint opens as layers.
pub const LAYERED: [&str; 2] = ["psd", "psb"];
pub fn is_layered(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| LAYERED.iter().any(|l| l.eq_ignore_ascii_case(e)))
}
/// A layered file as a stack, or the reason it cannot open: unreadable, too big, or no paint. The size is checked
/// before any layer is laid out at canvas size.
pub fn open_layered(p: &std::path::Path) -> Result<(Stack, PixBuf), String> {
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("The file");
    let doc = crate::import::open(p, &crate::gfx::rig2d::model::ImportOpts::default()).map_err(|_| format!("Could not read {name}"))?;
    let max = super::new_texture::MAX_SIDE;
    if doc.width > max as u32 || doc.height > max as u32 {
        return Err(format!("{name} is {} x {} px: Paint opens layered files up to {max} px a side", doc.width, doc.height));
    }
    stack_from(&doc).ok_or_else(|| format!("{name} has no paint layers to open"))
}
/// A picture file as flat RGBA in sRGB: a layered file is its layers composed. The fourth value names the colour
/// profile the picture was converted from, if it had one other than sRGB (`imgfmt::decode_rgba_managed`).
pub fn decode_any(p: &std::path::Path) -> Option<(u32, u32, Vec<u8>, Option<String>)> {
    if is_layered(p) {
        let (stack, live) = open_layered(p).ok()?;
        return Some((live.w as u32, live.h as u32, stack.flat(&live), None));
    }
    std::fs::read(p).ok().and_then(|b| crate::imgfmt::decode_rgba_managed(&b))
}
/// The status line after a picture came in converted from another profile.
pub fn converted_note(from: &str) -> String {
    format!("Converted from {from} to sRGB")
}

#[cfg(test)]
#[path = "../../../../../tests/unit/modules/paint/tabs/paint/file_formats/tests.rs"]
mod tests;
