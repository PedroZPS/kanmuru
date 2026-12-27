//! Direct drawing for the two operations a terminal repeats thousands of times
//! per frame: opaque or translucent rectangles and cached glyphs.
//!
//! `tiny-skia` only clips with a mask as big as the window, and runs its whole
//! pipeline for every glyph. Here the clip is always a rectangle.
use crate::core::Rectangle;

/// A rectangle in whole pixels, as `[start, end)` on each axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl PixelRect {
    /// Rounds the edges, like a mask without anti-aliasing.
    pub fn round(bounds: Rectangle) -> Self {
        Self {
            left: bounds.x.round() as i32,
            top: bounds.y.round() as i32,
            right: (bounds.x + bounds.width).round() as i32,
            bottom: (bounds.y + bounds.height).round() as i32,
        }
    }

    /// Same as [`Self::round`], but a thin line never disappears.
    pub fn snap(bounds: Rectangle) -> Self {
        let rect = Self::round(bounds);

        Self {
            right: rect.right.max(rect.left + 1),
            bottom: rect.bottom.max(rect.top + 1),
            ..rect
        }
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let rect = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };

        (rect.left < rect.right && rect.top < rect.bottom).then_some(rect)
    }
}

fn canvas(pixels: &tiny_skia::PixmapMut<'_>) -> PixelRect {
    PixelRect {
        left: 0,
        top: 0,
        right: pixels.width() as i32,
        bottom: pixels.height() as i32,
    }
}

/// The pixels of `rect`, which must be inside of the canvas, row by row.
fn rows<'a>(
    pixels: &'a mut tiny_skia::PixmapMut<'_>,
    rect: PixelRect,
) -> impl Iterator<Item = &'a mut [[u8; 4]]> {
    let width = pixels.width() as usize;
    let data: &mut [[u8; 4]] = bytemuck::cast_slice_mut(pixels.data_mut());

    data.chunks_exact_mut(width)
        .skip(rect.top as usize)
        .take((rect.bottom - rect.top) as usize)
        .map(move |row| &mut row[rect.left as usize..rect.right as usize])
}

/// Replaces the pixels of `rect` with `color`.
pub fn clear(
    pixels: &mut tiny_skia::PixmapMut<'_>,
    rect: PixelRect,
    color: tiny_skia::Color,
) {
    let Some(rect) = rect.intersection(canvas(pixels)) else {
        return;
    };
    let color = premultiplied(color);

    for row in rows(pixels, rect) {
        row.fill(color);
    }
}

/// Paints `color` over the pixels of `rect` that are inside of `clip`.
pub fn fill(
    pixels: &mut tiny_skia::PixmapMut<'_>,
    rect: PixelRect,
    clip: PixelRect,
    color: tiny_skia::Color,
) {
    let Some(rect) = rect
        .intersection(clip)
        .and_then(|rect| rect.intersection(canvas(pixels)))
    else {
        return;
    };
    let color = premultiplied(color);

    match color[3] {
        0 => {}
        255 => rows(pixels, rect).for_each(|row| row.fill(color)),
        _ => rows(pixels, rect).for_each(|row| {
            row.iter_mut().for_each(|pixel| *pixel = over(color, *pixel));
        }),
    }
}

/// Draws a cached glyph, in premultiplied colors, at the given position.
pub fn glyph(
    pixels: &mut tiny_skia::PixmapMut<'_>,
    image: &[u8],
    size: (u32, u32),
    position: (i32, i32),
    clip: PixelRect,
    opacity: f32,
) {
    let glyph = PixelRect {
        left: position.0,
        top: position.1,
        right: position.0 + size.0 as i32,
        bottom: position.1 + size.1 as i32,
    };
    let Some(rect) = glyph
        .intersection(clip)
        .and_then(|rect| rect.intersection(canvas(pixels)))
    else {
        return;
    };

    let image: &[[u8; 4]] = bytemuck::cast_slice(image);
    let left = (rect.left - glyph.left) as usize;
    let source = image
        .chunks_exact(size.0 as usize)
        .skip((rect.top - glyph.top) as usize);
    let opacity = (opacity.clamp(0.0, 1.0) * 255.0).round() as u32;

    for (row, source) in rows(pixels, rect).zip(source) {
        for (pixel, source) in row.iter_mut().zip(&source[left..]) {
            if source[3] == 0 {
                continue;
            }

            let source = if opacity == 255 {
                *source
            } else {
                let source = u32::from_le_bytes(*source);
                let even = scale_pair(source & PAIR, opacity);
                let odd = scale_pair((source >> 8) & PAIR, opacity);
                (even | (odd << 8)).to_le_bytes()
            };

            *pixel = over(source, *pixel);
        }
    }
}

fn premultiplied(color: tiny_skia::Color) -> [u8; 4] {
    let color = color.premultiply().to_color_u8();

    [color.red(), color.green(), color.blue(), color.alpha()]
}

/// Blends two channels at a time, which the compiler can also vectorize.
fn over(source: [u8; 4], below: [u8; 4]) -> [u8; 4] {
    let rest = 255 - u32::from(source[3]);
    let below = u32::from_le_bytes(below);
    let even = scale_pair(below & PAIR, rest);
    let odd = scale_pair((below >> 8) & PAIR, rest);

    // Premultiplied channels never exceed their alpha, so this cannot overflow.
    u32::from_le_bytes(source)
        .wrapping_add(even | (odd << 8))
        .to_le_bytes()
}

const PAIR: u32 = 0x00FF_00FF;

/// `channel * factor / 255`, rounded, for the two channels of `pair`.
fn scale_pair(pair: u32, factor: u32) -> u32 {
    let product = pair * factor + 0x0080_0080;

    ((product + ((product >> 8) & PAIR)) >> 8) & PAIR
}
