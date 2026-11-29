//! Picture Format, the contextual tab of a selected floating picture: corrections, colour,
//! transparency, background removal and reset (Adjust), picture styles, border and shadow
//! (Picture Styles), alt text (Accessibility), crop and size (Size).
//!
//! Every pixel adjustment is recomputed from the picture as inserted ([`PictureFormat::original`])
//! and baked into [`Image::data`] as a PNG, so the grid, printing and saving draw the bytes as they
//! are; the border and the shadow are drawn around the picture and saved as DrawingML.

use std::sync::Arc;

use deskwerk_sheets_model::{Color, Image, PictureBorder, PictureFormat, PictureRecolor};
use image::RgbaImage;
use serde_json::{Value as Json, json};

use super::{CommandSpec, EngineError, PROTECTED, Result, Session, bad, bool_param, cmd, edit, f64_param, has_doc, str_param, u32_param};

/// Pictures with more pixels than this are not decoded for editing (as for printing).
const MAX_PIXELS: u64 = 40_000_000;
/// How far (per channel, 0–255) a pixel may be from the corner colour and still be background.
const BACKGROUND_TOLERANCE: f32 = 40.0;
/// Excel's default picture outline: ¾ pt.
const DEFAULT_BORDER_WIDTH: f32 = 0.75;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "picture.removeBackground",
            "Remove Background",
            ["Picture Format", "Adjust"],
            None,
            "{id, on?: bool} (clears the area joined to the edge in the corner colour; `on: false` brings it back)",
            has_doc,
            remove_background
        ),
        cmd!(
            "picture.corrections",
            "Corrections",
            ["Picture Format", "Adjust"],
            None,
            "{id, brightness?: -100..100, contrast?: -100..100, sharpness?: -100..100} (percent; negative sharpness softens)",
            has_doc,
            corrections
        ),
        cmd!(
            "picture.color",
            "Color",
            ["Picture Format", "Adjust"],
            None,
            "{id, recolor?: none|grayscale|sepia|washout|blackAndWhite, saturation?: 0..400}",
            has_doc,
            color
        ),
        cmd!("picture.transparency", "Transparency", ["Picture Format", "Adjust"], None, "{id, value: 0..100}", has_doc, transparency),
        cmd!(
            "picture.reset",
            "Reset Picture",
            ["Picture Format", "Adjust"],
            None,
            "{id, size?: bool} (drops every format change; `size` also restores the picture's own size)",
            has_doc,
            reset
        ),
        cmd!(
            "picture.style",
            "Picture Styles",
            ["Picture Format", "Picture Styles"],
            None,
            "{id, style: none|simpleFrameWhite|simpleFrameBlack|thickMatteBlack|dropShadow}",
            has_doc,
            style
        ),
        cmd!(
            "picture.border",
            "Picture Border",
            ["Picture Format", "Picture Styles"],
            None,
            "{id, color?: hex|none, width?: points}",
            has_doc,
            border
        ),
        cmd!(
            "picture.effects",
            "Picture Effects",
            ["Picture Format", "Picture Styles"],
            None,
            "{id, shadow?: bool} (toggles without `shadow`)",
            has_doc,
            effects
        ),
        cmd!("picture.altText", "Alt Text", ["Picture Format", "Accessibility"], None, "{id, text}", has_doc, alt_text),
        cmd!(
            "picture.crop",
            "Crop",
            ["Picture Format", "Size"],
            None,
            "{id, left?, top?, right?, bottom?} (share of the picture cut off at each edge, 0..0.9; the frame shrinks with it)",
            has_doc,
            crop
        ),
        cmd!(
            "picture.size",
            "Height and Width",
            ["Picture Format", "Size"],
            None,
            "{id, height?, width?, lockAspect?: bool} (pixels; with `lockAspect`, the default, one side scales the other)",
            has_doc,
            size
        ),
    ]
}

