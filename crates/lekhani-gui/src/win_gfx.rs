//! Shared anti-aliased `tiny_skia` drawing helpers for Windows GDI BGRA DIB surfaces.
#![cfg(windows)]

use windows_sys::Win32::Foundation::RECT;

/// Converts a GDI `0x00BBGGRR` color to a `tiny_skia::Paint` writing directly into BGRA DIB bytes.
#[inline]
fn bbggrr_to_bgra_paint(c: u32) -> tiny_skia::Paint<'static> {
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(
        ((c >> 16) & 0xFF) as u8,
        ((c >> 8) & 0xFF) as u8,
        (c & 0xFF) as u8,
        255,
    );
    paint.anti_alias = true;
    paint
}

/// Draws a crisp anti-aliased 4-point sparkle star centered at `(cx, cy)`.
pub(crate) fn draw_aa_sparkle_bgra(
    dst_bgra: &mut [u32],
    dst_w: i32,
    dst_h: i32,
    cx: f32,
    cy: f32,
    outer_r: f32,
    color_bbggrr: u32,
) {
    if dst_w <= 0 || dst_h <= 0 || outer_r <= 0.5 {
        return;
    }
    let bytes = unsafe {
        std::slice::from_raw_parts_mut(dst_bgra.as_mut_ptr() as *mut u8, dst_bgra.len() * 4)
    };
    let Some(mut pm) = tiny_skia::PixmapMut::from_bytes(bytes, dst_w as u32, dst_h as u32) else {
        return;
    };
    let inner_r = outer_r * 0.28;
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(cx, cy - outer_r);
    pb.quad_to(cx + inner_r * 0.4, cy - inner_r * 0.4, cx + outer_r, cy);
    pb.quad_to(cx + inner_r * 0.4, cy + inner_r * 0.4, cx, cy + outer_r);
    pb.quad_to(cx - inner_r * 0.4, cy + inner_r * 0.4, cx - outer_r, cy);
    pb.quad_to(cx - inner_r * 0.4, cy - inner_r * 0.4, cx, cy - outer_r);
    pb.close();
    let Some(path) = pb.finish() else {
        return;
    };
    let paint = bbggrr_to_bgra_paint(color_bbggrr);
    pm.fill_path(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        tiny_skia::Transform::identity(),
        None,
    );
}

/// Draws a crisp anti-aliased rounded rectangle with optional fill and stroke.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_aa_round_rect_bgra(
    dst_bgra: &mut [u32],
    dst_w: i32,
    dst_h: i32,
    rect: RECT,
    radius: f32,
    fill_bbggrr: Option<u32>,
    stroke_bbggrr: Option<u32>,
    stroke_w: f32,
) {
    if dst_w <= 0 || dst_h <= 0 || rect.right <= rect.left || rect.bottom <= rect.top {
        return;
    }
    let bytes = unsafe {
        std::slice::from_raw_parts_mut(dst_bgra.as_mut_ptr() as *mut u8, dst_bgra.len() * 4)
    };
    let Some(mut pm) = tiny_skia::PixmapMut::from_bytes(bytes, dst_w as u32, dst_h as u32) else {
        return;
    };

    let inset = if stroke_bbggrr.is_some() {
        stroke_w * 0.5
    } else {
        0.0
    };
    let x0 = rect.left as f32 + inset;
    let y0 = rect.top as f32 + inset;
    let x1 = rect.right as f32 - inset;
    let y1 = rect.bottom as f32 - inset;
    let rw = (x1 - x0).max(0.0);
    let rh = (y1 - y0).max(0.0);
    if rw <= 0.0 || rh <= 0.0 {
        return;
    }
    let r = radius.clamp(0.0, (rw * 0.5).min(rh * 0.5));
    let k = 0.552_284_8 * r;
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
    pb.close();
    let Some(path) = pb.finish() else {
        return;
    };

    if let Some(fill) = fill_bbggrr {
        let paint = bbggrr_to_bgra_paint(fill);
        pm.fill_path(
            &path,
            &paint,
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            None,
        );
    }
    if let Some(stroke_col) = stroke_bbggrr {
        let paint = bbggrr_to_bgra_paint(stroke_col);
        let stroke = tiny_skia::Stroke {
            width: stroke_w,
            ..Default::default()
        };
        pm.stroke_path(
            &path,
            &paint,
            &stroke,
            tiny_skia::Transform::identity(),
            None,
        );
    }
}

/// Draws a crisp anti-aliased filled circle centered at `(cx, cy)`.
pub(crate) fn draw_aa_circle_bgra(
    dst_bgra: &mut [u32],
    dst_w: i32,
    dst_h: i32,
    cx: f32,
    cy: f32,
    radius: f32,
    fill_bbggrr: u32,
) {
    if dst_w <= 0 || dst_h <= 0 || radius <= 0.0 {
        return;
    }
    let bytes = unsafe {
        std::slice::from_raw_parts_mut(dst_bgra.as_mut_ptr() as *mut u8, dst_bgra.len() * 4)
    };
    let Some(mut pm) = tiny_skia::PixmapMut::from_bytes(bytes, dst_w as u32, dst_h as u32) else {
        return;
    };
    let Some(path) = tiny_skia::PathBuilder::from_circle(cx, cy, radius) else {
        return;
    };
    let paint = bbggrr_to_bgra_paint(fill_bbggrr);
    pm.fill_path(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        tiny_skia::Transform::identity(),
        None,
    );
}
