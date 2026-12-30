use super::wide;
use std::ffi::c_void;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::{
        Dwm::{
            DWMWCP_ROUND, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
            DwmSetWindowAttribute,
        },
        Gdi::{
            BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BitBlt, CLEARTYPE_QUALITY, CreateCompatibleDC,
            CreateDIBSection, CreateFontW, DIB_RGB_COLORS, DEFAULT_CHARSET, DeleteDC, DeleteObject,
            DrawTextW, HDC, HGDIOBJ, SRCCOPY, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
        },
    },
};

#[derive(Clone, Copy, Debug)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn hex(rgb: u32) -> Self {
        Self {
            r: ((rgb >> 16) & 0xff) as u8,
            g: ((rgb >> 8) & 0xff) as u8,
            b: (rgb & 0xff) as u8,
            a: 255,
        }
    }

    pub const fn with_alpha(mut self, a: u8) -> Self {
        self.a = a;
        self
    }

    pub const fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }
}

pub fn apply_rounded_corners(hwnd: HWND) {
    let pref = DWMWCP_ROUND;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &pref as *const _ as *const c_void,
            size_of_val(&pref) as u32,
        );
    }
}

pub fn apply_immersive_dark_mode(hwnd: HWND, dark: bool) {
    let val: i32 = i32::from(dark);
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &val as *const _ as *const c_void,
            size_of_val(&val) as u32,
        );
    }
}

/// 32-bit BGRA DIB software surface with anti-aliased SDF primitives and ClearType text.
pub struct Surface {
    pub width: i32,
    pub height: i32,
    mem_dc: HDC,
    bitmap: HGDIOBJ,
    old_bitmap: HGDIOBJ,
    bits: *mut u8,
}

impl Surface {
    pub fn new(target_dc: HDC, width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = null_mut();
        unsafe {
            let mem_dc = CreateCompatibleDC(target_dc);
            if mem_dc.is_null() {
                return None;
            }
            let bitmap = CreateDIBSection(mem_dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(mem_dc);
                return None;
            }
            let old_bitmap = SelectObject(mem_dc, bitmap);
            Some(Self {
                width,
                height,
                mem_dc,
                bitmap,
                old_bitmap,
                bits: bits as *mut u8,
            })
        }
    }

    pub fn clear(&mut self, color: Rgba) {
        let pixel: [u8; 4] = [color.b, color.g, color.r, 255];
        let total = (self.width as usize) * (self.height as usize);
        let slice = unsafe { std::slice::from_raw_parts_mut(self.bits as *mut u32, total) };
        let packed = u32::from_ne_bytes(pixel);
        slice.fill(packed);
    }