/// The picture `id` on the active sheet, refused on a protected sheet (which locks its objects).
fn picture(s: &Session, p: &Json, cmd: &str) -> Result<(usize, Image)> {
    let id = u32_param(p, "id").ok_or_else(|| bad(cmd, "missing `id`"))?;
    let d = s.doc()?;
    let sheet = d.wb.active_sheet();
    let sh = d.wb.sheet(sheet).ok_or(EngineError::NoDocument)?;
    let img = sh.images.iter().find(|i| i.id == id).ok_or_else(|| bad(cmd, "no such picture"))?;
    if sh.is_protected() {
        return Err(EngineError::Other(PROTECTED.into()));
    }
    Ok((sheet, img.clone()))
}

/// Puts the changed picture back in one undo step.
fn store(s: &mut Session, cmd: &str, sheet: usize, img: Image) -> Result<Json> {
    let id = img.id;
    edit(s, |cx| {
        let sh = cx.sheet_mut(sheet)?;
        let slot = sh.images.iter_mut().find(|i| i.id == id).ok_or_else(|| bad(cmd, "no such picture"))?;
        *slot = img;
        Ok(json!({"image": id}))
    })
}

/// Changes a picture's format with `f`, re-bakes its pixels and stores it.
fn update(s: &mut Session, p: &Json, cmd: &str, f: impl FnOnce(&mut Image) -> Result<()>) -> Result<Json> {
    let (sheet, mut img) = picture(s, p, cmd)?;
    f(&mut img)?;
    rebake(&mut img).map_err(|e| bad(cmd, e))?;
    store(s, cmd, sheet, img)
}

/// Recomputes `img.data` from the original for its format; with no pixel adjustment left, the
/// original comes back as it was.
fn rebake(img: &mut Image) -> std::result::Result<(), String> {
    if !img.format.adjusts_pixels() {
        if let Some(original) = img.format.original.take() {
            img.data = original;
            img.mime = std::mem::take(&mut img.format.original_mime);
        }
        return Ok(());
    }
    let (original, mime) = match &img.format.original {
        Some(o) => (o.clone(), img.format.original_mime.clone()),
        None => (img.data.clone(), img.mime.clone()),
    };
    let baked = bake(&original, &img.format)?;
    img.format.original = Some(original);
    img.format.original_mime = mime;
    img.data = Arc::new(baked);
    img.mime = "image/png".into();
    Ok(())
}

/// `data` (PNG or JPEG) with `f`'s pixel adjustments applied, as a PNG.
pub fn bake(data: &[u8], f: &PictureFormat) -> std::result::Result<Vec<u8>, String> {
    let (w, h) = crate::io::image_size(data).ok_or("can't read the picture")?;
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err("the picture is too large to edit".into());
    }
    let decoded = image::load_from_memory(data).map_err(|e| format!("can't decode the picture: {e}"))?;
    let mut img = crop_pixels(&decoded.to_rgba8(), f.crop);
    if f.remove_background {
        clear_background(&mut img, BACKGROUND_TOLERANCE);
    }
    sharpen(&mut img, f.sharpness);
    for px in img.pixels_mut() {
        px.0 = tone(px.0, f);
    }
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The part of `img` left after cutting `crop` (left, top, right, bottom shares) off its edges.
fn crop_pixels(img: &RgbaImage, crop: [f32; 4]) -> RgbaImage {
    let (w, h) = img.dimensions();
    let cut = |v: f32, n: u32| ((v.clamp(0.0, 1.0) * n as f32).round() as u32).min(n.saturating_sub(1));
    let (l, t) = (cut(crop[0], w), cut(crop[1], h));
    let cw = w.saturating_sub(l).saturating_sub(cut(crop[2], w)).max(1);
    let ch = h.saturating_sub(t).saturating_sub(cut(crop[3], h)).max(1);
    RgbaImage::from_fn(cw, ch, |x, y| img.get_pixel_checked(x + l, y + t).copied().unwrap_or(image::Rgba([0, 0, 0, 0])))
}

