use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{COLORREF, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumFontFamiliesExW, GetStockObject, DEFAULT_CHARSET, HDC, HFONT, LOGFONTW, TEXTMETRICW,
};

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: usize,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[link(name = "gdiplus")]
unsafe extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut core::ffi::c_void,
    ) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateFromHDC(hdc: HDC, graphics: *mut *mut core::ffi::c_void) -> i32;
    fn GdipDeleteGraphics(graphics: *mut core::ffi::c_void) -> i32;
    fn GdipSetSmoothingMode(graphics: *mut core::ffi::c_void, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(graphics: *mut core::ffi::c_void, mode: i32) -> i32;
    fn GdipCreatePath(fill_mode: i32, path: *mut *mut core::ffi::c_void) -> i32;
    fn GdipDeletePath(path: *mut core::ffi::c_void) -> i32;
    fn GdipAddPathArc(
        path: *mut core::ffi::c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> i32;
    fn GdipClosePathFigure(path: *mut core::ffi::c_void) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut *mut core::ffi::c_void) -> i32;
    fn GdipDeleteBrush(brush: *mut core::ffi::c_void) -> i32;
    fn GdipFillPath(
        graphics: *mut core::ffi::c_void,
        brush: *mut core::ffi::c_void,
        path: *mut core::ffi::c_void,
    ) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut *mut core::ffi::c_void) -> i32;
    fn GdipDeletePen(pen: *mut core::ffi::c_void) -> i32;
    fn GdipDrawPath(
        graphics: *mut core::ffi::c_void,
        pen: *mut core::ffi::c_void,
        path: *mut core::ffi::c_void,
    ) -> i32;
    fn GdipFillEllipse(
        graphics: *mut core::ffi::c_void,
        brush: *mut core::ffi::c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> i32;
    fn GdipDrawEllipse(
        graphics: *mut core::ffi::c_void,
        pen: *mut core::ffi::c_void,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> i32;
}

const SMOOTHING_MODE_HIGH_QUALITY: i32 = 2;
const PIXEL_OFFSET_HIGH_QUALITY: i32 = 2;
const UNIT_PIXEL: i32 = 2;

/// Convert a Win32 `COLORREF` (`0x00BBGGRR`) plus alpha into GDI+ `ARGB` (`0xAARRGGBB`).
pub const fn argb(alpha: u8, color: COLORREF) -> u32 {
    let r = color & 0xff;
    let g = (color >> 8) & 0xff;
    let b = (color >> 16) & 0xff;
    ((alpha as u32) << 24) | (r << 16) | (g << 8) | b
}

pub struct GdiplusGuard {
    token: usize,
}

impl GdiplusGuard {
    pub fn init() -> Option<Self> {
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: 0,
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        let mut token = 0usize;
        // SAFETY: Standard Win32 GdiplusStartup with initialized v1 input struct.
        let status = unsafe { GdiplusStartup(&mut token, &input, null_mut()) };
        if status == 0 && token != 0 {
            Some(Self { token })
        } else {
            None
        }
    }
}

impl Drop for GdiplusGuard {
    fn drop(&mut self) {
        if self.token != 0 {
            // SAFETY: Matches successful GdiplusStartup token.
            unsafe { GdiplusShutdown(self.token) };
        }
    }
}

pub struct Canvas2d {
    gfx: *mut core::ffi::c_void,
}

impl Canvas2d {
    pub unsafe fn from_hdc(dc: HDC) -> Option<Self> {
        let mut gfx = null_mut();
        if GdipCreateFromHDC(dc, &mut gfx) != 0 || gfx.is_null() {
            return None;
        }
        GdipSetSmoothingMode(gfx, SMOOTHING_MODE_HIGH_QUALITY);
        GdipSetPixelOffsetMode(gfx, PIXEL_OFFSET_HIGH_QUALITY);
        Some(Self { gfx })
    }

    pub unsafe fn fill_round_rect(&self, r: RECT, radius: f32, color: u32) {
        let Some(path) = round_rect_path(r, radius) else {
            return;
        };
        let mut brush = null_mut();
        if GdipCreateSolidFill(color, &mut brush) == 0 && !brush.is_null() {
            GdipFillPath(self.gfx, brush, path);
            GdipDeleteBrush(brush);
        }
        GdipDeletePath(path);
    }

    pub unsafe fn stroke_round_rect(&self, r: RECT, radius: f32, width: f32, color: u32) {
        let inset = (width * 0.5 + 0.5).ceil() as i32;
        let inner = RECT {
            left: r.left + inset,
            top: r.top + inset,
            right: r.right - inset,
            bottom: r.bottom - inset,
        };
        let Some(path) = round_rect_path(inner, (radius - inset as f32).max(2.0)) else {
            return;
        };
        let mut pen = null_mut();
        if GdipCreatePen1(color, width, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
            GdipDrawPath(self.gfx, pen, path);
            GdipDeletePen(pen);
        }
        GdipDeletePath(path);
    }

    pub unsafe fn fill_circle(&self, x: f32, y: f32, diameter: f32, color: u32) {
        let mut brush = null_mut();
        if GdipCreateSolidFill(color, &mut brush) == 0 && !brush.is_null() {
            GdipFillEllipse(self.gfx, brush, x, y, diameter, diameter);
            GdipDeleteBrush(brush);
        }
    }

    pub unsafe fn stroke_circle(&self, x: f32, y: f32, diameter: f32, width: f32, color: u32) {
        let mut pen = null_mut();
        if GdipCreatePen1(color, width, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
            GdipDrawEllipse(self.gfx, pen, x, y, diameter, diameter);
            GdipDeletePen(pen);
        }
    }

    pub unsafe fn fill_line_pill(&self, x1: f32, y: f32, w: f32, h: f32, color: u32) {
        let r = RECT {
            left: x1.round() as i32,
            top: y.round() as i32,
            right: (x1 + w).round() as i32,
            bottom: (y + h).round() as i32,
        };
        self.fill_round_rect(r, h * 0.5, color);
    }
}

impl Drop for Canvas2d {
    fn drop(&mut self) {
        if !self.gfx.is_null() {
            // SAFETY: Valid GpGraphics pointer created by GdipCreateFromHDC.
            unsafe { GdipDeleteGraphics(self.gfx) };
        }
    }
}

unsafe fn round_rect_path(r: RECT, radius: f32) -> Option<*mut core::ffi::c_void> {
    let x = r.left as f32;
    let y = r.top as f32;
    let w = (r.right - r.left) as f32 - 1.0;
    let h = (r.bottom - r.top) as f32 - 1.0;
    if w <= 1.0 || h <= 1.0 {
        return None;
    }
    let rad = radius.min(w * 0.5).min(h * 0.5).max(0.5);
    let d = rad * 2.0;

    let mut path = null_mut();
    if GdipCreatePath(0, &mut path) != 0 || path.is_null() {
        return None;
    }
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    Some(path)
}

pub unsafe fn font_exists(dc: HDC, family: &[u16]) -> bool {
    unsafe extern "system" fn callback(
        _: *const LOGFONTW,
        _: *const TEXTMETRICW,
        _: u32,
        found: isize,
    ) -> i32 {
        *(found as *mut bool) = true;
        0
    }

    let mut lf = LOGFONTW {
        lfCharSet: DEFAULT_CHARSET,
        ..Default::default()
    };
    let copy_len = family.len().min(lf.lfFaceName.len() - 1);
    lf.lfFaceName[..copy_len].copy_from_slice(&family[..copy_len]);
    let mut found = false;
    EnumFontFamiliesExW(
        dc,
        &lf,
        Some(callback),
        (&mut found as *mut bool) as isize,
        0,
    );
    found
}

pub fn make_font_spec(height: i32, weight: i32, face: &[u16]) -> HFONT {
    // SAFETY: CreateFontW copies lfFaceName synchronously into GDI font object.
    unsafe {
        let mut buf = [0u16; 32];
        let n = face.len().min(31);
        buf[..n].copy_from_slice(&face[..n]);
        windows_sys::Win32::Graphics::Gdi::CreateFontW(
            height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            5, // CLEARTYPE_QUALITY
            0,
            buf.as_ptr(),
        )
    }
}

pub fn stock_null_font_fallback() -> HFONT {
    // SAFETY: GetStockObject(17 = DEFAULT_GUI_FONT) is a process-lifetime stock handle.
    unsafe { GetStockObject(17) as HFONT }
}