    #[inline]
    fn blend_pixel(&mut self, x: i32, y: i32, color: Rgba, coverage: f32) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let alpha = (coverage.clamp(0.0, 1.0) * (color.a as f32 / 255.0)).clamp(0.0, 1.0);
        if alpha <= 0.002 {
            return;
        }
        let idx = ((y * self.width + x) * 4) as usize;
        unsafe {
            let dst = self.bits.add(idx);
            let inv = 1.0 - alpha;
            *dst = (*dst as f32 * inv + color.b as f32 * alpha + 0.5) as u8;
            *dst.add(1) = (*dst.add(1) as f32 * inv + color.g as f32 * alpha + 0.5) as u8;
            *dst.add(2) = (*dst.add(2) as f32 * inv + color.r as f32 * alpha + 0.5) as u8;
            *dst.add(3) = 255;
        }
    }

    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Rgba) {
        let x0 = (x - 1.5).floor().max(0.0) as i32;
        let y0 = (y - 1.5).floor().max(0.0) as i32;
        let x1 = (x + w + 1.5).ceil().min(self.width as f32) as i32;
        let y1 = (y + h + 1.5).ceil().min(self.height as f32) as i32;
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hw = w * 0.5 - radius;
        let hh = h * 0.5 - radius;

        for py in y0..y1 {
            let dy = (py as f32 + 0.5 - cy).abs() - hh;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5 - cx).abs() - hw;
                let dist = (dx.max(0.0).hypot(dy.max(0.0))) + dx.max(dy).min(0.0) - radius;
                let cov = 0.5 - dist;
                if cov > 0.0 {
                    self.blend_pixel(px, py, color, cov);
                }
            }
        }
    }

    pub fn stroke_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        thickness: f32,
        color: Rgba,
    ) {
        let pad = thickness + 2.0;
        let x0 = (x - pad).floor().max(0.0) as i32;
        let y0 = (y - pad).floor().max(0.0) as i32;
        let x1 = (x + w + pad).ceil().min(self.width as f32) as i32;
        let y1 = (y + h + pad).ceil().min(self.height as f32) as i32;
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hw = (w * 0.5 - radius).max(0.0);
        let hh = (h * 0.5 - radius).max(0.0);
        let half_t = thickness * 0.5;

        for py in y0..y1 {
            let dy = (py as f32 + 0.5 - cy).abs() - hh;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5 - cx).abs() - hw;
                let dist = ((dx.max(0.0).hypot(dy.max(0.0))) + dx.max(dy).min(0.0) - radius).abs();
                let cov = 0.5 - (dist - half_t);
                if cov > 0.0 {
                    self.blend_pixel(px, py, color, cov);
                }
            }
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Rgba) {
        let x0 = (cx - radius - 1.5).floor().max(0.0) as i32;
        let y0 = (cy - radius - 1.5).floor().max(0.0) as i32;
        let x1 = (cx + radius + 1.5).ceil().min(self.width as f32) as i32;
        let y1 = (cy + radius + 1.5).ceil().min(self.height as f32) as i32;

        for py in y0..y1 {
            let dy = py as f32 + 0.5 - cy;
            for px in x0..x1 {
                let dx = px as f32 + 0.5 - cx;
                let cov = 0.5 - (dx.hypot(dy) - radius);
                if cov > 0.0 {
                    self.blend_pixel(px, py, color, cov);
                }
            }
        }
    }

    /// Draws an anti-aliased ring arc starting from `start_deg` (where -90 = 12 o'clock)
    /// sweeping clockwise by `sweep_deg`, with true rounded endcaps.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_ring_arc(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        thickness: f32,
        start_deg: f32,
        sweep_deg: f32,
        color: Rgba,
    ) {
        if sweep_deg <= 0.01 {
            return;
        }
        let sweep = sweep_deg.min(360.0);
        let half_t = thickness * 0.5;
        let bound = radius + half_t + 2.0;
        let x0 = (cx - bound).floor().max(0.0) as i32;
        let y0 = (cy - bound).floor().max(0.0) as i32;
        let x1 = (cx + bound).ceil().min(self.width as f32) as i32;
        let y1 = (cy + bound).ceil().min(self.height as f32) as i32;

        let full_circle = sweep >= 359.95;
        let start_rad = start_deg.to_radians();
        let end_rad = (start_deg + sweep).to_radians();
        let sx = cx + radius * start_rad.cos();
        let sy = cy + radius * start_rad.sin();
        let ex = cx + radius * end_rad.cos();
        let ey = cy + radius * end_rad.sin();

        let tau = std::f32::consts::TAU;
        let norm_start = start_rad.rem_euclid(tau);
        let sweep_rad = sweep.to_radians();

        for py in y0..y1 {
            let dy = py as f32 + 0.5 - cy;
            for px in x0..x1 {
                let pxf = px as f32 + 0.5;
                let pyf = py as f32 + 0.5;
                let dx = pxf - cx;
                let r = dx.hypot(dy);
                let ring_dist = (r - radius).abs() - half_t;

                let cov = if full_circle {
                    0.5 - ring_dist
                } else {
                    let ang = dy.atan2(dx).rem_euclid(tau);
                    let rel = (ang - norm_start).rem_euclid(tau);
                    let dist = if rel <= sweep_rad {
                        ring_dist
                    } else {
                        let d_start = (pxf - sx).hypot(pyf - sy) - half_t;
                        let d_end = (pxf - ex).hypot(pyf - ey) - half_t;
                        d_start.min(d_end)
                    };
                    0.5 - dist
                };

                if cov > 0.0 {
                    self.blend_pixel(px, py, color, cov);
                }
            }
        }
    }

    /// Vector EyePause logo: open top ring cradling two rounded vertical pause bars.
    pub fn draw_eyepause_glyph(&mut self, cx: f32, cy: f32, size: f32, color: Rgba) {
        let radius = size * 0.39;
        let stroke = (size * 0.095).max(1.8);
        self.draw_ring_arc(cx, cy, radius, stroke, -56.0, 292.0, color);
        let bar_w = stroke * 0.94;
        let bar_h = radius * 0.78;
        let gap = radius * 0.34;
        let top_y = cy - bar_h * 0.48;
        self.fill_rounded_rect(
            cx - gap * 0.5 - bar_w,
            top_y,
            bar_w,
            bar_h,
            bar_w * 0.5,
            color,
        );
        self.fill_rounded_rect(cx + gap * 0.5, top_y, bar_w, bar_h, bar_w * 0.5, color);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &mut self,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        text: &str,
        px_size: i32,
        weight: i32,
        color: Rgba,
        flags: u32,
    ) {
        let mut rect = RECT {
            left,
            top,
            right,
            bottom,
        };
        let face = wide("Segoe UI Variable Text");
        unsafe {
            let mut font = CreateFontW(
                -px_size,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                face.as_ptr(),
            );
            if font.is_null() {
                font = CreateFontW(
                    -px_size,
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as u32,
                    0,
                    0,
                    CLEARTYPE_QUALITY as u32,
                    0,
                    wide("Segoe UI").as_ptr(),
                );
            }
            let old = SelectObject(self.mem_dc, font);
            SetBkMode(self.mem_dc, TRANSPARENT as i32);
            SetTextColor(self.mem_dc, color.to_colorref());
            let mut w = wide(text);
            DrawTextW(self.mem_dc, w.as_mut_ptr(), -1, &mut rect, flags);
            SelectObject(self.mem_dc, old);
            DeleteObject(font);
        }
    }

    pub fn present(&self, target_dc: HDC) {
        unsafe {
            BitBlt(
                target_dc,
                0,
                0,
                self.width,
                self.height,
                self.mem_dc,
                0,
                0,
                SRCCOPY,
            );
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mem_dc, self.old_bitmap);
            DeleteObject(self.bitmap);
            DeleteDC(self.mem_dc);
        }
    }
}
