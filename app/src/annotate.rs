//! Screenshot image maths: loading/saving PNG, cloning, annotation strokes
//! and pixel effects (blur, pixelate, invert, crop). Pure cairo + std so it
//! stays unit-testable without a display.

use std::f64::consts::TAU;
use std::fs::File;
use std::path::Path;

use gtk4::cairo::{Context, Format, ImageSurface, LineCap, LineJoin};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    Pencil,
    Marker,
    Line,
    Arrow,
    Rectangle,
    Ellipse,
    Text,
    Sticker,
    Blur,
    Pixelate,
    Invert,
    Crop,
    GrabColor,
}

impl ToolKind {
    /// Tools drawn as a stroke when the mouse is released.
    pub fn is_stroke(self) -> bool {
        matches!(
            self,
            Self::Pencil
                | Self::Marker
                | Self::Line
                | Self::Arrow
                | Self::Rectangle
                | Self::Ellipse
        )
    }

    /// Tools applied to the selected rectangle on release.
    pub fn is_region_effect(self) -> bool {
        matches!(self, Self::Blur | Self::Pixelate | Self::Invert | Self::Crop)
    }
}

#[derive(Debug, Clone)]
pub struct Stroke {
    pub tool: ToolKind,
    /// RGB in [0, 1].
    pub color: (f64, f64, f64),
    /// Stroke width / font size scale in image pixels.
    pub width: f64,
    pub start: (f64, f64),
    pub end: (f64, f64),
    pub points: Vec<(f64, f64)>,
    pub text: String,
}

impl Stroke {
    pub fn new(tool: ToolKind, color: (f64, f64, f64), width: f64, start: (f64, f64)) -> Self {
        Self {
            tool,
            color,
            width,
            start,
            end: start,
            points: vec![start],
            text: String::new(),
        }
    }
}

/// Drag rectangle in image coordinates: (x, y, w, h), normalised/clamped.
pub fn selection_rect(start: (f64, f64), end: (f64, f64), max_w: i32, max_h: i32) -> (i32, i32, i32, i32) {
    let x0 = start.0.min(end.0).clamp(0.0, max_w as f64) as i32;
    let y0 = start.1.min(end.1).clamp(0.0, max_h as f64) as i32;
    let x1 = start.0.max(end.0).clamp(0.0, max_w as f64).ceil() as i32;
    let y1 = start.1.max(end.1).clamp(0.0, max_h as f64).ceil() as i32;
    (x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
}

pub fn load_png(path: &Path) -> Result<ImageSurface, String> {
    let mut file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    ImageSurface::create_from_png(&mut file).map_err(|e| format!("decode {}: {e}", path.display()))
}

pub fn clone_surface(src: &ImageSurface) -> Result<ImageSurface, String> {
    let dst = ImageSurface::create(Format::ARgb32, src.width(), src.height())
        .map_err(|e| format!("create surface: {e}"))?;
    let cr = Context::new(&dst).map_err(|e| format!("context: {e}"))?;
    cr.set_source_surface(src, 0.0, 0.0).map_err(|e| format!("source: {e}"))?;
    cr.paint().map_err(|e| format!("paint: {e}"))?;
    Ok(dst)
}

pub fn surface_to_png(surface: &ImageSurface) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    surface.write_to_png(&mut out).map_err(|e| format!("encode png: {e}"))?;
    Ok(out)
}

pub fn save_png(surface: &ImageSurface, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    let bytes = surface_to_png(surface)?;
    std::fs::write(path, bytes).map_err(|e| format!("write {}: {e}", path.display()))
}