fn luma(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

/// One pixel through saturation, recolour, brightness, contrast and transparency.
fn tone(px: [u8; 4], f: &PictureFormat) -> [u8; 4] {
    let [r, g, b, a] = px;
    let mut c = [f32::from(r), f32::from(g), f32::from(b)];
    if f.saturation != 100 {
        let (l, k) = (luma(c), f32::from(f.saturation) / 100.0);
        c = c.map(|v| l + (v - l) * k);
    }
    let l = luma(c);
    c = match f.recolor {
        PictureRecolor::None => c,
        PictureRecolor::Grayscale => [l, l, l],
        PictureRecolor::Sepia => {
            [0.393 * c[0] + 0.769 * c[1] + 0.189 * c[2], 0.349 * c[0] + 0.686 * c[1] + 0.168 * c[2], 0.272 * c[0] + 0.534 * c[1] + 0.131 * c[2]]
        }
        PictureRecolor::Washout => c.map(|v| v * 0.35 + 255.0 * 0.65),
        PictureRecolor::BlackAndWhite => {
            let v = if l > 127.5 { 255.0 } else { 0.0 };
            [v, v, v]
        }
    };
    let bright = f32::from(f.brightness) * 2.55;
    let contrast = ((100.0 + f32::from(f.contrast)) / 100.0).powi(2);
    c = c.map(|v| (v + bright - 127.5) * contrast + 127.5);
    let alpha = f32::from(a) * (100.0 - f32::from(f.transparency.min(100))) / 100.0;
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    [byte(c[0]), byte(c[1]), byte(c[2]), byte(alpha)]
}

/// The mean colour of the 3×3 neighbourhood of (`x`, `y`) inside `img`.
fn box_mean(img: &RgbaImage, x: u32, y: u32) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    let mut n = 0.0f32;
    for ny in y.saturating_sub(1)..=y.saturating_add(1) {
        for nx in x.saturating_sub(1)..=x.saturating_add(1) {
            if let Some(p) = img.get_pixel_checked(nx, ny) {
                for (s, v) in sum.iter_mut().zip(p.0) {
                    *s += f32::from(v);
                }
                n += 1.0;
            }
        }
    }
    sum.map(|s| s / n.max(1.0))
}

/// Sharpens (positive `amount`) or softens (negative) `img` with a 3×3 unsharp mask.
fn sharpen(img: &mut RgbaImage, amount: i8) {
    if amount == 0 {
        return;
    }
    let k = f32::from(amount) / 100.0;
    let k = if k > 0.0 { k * 2.0 } else { k };
    let src = img.clone();
    for (x, y, px) in img.enumerate_pixels_mut() {
        let mean = box_mean(&src, x, y);
        for (c, m) in px.0.iter_mut().zip(mean) {
            let v = f32::from(*c);
            *c = (v + k * (v - m)).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Clears (makes transparent) the area joined to `img`'s edge whose colour is within `tol` of
/// the top-left corner's.
fn clear_background(img: &mut RgbaImage, tol: f32) {
    let mask = background_mask(img, tol);
    for (px, clear) in img.pixels_mut().zip(mask) {
        if clear {
            px.0[3] = 0;
        }
    }
}

/// Which pixels (row by row) [`clear_background`] clears: a flood fill from the edge.
fn background_mask(img: &RgbaImage, tol: f32) -> Vec<bool> {
    let (w, h) = img.dimensions();
    let mut mask = vec![false; w as usize * h as usize];
    let Some(bg) = img.get_pixel_checked(0, 0).map(|p| p.0) else { return mask };
    let close = |x: u32, y: u32| {
        img.get_pixel_checked(x, y).is_some_and(|p| p.0.iter().zip(bg).take(3).all(|(a, b)| (f32::from(*a) - f32::from(b)).abs() <= tol))
    };
    let mut seen = vec![false; mask.len()];
    let mut stack: Vec<(u32, u32)> = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)])).collect();
    while let Some((x, y)) = stack.pop() {
        let i = y as usize * w as usize + x as usize;
        let Some(s) = seen.get_mut(i) else { continue };
        if *s {
            continue;
        }
        *s = true;
        if !close(x, y) {
            continue;
        }
        if let Some(m) = mask.get_mut(i) {
            *m = true;
        }
        if x > 0 {
            stack.push((x - 1, y));
        }
        if x + 1 < w {
            stack.push((x + 1, y));
        }
        if y > 0 {
            stack.push((x, y - 1));
        }
        if y + 1 < h {
            stack.push((x, y + 1));
        }
    }
    mask
}

