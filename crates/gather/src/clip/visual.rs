use super::*;

/// Original observation. Only `png_bytes` travel in a pixels-only export.
#[derive(Clone, Debug, PartialEq)]
pub struct CapturedPixels {
    pub png_bytes: Vec<u8>,
    pub image_size: (u32, u32),
    pub surface_size: (u32, u32),
    /// Top-left origin in the observed bitmap, followed by width and height.
    pub bounds: (u32, u32, u32, u32),
}

impl CapturedPixels {
    /// A partial overlap is a private correspondence, not an authorization
    /// to copy the intersected text, layer or underlying source.
    pub fn intersects(&self, part: &ClipRect) -> bool {
        let Some((x, y, w, h)) = pixel_bounds(self.image_size, self.surface_size, part) else {
            return false;
        };
        let (cx, cy, cw, ch) = self.bounds;
        x < cx.saturating_add(cw)
            && y < cy.saturating_add(ch)
            && cx < x.saturating_add(w)
            && cy < y.saturating_add(h)
    }
}

fn pixel_bounds(
    image: (u32, u32),
    surface: (u32, u32),
    rect: &ClipRect,
) -> Option<(u32, u32, u32, u32)> {
    let axis = |pos: f32, len: f32, bitmap: u32, logical: u32| {
        if !pos.is_finite() || !len.is_finite() || len <= 0.0 || logical == 0 || bitmap == 0 {
            return None;
        }
        let scale = f64::from(bitmap) / f64::from(logical);
        let lo = (f64::from(pos) * scale)
            .floor()
            .clamp(0., f64::from(bitmap)) as u32;
        let hi = ((f64::from(pos) + f64::from(len)) * scale)
            .ceil()
            .clamp(0., f64::from(bitmap)) as u32;
        (lo < hi).then(|| (lo, hi - lo))
    };
    let (x, w) = axis(rect.x, rect.width, image.0, surface.0)?;
    let (y, h) = axis(rect.y, rect.height, image.1, surface.1)?;
    Some((x, y, w, h))
}

fn cropped_pixels(
    snapshot_png: &[u8],
    surface: (u32, u32),
    rect: &ClipRect,
) -> Option<((u32, u32), (u32, u32, u32, u32), image::RgbaImage)> {
    let image = image::load_from_memory_with_format(snapshot_png, image::ImageFormat::Png).ok()?;
    let size = (image.width(), image.height());
    let bounds = pixel_bounds(size, surface, rect)?;
    let (x, y, w, h) = bounds;
    Some((size, bounds, image.crop_imm(x, y, w, h).into_rgba8()))
}

/// Re-encode only the cropped RGBA pixels. Source PNG chunks, comments,
/// profiles and unselected image data must never enter the retained crop.
pub fn capture_pixels(
    snapshot_png: &[u8],
    surface_size: (u32, u32),
    rect: &ClipRect,
) -> Option<CapturedPixels> {
    let (image_size, bounds, crop) = cropped_pixels(snapshot_png, surface_size, rect)?;
    let png_bytes = encode_png_rgba(crop.as_raw(), crop.width(), crop.height())?;
    Some(CapturedPixels {
        png_bytes,
        image_size,
        surface_size,
        bounds,
    })
}

pub fn attach_cropped_visual(
    fragment: &mut ClipFragment,
    snapshot_png: &[u8],
    surface_size: (u32, u32),
) -> bool {
    let Some(rect) = fragment.rect.as_ref() else {
        return false;
    };
    let Some((_, (_, _, width, height), cropped)) =
        cropped_pixels(snapshot_png, surface_size, rect)
    else {
        return false;
    };

    const CLIP_VISUAL_MAX: u32 = 1024;
    let cropped = if width > CLIP_VISUAL_MAX || height > CLIP_VISUAL_MAX {
        image::DynamicImage::ImageRgba8(cropped)
            .thumbnail(CLIP_VISUAL_MAX, CLIP_VISUAL_MAX)
            .to_rgba8()
    } else {
        cropped
    };
    let (width, height) = cropped.dimensions();
    let Some(png_bytes) = encode_png_rgba(cropped.as_raw(), width, height) else {
        return false;
    };
    let data_uri = format!("data:image/png;base64,{}", encode_base64(&png_bytes));
    fragment.visual = Some(ClipVisual {
        png_bytes,
        width,
        height,
        data_uri,
    });
    true
}

pub(super) fn encode_png_rgba(rgba: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || rgba.len() < (width as usize) * (height as usize) * 4 {
        return None;
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(rgba, width, height, image::ExtendedColorType::Rgba8)
        .ok()?;
    Some(png)
}

pub(super) fn encode_base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    let mut chunks = data.chunks_exact(3);
    for chunk in &mut chunks {
        let bits = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | chunk[2] as u32;
        out.push(ALPHABET[((bits >> 18) & 0x3f) as usize] as char);
        out.push(ALPHABET[((bits >> 12) & 0x3f) as usize] as char);
        out.push(ALPHABET[((bits >> 6) & 0x3f) as usize] as char);
        out.push(ALPHABET[(bits & 0x3f) as usize] as char);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let bits = match rem {
            [a] => (*a as u32) << 16,
            [a, b] => ((*a as u32) << 16) | ((*b as u32) << 8),
            _ => unreachable!(),
        };
        out.push(ALPHABET[((bits >> 18) & 0x3f) as usize] as char);
        out.push(ALPHABET[((bits >> 12) & 0x3f) as usize] as char);
        if rem.len() == 2 {
            out.push(ALPHABET[((bits >> 6) & 0x3f) as usize] as char);
            out.push('=');
        } else {
            out.push('=');
            out.push('=');
        }
    }
    out
}

pub(super) fn visual_block(fragment: &ClipFragment, visual: &ClipVisual) -> Block {
    Block::Image {
        url: visual.data_uri.clone(),
        alt: fragment
            .title
            .clone()
            .unwrap_or_else(|| "Clipped page fragment".to_string()),
    }
}