/// Render a stroke onto a cairo context whose coordinate space is the image.
pub fn render_stroke(cr: &Context, s: &Stroke) {
    let (r, g, b) = s.color;
    let w = s.width.max(1.0);
    cr.set_line_cap(LineCap::Round);
    cr.set_line_join(LineJoin::Round);
    match s.tool {
        ToolKind::Pencil => {
            cr.set_source_rgba(r, g, b, 1.0);
            cr.set_line_width(w);
            polyline(cr, &s.points);
            let _ = cr.stroke();
        }
        ToolKind::Marker => {
            cr.set_source_rgba(r, g, b, 0.35);
            cr.set_line_width(w * 2.5);
            polyline(cr, &s.points);
            let _ = cr.stroke();
        }
        ToolKind::Line => {
            cr.set_source_rgba(r, g, b, 1.0);
            cr.set_line_width(w);
            cr.move_to(s.start.0, s.start.1);
            cr.line_to(s.end.0, s.end.1);
            let _ = cr.stroke();
        }
        ToolKind::Arrow => {
            cr.set_source_rgba(r, g, b, 1.0);
            cr.set_line_width(w);
            cr.move_to(s.start.0, s.start.1);
            cr.line_to(s.end.0, s.end.1);
            let _ = cr.stroke();

            let dx = s.end.0 - s.start.0;
            let dy = s.end.1 - s.start.1;
            let len = (dx * dx + dy * dy).sqrt();
            if len > 1.0 {
                let ux = dx / len;
                let uy = dy / len;
                let head = (w * 4.5).max(10.0).min(len * 0.6);
                let half = (w * 2.2).max(5.0).min(head * 0.6);
                let bx = s.end.0 - ux * head;
                let by = s.end.1 - uy * head;
                cr.move_to(s.end.0, s.end.1);
                cr.line_to(bx - uy * half, by + ux * half);
                cr.line_to(bx + uy * half, by - ux * half);
                cr.close_path();
                let _ = cr.fill();
            }
        }
        ToolKind::Rectangle => {
            let (x, y, rw, rh) = selection_rect(s.start, s.end, i32::MAX / 2, i32::MAX / 2);
            cr.set_source_rgba(r, g, b, 1.0);
            cr.set_line_width(w);
            cr.rectangle(x as f64, y as f64, rw as f64, rh as f64);
            let _ = cr.stroke();
        }
        ToolKind::Ellipse => {
            let cx = (s.start.0 + s.end.0) / 2.0;
            let cy = (s.start.1 + s.end.1) / 2.0;
            let rx = ((s.end.0 - s.start.0) / 2.0).abs();
            let ry = ((s.end.1 - s.start.1) / 2.0).abs();
            if rx > 0.5 && ry > 0.5 {
                let _ = cr.save();
                let _ = cr.translate(cx, cy);
                let _ = cr.scale(rx, ry);
                cr.arc(0.0, 0.0, 1.0, 0.0, TAU);
                let _ = cr.restore();
                cr.set_source_rgba(r, g, b, 1.0);
                cr.set_line_width(w);
                let _ = cr.stroke();
            }
        }
        ToolKind::Text | ToolKind::Sticker => {
            let size = if s.tool == ToolKind::Sticker {
                (w * 5.0).max(18.0)
            } else {
                (w * 4.0).max(14.0)
            };
            cr.set_source_rgba(r, g, b, 1.0);
            cr.select_font_face("Sans", gtk4::cairo::FontSlant::Normal, gtk4::cairo::FontWeight::Bold);
            cr.set_font_size(size);
            cr.move_to(s.start.0, s.start.1);
            let _ = cr.show_text(&s.text);
        }
        _ => {}
    }
}

fn polyline(cr: &Context, points: &[(f64, f64)]) {
    let Some((first, rest)) = points.split_first() else { return };
    cr.move_to(first.0, first.1);
    if rest.is_empty() {
        cr.line_to(first.0 + 0.1, first.1 + 0.1);
    }
    for p in rest {
        cr.line_to(p.0, p.1);
    }
}