/// A percentage parameter clamped to `lo..=hi`; `None` when absent.
fn percent(p: &Json, key: &str, lo: f64, hi: f64) -> Option<f64> {
    f64_param(p, key).filter(|v| v.is_finite()).map(|v| v.clamp(lo, hi).round())
}

fn remove_background(s: &mut Session, p: &Json) -> Result<Json> {
    let on = bool_param(p, "on").unwrap_or(true);
    update(s, p, "picture.removeBackground", |img| {
        img.format.remove_background = on;
        Ok(())
    })
}

fn corrections(s: &mut Session, p: &Json) -> Result<Json> {
    update(s, p, "picture.corrections", |img| {
        let f = &mut img.format;
        for (key, slot) in [("brightness", &mut f.brightness), ("contrast", &mut f.contrast), ("sharpness", &mut f.sharpness)] {
            if let Some(v) = percent(p, key, -100.0, 100.0) {
                *slot = v as i8;
            }
        }
        Ok(())
    })
}

fn recolor_param(name: &str) -> Option<PictureRecolor> {
    Some(match name {
        "none" => PictureRecolor::None,
        "grayscale" => PictureRecolor::Grayscale,
        "sepia" => PictureRecolor::Sepia,
        "washout" => PictureRecolor::Washout,
        "blackAndWhite" => PictureRecolor::BlackAndWhite,
        _ => return None,
    })
}

fn color(s: &mut Session, p: &Json) -> Result<Json> {
    const CMD: &str = "picture.color";
    let recolor = match str_param(p, "recolor") {
        Some(name) => Some(recolor_param(name).ok_or_else(|| bad(CMD, "recolor must be none, grayscale, sepia, washout or blackAndWhite"))?),
        None => None,
    };
    let saturation = percent(p, "saturation", 0.0, 400.0);
    update(s, p, CMD, |img| {
        if let Some(r) = recolor {
            img.format.recolor = r;
        }
        if let Some(v) = saturation {
            img.format.saturation = v as u16;
        }
        Ok(())
    })
}

fn transparency(s: &mut Session, p: &Json) -> Result<Json> {
    const CMD: &str = "picture.transparency";
    let value = percent(p, "value", 0.0, 100.0).ok_or_else(|| bad(CMD, "missing `value` (0..100)"))?;
    update(s, p, CMD, |img| {
        img.format.transparency = value as u8;
        Ok(())
    })
}

/// The width : height of the visible part of a picture cropped by `crop`, relative to the whole.
fn visible_share(crop: [f32; 4]) -> (f32, f32) {
    ((1.0 - crop[0] - crop[2]).max(0.05), (1.0 - crop[1] - crop[3]).max(0.05))
}

fn reset(s: &mut Session, p: &Json) -> Result<Json> {
    const CMD: &str = "picture.reset";
    let with_size = bool_param(p, "size").unwrap_or(false);
    let (sheet, mut img) = picture(s, p, CMD)?;
    let (vw, vh) = visible_share(img.format.crop);
    if let Some(original) = img.format.original.take() {
        img.data = original;
        img.mime = std::mem::take(&mut img.format.original_mime);
    }
    img.format = PictureFormat::default();
    if with_size {
        // The picture's own size, as Insert › Pictures places it.
        let (w, h) = crate::io::image_size(&img.data).unwrap_or((320, 240));
        let scale = (640.0 / w.max(1) as f32).min(1.0);
        img.anchor.width = w as f32 * scale;
        img.anchor.height = h as f32 * scale;
    } else {
        img.anchor.width /= vw;
        img.anchor.height /= vh;
    }
    store(s, CMD, sheet, img)
}

fn style(s: &mut Session, p: &Json) -> Result<Json> {
    const CMD: &str = "picture.style";
    let (border, shadow) = match str_param(p, "style").unwrap_or("") {
        "none" => (None, false),
        "simpleFrameWhite" => (Some(PictureBorder { color: Color::Rgb(0xFFFFFF), width: 7.0 }), true),
        "simpleFrameBlack" => (Some(PictureBorder { color: Color::Rgb(0x000000), width: 4.5 }), false),
        "thickMatteBlack" => (Some(PictureBorder { color: Color::Rgb(0x000000), width: 12.0 }), true),
        "dropShadow" => (None, true),
        _ => return Err(bad(CMD, "style must be none, simpleFrameWhite, simpleFrameBlack, thickMatteBlack or dropShadow")),
    };
    update(s, p, CMD, |img| {
        img.format.border = border;
        img.format.shadow = shadow;
        Ok(())
    })
}