fn clamp_region(surface: &ImageSurface, x: i32, y: i32, w: i32, h: i32) -> Option<(i32, i32, i32, i32)> {
    let x0 = x.clamp(0, surface.width());
    let y0 = y.clamp(0, surface.height());
    let x1 = (x + w).clamp(0, surface.width());
    let y1 = (y + h).clamp(0, surface.height());
    if x1 <= x0 || y1 <= y0 {
        None
    } else {
        Some((x0, y0, x1 - x0, y1 - y0))
    }
}

fn bgra_offsets() -> (usize, usize, usize) {
    // cairo ARGB32 is native-endian; screenshots are opaque.
    if cfg!(target_endian = "little") {
        (0, 1, 2)
    } else {
        (3, 2, 1)
    }
}

/// Mosaic the selected region into blocks of `block` image pixels.
pub fn pixelate_region(surface: &mut ImageSurface, x: i32, y: i32, w: i32, h: i32, block: i32) -> Result<(), String> {
    let Some((x, y, w, h)) = clamp_region(surface, x, y, w, h) else { return Ok(()) };
    let block = block.max(2);
    let stride = surface.stride() as usize;
    let (bo, go, ro) = bgra_offsets();
    let mut data = surface.data().map_err(|e| format!("surface busy: {e}"))?;
    let mut by = 0;
    while by < h {
        let bh = block.min(h - by);
        let mut bx = 0;
        while bx < w {
            let bw = block.min(w - bx);
            let (mut sb, mut sg, mut sr, mut sa, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
            for yy in 0..bh {
                let row = (y + by + yy) as usize * stride;
                for xx in 0..bw {
                    let i = row + (x + bx + xx) as usize * 4;
                    sb += data[i + bo] as u32;
                    sg += data[i + go] as u32;
                    sr += data[i + ro] as u32;
                    sa += data[i + 3] as u32;
                    n += 1;
                }
            }
            let n = n.max(1);
            let (ab, ag, ar, aa) = ((sb / n) as u8, (sg / n) as u8, (sr / n) as u8, (sa / n) as u8);
            for yy in 0..bh {
                let row = (y + by + yy) as usize * stride;
                for xx in 0..bw {
                    let i = row + (x + bx + xx) as usize * 4;
                    data[i + bo] = ab;
                    data[i + go] = ag;
                    data[i + ro] = ar;
                    data[i + 3] = aa;
                }
            }
            bx += bw;
        }
        by += bh;
    }
    Ok(())
}

/// Box blur the selected region with the given radius (clamped to 64 px).
pub fn blur_region(surface: &mut ImageSurface, x: i32, y: i32, w: i32, h: i32, radius: i32) -> Result<(), String> {
    let Some((x, y, w, h)) = clamp_region(surface, x, y, w, h) else { return Ok(()) };
    let radius = radius.clamp(1, 64);
    let stride = surface.stride() as usize;
    let mut data = surface.data().map_err(|e| format!("surface busy: {e}"))?;
    let mut src = vec![0u8; w as usize * h as usize * 4];
    for yy in 0..h {
        let row = (y + yy) as usize * stride + x as usize * 4;
        src[yy as usize * w as usize * 4..(yy as usize + 1) * w as usize * 4]
            .copy_from_slice(&data[row..row + w as usize * 4]);
    }
    let mut tmp = vec![0u8; src.len()];
    // Horizontal pass.
    for yy in 0..h as usize {
        for xx in 0..w as usize {
            let x0 = xx.saturating_sub(radius as usize);
            let x1 = (xx + radius as usize + 1).min(w as usize);
            let mut acc = [0u32; 4];
            for k in x0..x1 {
                let i = (yy * w as usize + k) * 4;
                for c in 0..4 {
                    acc[c] += src[i + c] as u32;
                }
            }
            let n = (x1 - x0).max(1) as u32;
            let o = (yy * w as usize + xx) * 4;
            for c in 0..4 {
                tmp[o + c] = (acc[c] / n) as u8;
            }
        }
    }
    // Vertical pass straight back into the surface.
    for yy in 0..h as usize {
        let y0 = yy.saturating_sub(radius as usize);
        let y1 = (yy + radius as usize + 1).min(h as usize);
        let row = (y + yy as i32) as usize * stride + x as usize * 4;
        for xx in 0..w as usize {
            let mut acc = [0u32; 4];
            for k in y0..y1 {
                let i = (k * w as usize + xx) * 4;
                for c in 0..4 {
                    acc[c] += tmp[i + c] as u32;
                }
            }
            let n = (y1 - y0).max(1) as u32;
            let o = row + xx * 4;
            for c in 0..4 {
                data[o + c] = (acc[c] / n) as u8;
            }
        }
    }
    Ok(())
}

/// Invert RGB in the selected region (alpha preserved).
pub fn invert_region(surface: &mut ImageSurface, x: i32, y: i32, w: i32, h: i32) -> Result<(), String> {
    let Some((x, y, w, h)) = clamp_region(surface, x, y, w, h) else { return Ok(()) };
    let stride = surface.stride() as usize;
    let (bo, go, ro) = bgra_offsets();
    let mut data = surface.data().map_err(|e| format!("surface busy: {e}"))?;
    for yy in y..y + h {
        let row = yy as usize * stride;
        for xx in x..x + w {
            let i = row + xx as usize * 4;
            data[i + bo] = 255 - data[i + bo];
            data[i + go] = 255 - data[i + go];
            data[i + ro] = 255 - data[i + ro];
        }
    }
    Ok(())
}

/// Return a new surface cropped to the rectangle.
pub fn crop_surface(src: &ImageSurface, x: i32, y: i32, w: i32, h: i32) -> Result<ImageSurface, String> {
    let Some((x, y, w, h)) = clamp_region(src, x, y, w, h) else {
        return Err("crop region is empty".into());
    };
    let dst = ImageSurface::create(Format::ARgb32, w, h).map_err(|e| format!("create surface: {e}"))?;
    let cr = Context::new(&dst).map_err(|e| format!("context: {e}"))?;
    cr.rectangle(0.0, 0.0, w as f64, h as f64);
    cr.clip();
    cr.set_source_surface(src, -x as f64, -y as f64)
        .map_err(|e| format!("source: {e}"))?;
    cr.paint().map_err(|e| format!("paint: {e}"))?;
    Ok(dst)
}

/// Sample a pixel as (r, g, b) in [0, 1], clamped to surface bounds.
pub fn sample_pixel(surface: &mut ImageSurface, x: i32, y: i32) -> Result<(f64, f64, f64), String> {
    let x = x.clamp(0, (surface.width() - 1).max(0));
    let y = y.clamp(0, (surface.height() - 1).max(0));
    let stride = surface.stride() as usize;
    let (bo, go, ro) = bgra_offsets();
    let data = surface.data().map_err(|e| format!("surface busy: {e}"))?;
    let i = y as usize * stride + x as usize * 4;
    let f = |v: u8| v as f64 / 255.0;
    Ok((f(data[i + ro]), f(data[i + go]), f(data[i + bo])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(w: i32, h: i32, r: f64, g: f64, b: f64) -> ImageSurface {
        let s = ImageSurface::create(Format::ARgb32, w, h).unwrap();
        let cr = Context::new(&s).unwrap();
        cr.set_source_rgba(r, g, b, 1.0);
        cr.paint().unwrap();
        s
    }

    fn pixel_at(s: &mut ImageSurface, x: i32, y: i32) -> (u8, u8, u8, u8) {
        let stride = s.stride() as usize;
        let (bo, go, ro) = bgra_offsets();
        let data = s.data().unwrap();
        let i = y as usize * stride + x as usize * 4;
        (data[i + ro], data[i + go], data[i + bo], data[i + 3])
    }

    #[test]
    fn invert_preserves_alpha_and_flips_rgb() {
        let mut s = filled(4, 4, 1.0, 0.0, 0.0);
        invert_region(&mut s, 0, 0, 4, 4).unwrap();
        assert_eq!(pixel_at(&mut s, 1, 1), (0, 255, 255, 255));
    }

    #[test]
    fn pixelate_makes_blocks_uniform() {
        let s = ImageSurface::create(Format::ARgb32, 4, 4).unwrap();
        let cr = Context::new(&s).unwrap();
        cr.set_source_rgb(0.0, 0.0, 0.0);
        cr.paint().unwrap();
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.rectangle(2.0, 0.0, 2.0, 4.0);
        cr.fill().unwrap();
        drop(cr);
        let mut s = s;
        pixelate_region(&mut s, 0, 0, 4, 4, 4).unwrap();
        let a = pixel_at(&mut s, 0, 0);
        for y in 0..4 {
            for x in 0..4 {
                assert_eq!(pixel_at(&mut s, x, y), a);
            }
        }
    }

    #[test]
    fn blur_runs_and_smooths_edges() {
        let s = ImageSurface::create(Format::ARgb32, 8, 4).unwrap();
        let cr = Context::new(&s).unwrap();
        cr.set_source_rgb(0.0, 0.0, 0.0);
        cr.paint().unwrap();
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.rectangle(4.0, 0.0, 4.0, 4.0);
        cr.fill().unwrap();
        drop(cr);
        let mut s = s;
        blur_region(&mut s, 0, 0, 8, 4, 2).unwrap();
        let edge = pixel_at(&mut s, 3, 2).0;
        assert!(edge > 0 && edge < 255, "edge pixel should blend, got {edge}");
    }

    #[test]
    fn crop_returns_selected_size() {
        let s = filled(10, 8, 0.0, 0.5, 0.0);
        let mut c = crop_surface(&s, 2, 1, 5, 4).unwrap();
        assert_eq!((c.width(), c.height()), (5, 4));
        assert_eq!(pixel_at(&mut c, 0, 0), (0, 128, 0, 255));
    }

    #[test]
    fn selection_rect_normalises_backwards_drag() {
        assert_eq!(selection_rect((10.0, 8.0), (2.0, 3.0), 100, 100), (2, 3, 8, 5));
        assert_eq!(selection_rect((-5.0, -5.0), (200.0, 200.0), 50, 40), (0, 0, 50, 40));
    }

    #[test]
    fn stroke_renders_and_sticker_does_not_crash() {
        let mut s = filled(32, 32, 0.0, 0.0, 0.0);
        let cr = Context::new(&s).unwrap();
        let mut st = Stroke::new(ToolKind::Arrow, (1.0, 0.0, 0.0), 3.0, (2.0, 2.0));
        st.end = (28.0, 28.0);
        render_stroke(&cr, &st);
        let mut text = Stroke::new(ToolKind::Text, (1.0, 1.0, 1.0), 4.0, (2.0, 16.0));
        text.text = "Hi".into();
        render_stroke(&cr, &text);
        drop(cr);
        let mid = pixel_at(&mut s, 15, 15);
        assert!(mid.0 > 0, "arrow line should draw pixels");
    }

    #[test]
    fn clone_surface_copies_pixels() {
        let mut s = filled(4, 4, 0.0, 0.0, 1.0);
        let mut c = clone_surface(&s).unwrap();
        assert_eq!(pixel_at(&mut c, 2, 2), pixel_at(&mut s, 2, 2));
    }

    #[test]
    fn png_roundtrip() {
        let s = filled(3, 3, 1.0, 1.0, 0.0);
        let bytes = surface_to_png(&s).unwrap();
        assert!(bytes.starts_with(b"\x89PNG"));

        let path = std::env::temp_dir().join(format!("rtool-annotate-test-{}.png", std::process::id()));
        save_png(&s, &path).unwrap();
        let loaded = load_png(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!((loaded.width(), loaded.height()), (3, 3));
    }

}