fn border(s: &mut Session, p: &Json) -> Result<Json> {
    const CMD: &str = "picture.border";
    let color = match str_param(p, "color") {
        Some("none") => Some(None),
        Some(hex) => Some(Some(Color::from_hex(hex).ok_or_else(|| bad(CMD, "color must be a hex colour or none"))?)),
        None => None,
    };
    let width = f64_param(p, "width").filter(|w| w.is_finite()).map(|w| w.clamp(0.25, 100.0) as f32);
    update(s, p, CMD, |img| {
        if color == Some(None) {
            img.format.border = None;
            return Ok(());
        }
        let mut b = img.format.border.unwrap_or(PictureBorder { color: Color::Rgb(0x000000), width: DEFAULT_BORDER_WIDTH });
        if let Some(Some(c)) = color {
            b.color = c;
        }
        if let Some(w) = width {
            b.width = w;
        }
        img.format.border = Some(b);
        Ok(())
    })
}

fn effects(s: &mut Session, p: &Json) -> Result<Json> {
    let shadow = bool_param(p, "shadow");
    update(s, p, "picture.effects", |img| {
        img.format.shadow = shadow.unwrap_or(!img.format.shadow);
        Ok(())
    })
}

fn alt_text(s: &mut Session, p: &Json) -> Result<Json> {
    const CMD: &str = "picture.altText";
    let text = str_param(p, "text").ok_or_else(|| bad(CMD, "missing `text`"))?.to_string();
    let (sheet, mut img) = picture(s, p, CMD)?;
    img.alt = text;
    store(s, CMD, sheet, img)
}

fn crop(s: &mut Session, p: &Json) -> Result<Json> {
    const CMD: &str = "picture.crop";
    let side = |key: &str| f64_param(p, key).filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 0.9) as f32);
    let sides = [side("left"), side("top"), side("right"), side("bottom")];
    update(s, p, CMD, |img| {
        let old = img.format.crop;
        let mut new = old;
        for (slot, v) in new.iter_mut().zip(sides) {
            if let Some(v) = v {
                *slot = v;
            }
        }
        if new[0] + new[2] > 0.95 || new[1] + new[3] > 0.95 {
            return Err(bad(CMD, "the crop leaves nothing of the picture"));
        }
        // The frame shrinks with the picture, so what is left keeps its scale.
        let (ow, oh) = visible_share(old);
        let (nw, nh) = visible_share(new);
        img.anchor.width = (img.anchor.width * nw / ow).max(1.0);
        img.anchor.height = (img.anchor.height * nh / oh).max(1.0);
        img.format.crop = new;
        Ok(())
    })
}

fn size(s: &mut Session, p: &Json) -> Result<Json> {
    const CMD: &str = "picture.size";
    let side = |key: &str| f64_param(p, key).filter(|v| v.is_finite()).map(|v| v.clamp(1.0, 20_000.0) as f32);
    let (width, height) = (side("width"), side("height"));
    let lock = bool_param(p, "lockAspect").unwrap_or(true);
    let (sheet, mut img) = picture(s, p, CMD)?;
    let a = &mut img.anchor;
    let ratio = if a.height > 0.0 { a.width / a.height } else { 1.0 };
    match (width, height) {
        (Some(w), Some(h)) => (a.width, a.height) = (w, h),
        (Some(w), None) => {
            a.width = w;
            if lock && ratio > 0.0 {
                a.height = (w / ratio).max(1.0);
            }
        }
        (None, Some(h)) => {
            a.height = h;
            if lock {
                a.width = (h * ratio).max(1.0);
            }
        }
        (None, None) => return Err(bad(CMD, "missing `width` or `height`")),
    }
    store(s, CMD, sheet, img)
}

#[cfg(test)]
mod tests;
