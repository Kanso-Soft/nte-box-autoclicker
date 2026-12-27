use std::cell::Cell;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use windows_sys::core::PCWSTR;
use windows_sys::w;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, EM_SETREADONLY, ODS_DISABLED, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED,
    ODT_BUTTON, WM_MOUSELEAVE,
};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::gfx::{argb, font_exists, make_font_spec, stock_null_font_fallback, Canvas2d};
use crate::i18n::Lang;
use crate::model::{AppConfig, ClickType, CursorMode, Hotkey, MouseButton, RepeatMode};
use crate::wide;

pub const CLIENT_WIDTH: i32 = 540;
pub const CLIENT_HEIGHT: i32 = 602;

// Header & top controls
pub const ID_HEADING: i32 = 101;
pub const ID_SUBTITLE: i32 = 102;
pub const ID_LANG_EN: i32 = 103;
pub const ID_LANG_UK: i32 = 104;
pub const ID_LANG_RU: i32 = 105;

// Click interval
pub const ID_SEC_INTERVAL: i32 = 110;
pub const ID_INTERVAL_SUMMARY: i32 = 111;
pub const ID_EDIT_HOURS: i32 = 112;
pub const ID_EDIT_MINS: i32 = 113;
pub const ID_EDIT_SECS: i32 = 114;
pub const ID_EDIT_MS: i32 = 115;
pub const ID_LBL_HOURS: i32 = 116;
pub const ID_LBL_MINS: i32 = 117;
pub const ID_LBL_SECS: i32 = 118;
pub const ID_LBL_MS: i32 = 119;

// Click options
pub const ID_SEC_OPTIONS: i32 = 120;
pub const ID_BTN_LEFT: i32 = 121;
pub const ID_BTN_RIGHT: i32 = 122;
pub const ID_BTN_MIDDLE: i32 = 123;
pub const ID_TYPE_SINGLE: i32 = 124;
pub const ID_TYPE_DOUBLE: i32 = 125;

// Click repeat
pub const ID_SEC_REPEAT: i32 = 130;
pub const ID_RDO_REPEAT_COUNT: i32 = 131;
pub const ID_EDIT_REPEAT: i32 = 132;
pub const ID_LBL_TIMES: i32 = 133;
pub const ID_RDO_REPEAT_UNTIL: i32 = 134;

// Cursor position
pub const ID_SEC_CURSOR: i32 = 140;
pub const ID_RDO_CURSOR_CURRENT: i32 = 141;
pub const ID_RDO_CURSOR_FIXED: i32 = 142;
pub const ID_BTN_PICK: i32 = 143;
pub const ID_LBL_X: i32 = 144;
pub const ID_EDIT_X: i32 = 145;
pub const ID_LBL_Y: i32 = 146;
pub const ID_EDIT_Y: i32 = 147;

// Actions & Status
pub const ID_BTN_START: i32 = 150;
pub const ID_BTN_STOP: i32 = 151;
pub const ID_BTN_HOTKEY: i32 = 152;
pub const ID_BTN_TOPMOST: i32 = 153;
pub const ID_BTN_RESET_HOTKEY: i32 = 154;
pub const ID_PHASE_TITLE: i32 = 160;
pub const ID_TALLY: i32 = 161;
pub const ID_STATUS_DETAIL: i32 = 162;

// NTE BOX Matte Luma & Filled Tonal Palette (zero decorative borders)
const CANVAS: COLORREF = rgb(7, 9, 14);
const SURFACE: COLORREF = rgb(16, 21, 33);
const SURFACE_RAISED: COLORREF = rgb(24, 32, 49);
const SURFACE_HOVER: COLORREF = rgb(32, 43, 66);
const SURFACE_PRESS: COLORREF = rgb(19, 25, 39);
const TRACK: COLORREF = rgb(10, 14, 23);
const WELL: COLORREF = rgb(9, 12, 20);
const WELL_DISABLED: COLORREF = rgb(13, 17, 28);
const ROW_ACTIVE: COLORREF = rgb(20, 38, 56);
const ROW_ACTIVE_HOVER: COLORREF = rgb(25, 48, 70);

// Filled Tonal Accent Tokens (calm tinted fill + luminous foreground text)
const TONAL_CYAN: COLORREF = rgb(14, 46, 66);
const TONAL_CYAN_HOVER: COLORREF = rgb(19, 60, 86);
const TONAL_CYAN_PRESS: COLORREF = rgb(11, 35, 51);
const TONAL_ROSE: COLORREF = rgb(54, 21, 30);
const TONAL_ROSE_HOVER: COLORREF = rgb(72, 27, 39);
const TONAL_AMBER: COLORREF = rgb(46, 33, 12);

// Text & Semantic Foregrounds (>= 4.5:1 WCAG AA against dark surfaces)
const TEXT: COLORREF = rgb(241, 245, 249);
const SECONDARY: COLORREF = rgb(180, 194, 214);
const MUTED: COLORREF = rgb(120, 134, 158);
const DISABLED_BG: COLORREF = rgb(20, 26, 40);
const CYAN: COLORREF = rgb(56, 189, 248);
const CYAN_LIGHT: COLORREF = rgb(125, 211, 252);
const MINT: COLORREF = rgb(110, 231, 183);
const AMBER: COLORREF = rgb(251, 191, 36);
const ROSE_TEXT: COLORREF = rgb(253, 164, 175);
const SWITCH_OFF: COLORREF = rgb(44, 56, 80);
const SWITCH_KNOB_OFF: COLORREF = rgb(164, 178, 198);

const fn rgb(red: u32, green: u32, blue: u32) -> COLORREF {
    red | (green << 8) | (blue << 16)
}

const WELLS: [([i32; 4], i32); 7] = [
    ([38, 120, 62, 34], ID_EDIT_HOURS),
    ([150, 120, 62, 34], ID_EDIT_MINS),
    ([262, 120, 62, 34], ID_EDIT_SECS),
    ([374, 120, 86, 34], ID_EDIT_MS),
    ([394, 220, 66, 34], ID_EDIT_REPEAT),
    ([368, 358, 56, 34], ID_EDIT_X),
    ([446, 358, 56, 34], ID_EDIT_Y),
];

const CARDS: [[i32; 4]; 5] = [
    [22, 82, 496, 88],
    [22, 182, 242, 128],
    [276, 182, 242, 128],
    [22, 322, 496, 86],
    [22, 514, 496, 70],
];

const SEGMENT_TRACKS: [[i32; 4]; 3] = [
    [392, 26, 126, 32], // Language segmented track in header
    [38, 220, 210, 34], // Mouse button track
    [38, 262, 210, 34], // Click type track
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Running,
    Capture,
    Picking,
    Stopped,
    Done,
    Warning,
}

impl Phase {
    pub fn title(self, lang: Lang) -> &'static str {
        let s = lang.strings();
        match self {
            Self::Ready => s.phase_ready,
            Self::Running => s.phase_running,
            Self::Capture => s.phase_capture,
            Self::Picking => s.phase_picking,
            Self::Stopped => s.phase_stopped,
            Self::Done => s.phase_done,
            Self::Warning => s.phase_warning,
        }
    }

    pub const fn color(self) -> COLORREF {
        match self {
            Self::Ready | Self::Stopped => MUTED,
            Self::Running => MINT,
            Self::Capture | Self::Picking | Self::Warning => AMBER,
            Self::Done => CYAN,
        }
    }
}

#[derive(Clone, Copy)]
enum FontRole {
    Title,
    Section,
    Label,
    Body,
    Value,
}

#[derive(Clone, Copy)]
struct VisualState {
    config: AppConfig,
    running: bool,
    capturing_hotkey: bool,
    phase: Phase,
    sent: u32,
    total: u32,
}

impl Default for VisualState {
    fn default() -> Self {
        Self {
            config: AppConfig::with_detected_lang(),
            running: false,
            capturing_hotkey: false,
            phase: Phase::Ready,
            sent: 0,
            total: 0,
        }
    }
}

thread_local! {
    static DPI: Cell<u32> = const { Cell::new(96) };
    static HOVER: Cell<HWND> = const { Cell::new(null_mut()) };
    static FONTS: Cell<[HFONT; 5]> = const { Cell::new([null_mut(); 5]) };
    static BADGE_ICON: Cell<HICON> = const { Cell::new(null_mut()) };
    static VISUAL: Cell<VisualState> = Cell::new(VisualState::default());
}

struct ControlSpec {
    class: PCWSTR,
    id: i32,
    style: u32,
    bounds: [i32; 4],
    font: FontRole,
    owner_draw: bool,
}

fn control_specs() -> Vec<ControlSpec> {
    const SS_LEFT: u32 = 0x0000;
    const SS_RIGHT: u32 = 0x0002;
    const SS_NOPREFIX: u32 = 0x0080;

    let lbl = SS_LEFT | SS_NOPREFIX;
    let lbl_right = SS_RIGHT | SS_NOPREFIX;
    let btn = (BS_OWNERDRAW as u32) | WS_TABSTOP;
    let edit_num = (ES_CENTER as u32) | (ES_NUMBER as u32) | (ES_AUTOHSCROLL as u32) | WS_TABSTOP;
    let edit_signed = (ES_CENTER as u32) | (ES_AUTOHSCROLL as u32) | WS_TABSTOP;

    vec![
        // Header (clean title + segmented language track; zero hotkey echo)
        ControlSpec {
            class: w!("STATIC"),
            id: ID_HEADING,
            style: lbl,
            bounds: [76, 19, 280, 26],
            font: FontRole::Title,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("STATIC"),
            id: ID_SUBTITLE,
            style: lbl,
            bounds: [76, 46, 290, 18],
            font: FontRole::Body,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_LANG_EN,
            style: btn,
            bounds: [395, 29, 38, 26],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_LANG_UK,
            style: btn,
            bounds: [436, 29, 38, 26],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_LANG_RU,
            style: btn,
            bounds: [477, 29, 38, 26],
            font: FontRole::Body,
            owner_draw: true,
        },
        // Card 1: Click interval
        ControlSpec {
            class: w!("STATIC"),
            id: ID_SEC_INTERVAL,
            style: lbl,
            bounds: [38, 93, 240, 20],
            font: FontRole::Section,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("STATIC"),
            id: ID_INTERVAL_SUMMARY,
            style: lbl_right,
            bounds: [286, 94, 216, 18],
            font: FontRole::Body,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("EDIT"),
            id: ID_EDIT_HOURS,
            style: edit_num,
            bounds: [43, 126, 52, 22],
            font: FontRole::Value,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("STATIC"),
            id: ID_LBL_HOURS,
            style: lbl,
            bounds: [104, 127, 40, 20],
            font: FontRole::Body,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("EDIT"),
            id: ID_EDIT_MINS,
            style: edit_num,
            bounds: [155, 126, 52, 22],
            font: FontRole::Value,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("STATIC"),
            id: ID_LBL_MINS,
            style: lbl,
            bounds: [216, 127, 40, 20],
            font: FontRole::Body,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("EDIT"),
            id: ID_EDIT_SECS,
            style: edit_num,
            bounds: [267, 126, 52, 22],
            font: FontRole::Value,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("STATIC"),
            id: ID_LBL_SECS,
            style: lbl,
            bounds: [328, 127, 40, 20],
            font: FontRole::Body,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("EDIT"),
            id: ID_EDIT_MS,
            style: edit_num,
            bounds: [379, 126, 76, 22],
            font: FontRole::Value,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("STATIC"),
            id: ID_LBL_MS,
            style: lbl,
            bounds: [464, 127, 40, 20],
            font: FontRole::Body,
            owner_draw: false,
        },
        // Card 2 Left: Click options (unified borderless segmented tracks)
        ControlSpec {
            class: w!("STATIC"),
            id: ID_SEC_OPTIONS,
            style: lbl,
            bounds: [38, 193, 210, 20],
            font: FontRole::Section,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_BTN_LEFT,
            style: btn,
            bounds: [41, 223, 66, 28],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_BTN_RIGHT,
            style: btn,
            bounds: [110, 223, 66, 28],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_BTN_MIDDLE,
            style: btn,
            bounds: [179, 223, 66, 28],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_TYPE_SINGLE,
            style: btn,
            bounds: [41, 265, 100, 28],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_TYPE_DOUBLE,
            style: btn,
            bounds: [145, 265, 100, 28],
            font: FontRole::Body,
            owner_draw: true,
        },
        // Card 2 Right: Click repeat
        ControlSpec {
            class: w!("STATIC"),
            id: ID_SEC_REPEAT,
            style: lbl,
            bounds: [292, 193, 210, 20],
            font: FontRole::Section,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_RDO_REPEAT_COUNT,
            style: btn,
            bounds: [292, 220, 96, 34],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("EDIT"),
            id: ID_EDIT_REPEAT,
            style: edit_num,
            bounds: [399, 226, 56, 22],
            font: FontRole::Value,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("STATIC"),
            id: ID_LBL_TIMES,
            style: lbl,
            bounds: [466, 227, 38, 20],
            font: FontRole::Body,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_RDO_REPEAT_UNTIL,
            style: btn,
            bounds: [292, 262, 210, 34],
            font: FontRole::Body,
            owner_draw: true,
        },
        // Card 3: Cursor position
        ControlSpec {
            class: w!("STATIC"),
            id: ID_SEC_CURSOR,
            style: lbl,
            bounds: [38, 333, 240, 20],
            font: FontRole::Section,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_RDO_CURSOR_CURRENT,
            style: btn,
            bounds: [38, 358, 134, 34],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_RDO_CURSOR_FIXED,
            style: btn,
            bounds: [176, 358, 86, 34],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_BTN_PICK,
            style: btn,
            bounds: [268, 358, 78, 34],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("STATIC"),
            id: ID_LBL_X,
            style: lbl_right,
            bounds: [352, 365, 12, 20],
            font: FontRole::Body,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("EDIT"),
            id: ID_EDIT_X,
            style: edit_signed,
            bounds: [372, 364, 48, 22],
            font: FontRole::Value,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("STATIC"),
            id: ID_LBL_Y,
            style: lbl_right,
            bounds: [430, 365, 12, 20],
            font: FontRole::Body,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("EDIT"),
            id: ID_EDIT_Y,
            style: edit_signed,
            bounds: [450, 364, 48, 22],
            font: FontRole::Value,
            owner_draw: false,
        },
        // Action grid (Filled Tonal primary + secondary utility bar + Fluent toggle)
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_BTN_START,
            style: btn,
            bounds: [22, 420, 242, 42],
            font: FontRole::Label,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_BTN_STOP,
            style: btn | WS_DISABLED,
            bounds: [276, 420, 242, 42],
            font: FontRole::Label,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_BTN_HOTKEY,
            style: btn,
            bounds: [22, 468, 150, 36],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_BTN_RESET_HOTKEY,
            style: btn,
            bounds: [178, 468, 86, 36],
            font: FontRole::Body,
            owner_draw: true,
        },
        ControlSpec {
            class: w!("BUTTON"),
            id: ID_BTN_TOPMOST,
            style: btn,
            bounds: [276, 468, 242, 36],
            font: FontRole::Body,
            owner_draw: true,
        },
        // Status strip
        ControlSpec {
            class: w!("STATIC"),
            id: ID_PHASE_TITLE,
            style: lbl,
            bounds: [54, 524, 300, 20],
            font: FontRole::Label,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("STATIC"),
            id: ID_TALLY,
            style: lbl_right,
            bounds: [360, 524, 142, 20],
            font: FontRole::Value,
            owner_draw: false,
        },
        ControlSpec {
            class: w!("STATIC"),
            id: ID_STATUS_DETAIL,
            style: lbl,
            bounds: [38, 548, 464, 18],
            font: FontRole::Body,
            owner_draw: false,
        },
    ]
}

pub fn scale(value: i32) -> i32 {
    let dpi = DPI.get() as i32;
    if value >= 0 {
        (value * dpi + 48) / 96
    } else {
        (value * dpi - 48) / 96
    }
}

fn rect([x, y, w, h]: [i32; 4]) -> RECT {
    RECT {
        left: scale(x),
        top: scale(y),
        right: scale(x + w),
        bottom: scale(y + h),
    }
}

pub unsafe fn load_window_icons() -> (HICON, HICON) {
    let instance = GetModuleHandleW(null());
    let big_w = GetSystemMetrics(SM_CXICON).max(32);
    let big_h = GetSystemMetrics(SM_CYICON).max(32);
    let small_w = GetSystemMetrics(SM_CXSMICON).max(16);
    let small_h = GetSystemMetrics(SM_CYSMICON).max(16);

    let big = LoadImageW(
        instance,
        1usize as PCWSTR,
        IMAGE_ICON,
        big_w,
        big_h,
        LR_DEFAULTCOLOR,
    ) as HICON;
    let small = LoadImageW(
        instance,
        1usize as PCWSTR,
        IMAGE_ICON,
        small_w,
        small_h,
        LR_DEFAULTCOLOR,
    ) as HICON;
    (big, small)
}

unsafe fn reload_badge_icon() {
    let old = BADGE_ICON.replace(null_mut());
    if !old.is_null() {
        DestroyIcon(old);
    }
    let instance = GetModuleHandleW(null());
    let size = scale(42).max(32);
    let icon = LoadImageW(
        instance,
        1usize as PCWSTR,
        IMAGE_ICON,
        size,
        size,
        LR_DEFAULTCOLOR,
    ) as HICON;
    BADGE_ICON.set(icon);
}

pub unsafe fn create(hwnd: HWND, config: &AppConfig) -> bool {
    let enable_dark: i32 = 1;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
        (&enable_dark as *const i32).cast(),
        size_of::<i32>() as u32,
    );

    let instance = GetModuleHandleW(null());
    for spec in control_specs() {
        let child = CreateWindowExW(
            0,
            spec.class,
            w!(""),
            WS_CHILD | WS_VISIBLE | spec.style,
            0,
            0,
            0,
            0,
            hwnd,
            spec.id as usize as _,
            instance,
            null(),
        );
        if child.is_null() {
            return false;
        }
        if spec.owner_draw {
            SetWindowSubclass(child, Some(button_subclass), 1, 0);
        }
    }

    let dpi = GetDpiForWindow(hwnd).max(96);
    layout(hwnd, dpi, None);
    apply_topmost(hwnd, config.topmost);
    populate_inputs(hwnd, config);
    sync_state(hwnd, config, false, false, Phase::Ready, 0, 0, None);
    SendMessageW(
        hwnd,
        WM_CHANGEUISTATE,
        (UIS_SET | (UISF_HIDEFOCUS << 16)) as usize,
        0,
    );
    SetFocus(GetDlgItem(hwnd, ID_EDIT_MS));
    true
}

pub unsafe fn apply_topmost(hwnd: HWND, topmost: bool) {
    let after = if topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    SetWindowPos(
        hwnd,
        after,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );
}

pub unsafe fn layout(hwnd: HWND, dpi: u32, position: Option<POINT>) {
    DPI.set(dpi);
    let mut frame = rect([0, 0, CLIENT_WIDTH, CLIENT_HEIGHT]);
    AdjustWindowRectExForDpi(
        &mut frame,
        GetWindowLongW(hwnd, GWL_STYLE) as u32,
        0,
        GetWindowLongW(hwnd, GWL_EXSTYLE) as u32,
        dpi,
    );
    let origin = position.unwrap_or_default();
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | if position.is_none() { SWP_NOMOVE } else { 0 };
    SetWindowPos(
        hwnd,
        null_mut(),
        origin.x,
        origin.y,
        frame.right - frame.left,
        frame.bottom - frame.top,
        flags,
    );

    let dc = GetDC(hwnd);
    let var_display = wide("Segoe UI Variable Display");
    let var_text = wide("Segoe UI Variable Text");
    let fallback = wide("Segoe UI");

    let (title_face, body_face) = if !dc.is_null() && font_exists(dc, &var_text) {
        let disp = if font_exists(dc, &var_display) {
            var_display
        } else {
            var_text.clone()
        };
        (disp, var_text)
    } else {
        (fallback.clone(), fallback)
    };
    if !dc.is_null() {
        ReleaseDC(hwnd, dc);
    }

    let fonts = [
        make_font_spec(scale(-21), 600, &title_face),
        make_font_spec(scale(-14), 600, &body_face),
        make_font_spec(scale(-14), 600, &body_face),
        make_font_spec(scale(-13), 400, &body_face),
        make_font_spec(scale(-15), 600, &body_face),
    ];
    delete_fonts(FONTS.replace(fonts));
    reload_badge_icon();

    for spec in control_specs() {
        let child = GetDlgItem(hwnd, spec.id);
        let bounds = rect(spec.bounds);
        MoveWindow(
            child,
            bounds.left,
            bounds.top,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
            0,
        );
        let hfont = fonts[spec.font as usize];
        let applied = if hfont.is_null() {
            stock_null_font_fallback()
        } else {
            hfont
        };
        SendMessageW(child, WM_SETFONT, applied as usize, 1);
    }

    InvalidateRect(hwnd, null(), 1);
}

unsafe fn delete_fonts(fonts: [HFONT; 5]) {
    for f in fonts {
        if !f.is_null() {
            DeleteObject(f);
        }
    }
}

pub unsafe fn destroy() {
    delete_fonts(FONTS.replace([null_mut(); 5]));
    let badge = BADGE_ICON.replace(null_mut());
    if !badge.is_null() {
        DestroyIcon(badge);
    }
}

pub unsafe fn populate_inputs(hwnd: HWND, cfg: &AppConfig) {
    SetDlgItemTextW(
        hwnd,
        ID_EDIT_HOURS,
        wide(&cfg.interval.hours.to_string()).as_ptr(),
    );
    SetDlgItemTextW(
        hwnd,
        ID_EDIT_MINS,
        wide(&cfg.interval.mins.to_string()).as_ptr(),
    );
    SetDlgItemTextW(
        hwnd,
        ID_EDIT_SECS,
        wide(&cfg.interval.secs.to_string()).as_ptr(),
    );
    SetDlgItemTextW(
        hwnd,
        ID_EDIT_MS,
        wide(&cfg.interval.ms.to_string()).as_ptr(),
    );
    SetDlgItemTextW(
        hwnd,
        ID_EDIT_REPEAT,
        wide(&cfg.repeat_count.to_string()).as_ptr(),
    );
    SetDlgItemTextW(hwnd, ID_EDIT_X, wide(&cfg.fixed_x.to_string()).as_ptr());
    SetDlgItemTextW(hwnd, ID_EDIT_Y, wide(&cfg.fixed_y.to_string()).as_ptr());
}

pub unsafe fn populate_coords(hwnd: HWND, x: i32, y: i32) {
    SetDlgItemTextW(hwnd, ID_EDIT_X, wide(&x.to_string()).as_ptr());
    SetDlgItemTextW(hwnd, ID_EDIT_Y, wide(&y.to_string()).as_ptr());
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn sync_state(
    hwnd: HWND,
    cfg: &AppConfig,
    running: bool,
    capturing_hotkey: bool,
    phase: Phase,
    sent: u32,
    total: u32,
    custom_detail: Option<&str>,
) {
    let s = cfg.lang.strings();
    let hotkey = cfg.hotkey.format_label();

    VISUAL.set(VisualState {
        config: *cfg,
        running,
        capturing_hotkey,
        phase,
        sent,
        total,
    });

    SetWindowTextW(hwnd, wide(s.window_title).as_ptr());
    SetDlgItemTextW(hwnd, ID_HEADING, wide(s.heading).as_ptr());
    SetDlgItemTextW(hwnd, ID_SUBTITLE, wide(s.subtitle).as_ptr());
    SetDlgItemTextW(hwnd, ID_LANG_EN, wide(Lang::En.pill_label()).as_ptr());
    SetDlgItemTextW(hwnd, ID_LANG_UK, wide(Lang::Uk.pill_label()).as_ptr());
    SetDlgItemTextW(hwnd, ID_LANG_RU, wide(Lang::Ru.pill_label()).as_ptr());

    SetDlgItemTextW(hwnd, ID_SEC_INTERVAL, wide(s.sec_interval).as_ptr());
    update_interval_summary(hwnd, cfg);
    SetDlgItemTextW(hwnd, ID_LBL_HOURS, wide(s.unit_hours).as_ptr());
    SetDlgItemTextW(hwnd, ID_LBL_MINS, wide(s.unit_mins).as_ptr());
    SetDlgItemTextW(hwnd, ID_LBL_SECS, wide(s.unit_secs).as_ptr());
    SetDlgItemTextW(hwnd, ID_LBL_MS, wide(s.unit_ms).as_ptr());

    SetDlgItemTextW(hwnd, ID_SEC_OPTIONS, wide(s.sec_options).as_ptr());
    SetDlgItemTextW(hwnd, ID_BTN_LEFT, wide(s.btn_left).as_ptr());
    SetDlgItemTextW(hwnd, ID_BTN_RIGHT, wide(s.btn_right).as_ptr());
    SetDlgItemTextW(hwnd, ID_BTN_MIDDLE, wide(s.btn_middle).as_ptr());
    SetDlgItemTextW(hwnd, ID_TYPE_SINGLE, wide(s.type_single).as_ptr());
    SetDlgItemTextW(hwnd, ID_TYPE_DOUBLE, wide(s.type_double).as_ptr());

    SetDlgItemTextW(hwnd, ID_SEC_REPEAT, wide(s.sec_repeat).as_ptr());
    SetDlgItemTextW(hwnd, ID_RDO_REPEAT_COUNT, wide(s.repeat_count).as_ptr());
    SetDlgItemTextW(hwnd, ID_LBL_TIMES, wide(s.repeat_times).as_ptr());
    SetDlgItemTextW(hwnd, ID_RDO_REPEAT_UNTIL, wide(s.repeat_until).as_ptr());

    SetDlgItemTextW(hwnd, ID_SEC_CURSOR, wide(s.sec_cursor).as_ptr());
    SetDlgItemTextW(hwnd, ID_RDO_CURSOR_CURRENT, wide(s.cursor_current).as_ptr());
    SetDlgItemTextW(hwnd, ID_RDO_CURSOR_FIXED, wide(s.cursor_fixed).as_ptr());
    SetDlgItemTextW(hwnd, ID_BTN_PICK, wide(s.pick_btn).as_ptr());
    SetDlgItemTextW(hwnd, ID_LBL_X, wide("X").as_ptr());
    SetDlgItemTextW(hwnd, ID_LBL_Y, wide("Y").as_ptr());

    SetDlgItemTextW(
        hwnd,
        ID_BTN_START,
        wide(&format!("{} ({hotkey})", s.start_btn)).as_ptr(),
    );
    SetDlgItemTextW(
        hwnd,
        ID_BTN_STOP,
        wide(&format!("{} ({hotkey})", s.stop_btn)).as_ptr(),
    );
    let hotkey_text = if capturing_hotkey {
        s.hotkey_listen.to_owned()
    } else {
        format!("{}: {hotkey}", s.hotkey_btn)
    };
    SetDlgItemTextW(hwnd, ID_BTN_HOTKEY, wide(&hotkey_text).as_ptr());
    SetDlgItemTextW(hwnd, ID_BTN_RESET_HOTKEY, wide(s.hotkey_reset_btn).as_ptr());
    SetDlgItemTextW(hwnd, ID_BTN_TOPMOST, wide(s.topmost_label).as_ptr());

    let enable_edit = |id: i32, editable: bool| {
        let child = GetDlgItem(hwnd, id);
        SendMessageW(child, EM_SETREADONLY, usize::from(!editable), 0);
    };
    let interval_ok = !running && !capturing_hotkey;
    enable_edit(ID_EDIT_HOURS, interval_ok);
    enable_edit(ID_EDIT_MINS, interval_ok);
    enable_edit(ID_EDIT_SECS, interval_ok);
    enable_edit(ID_EDIT_MS, interval_ok);
    enable_edit(
        ID_EDIT_REPEAT,
        interval_ok && matches!(cfg.repeat_mode, RepeatMode::Count(_)),
    );
    enable_edit(
        ID_EDIT_X,
        interval_ok && cfg.cursor_mode == CursorMode::Fixed,
    );
    enable_edit(
        ID_EDIT_Y,
        interval_ok && cfg.cursor_mode == CursorMode::Fixed,
    );

    for id in [
        ID_BTN_LEFT,
        ID_BTN_RIGHT,
        ID_BTN_MIDDLE,
        ID_TYPE_SINGLE,
        ID_TYPE_DOUBLE,
        ID_RDO_REPEAT_COUNT,
        ID_RDO_REPEAT_UNTIL,
        ID_RDO_CURSOR_CURRENT,
        ID_RDO_CURSOR_FIXED,
        ID_BTN_PICK,
        ID_BTN_HOTKEY,
        ID_LANG_EN,
        ID_LANG_UK,
        ID_LANG_RU,
    ] {
        EnableWindow(GetDlgItem(hwnd, id), i32::from(!running));
    }

    EnableWindow(
        GetDlgItem(hwnd, ID_BTN_START),
        i32::from(!running && !capturing_hotkey),
    );
    EnableWindow(GetDlgItem(hwnd, ID_BTN_STOP), i32::from(running));
    EnableWindow(
        GetDlgItem(hwnd, ID_BTN_RESET_HOTKEY),
        i32::from(!running && cfg.hotkey != Hotkey::default()),
    );
    EnableWindow(GetDlgItem(hwnd, ID_BTN_TOPMOST), 1);

    let default_detail = default_detail_text(cfg, phase);
    let detail = custom_detail.unwrap_or(&default_detail);
    SetDlgItemTextW(hwnd, ID_PHASE_TITLE, wide(phase.title(cfg.lang)).as_ptr());
    SetDlgItemTextW(hwnd, ID_STATUS_DETAIL, wide(detail).as_ptr());
    update_tally_text(hwnd, sent, total, running);

    InvalidateRect(hwnd, null(), 0);
}

pub unsafe fn update_interval_summary(hwnd: HWND, cfg: &AppConfig) {
    let summary = cfg.interval.format_summary(cfg.lang);
    SetDlgItemTextW(hwnd, ID_INTERVAL_SUMMARY, wide(&summary).as_ptr());
}

pub unsafe fn update_progress(hwnd: HWND, sent: u32) {
    let mut vs = VISUAL.get();
    vs.sent = sent;
    VISUAL.set(vs);
    update_tally_text(hwnd, sent, vs.total, vs.running);
    let bar = rect([36, 570, 468, 8]);
    InvalidateRect(hwnd, &bar, 0);
}

unsafe fn update_tally_text(hwnd: HWND, sent: u32, total: u32, running: bool) {
    let text = if total > 0 && (running || sent > 0) {
        format!("{sent} / {total}")
    } else if sent > 0 || running {
        format!("{sent}")
    } else {
        String::new()
    };
    SetDlgItemTextW(hwnd, ID_TALLY, wide(&text).as_ptr());
}

fn default_detail_text(cfg: &AppConfig, phase: Phase) -> String {
    let s = cfg.lang.strings();
    let hk = cfg.hotkey.format_label();
    match phase {
        Phase::Ready => format!("{} {hk}.", s.ready_detail_prefix),
        Phase::Running => match cfg.cursor_mode {
            CursorMode::Current => s.running_current_detail.to_owned(),
            CursorMode::Fixed => format!(
                "{} ({}, {}).",
                s.running_fixed_detail, cfg.fixed_x, cfg.fixed_y
            ),
        },
        Phase::Capture => s.capture_detail.to_owned(),
        Phase::Picking => s.picking_detail.to_owned(),
        Phase::Stopped => s.stopped_detail.to_owned(),
        Phase::Done => s.done_detail.to_owned(),
        Phase::Warning => s.invalid_number_detail.to_owned(),
    }
}

pub unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    if dc.is_null() {
        return;
    }

    let mut client = RECT::default();
    GetClientRect(hwnd, &mut client);
    let cw = (client.right - client.left).max(1);
    let ch = (client.bottom - client.top).max(1);

    // Offscreen double-buffered render avoids flicker and ensures crisp GDI+ antialiasing.
    let mem_dc = CreateCompatibleDC(dc);
    let mem_bmp = CreateCompatibleBitmap(dc, cw, ch);
    let old_bmp = if !mem_dc.is_null() && !mem_bmp.is_null() {
        SelectObject(mem_dc, mem_bmp)
    } else {
        null_mut()
    };
    let target_dc = if !old_bmp.is_null() { mem_dc } else { dc };

    paint_scene(hwnd, target_dc, client);

    if !old_bmp.is_null() {
        BitBlt(dc, 0, 0, cw, ch, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
    }
    if !mem_bmp.is_null() {
        DeleteObject(mem_bmp);
    }
    if !mem_dc.is_null() {
        DeleteDC(mem_dc);
    }

    EndPaint(hwnd, &ps);
}

unsafe fn paint_scene(hwnd: HWND, dc: HDC, client: RECT) {
    let vs = VISUAL.get();
    let bg_brush = GetStockObject(DC_BRUSH);
    SetDCBrushColor(dc, CANVAS);
    FillRect(dc, &client, bg_brush);

    if let Some(g) = Canvas2d::from_hdc(dc) {
        let card_r = scale(14) as f32;
        for card in CARDS {
            g.fill_round_rect(rect(card), card_r, argb(255, SURFACE));
        }

        // Smooth borderless track containers behind segmented controls
        let track_r = scale(10) as f32;
        for track in SEGMENT_TRACKS {
            g.fill_round_rect(rect(track), track_r, argb(255, TRACK));
        }

        // Crisp borderless input wells with subtle WinUI bottom focus bar
        let focus_hwnd = GetFocus();
        let well_r = scale(9) as f32;
        for (bounds, id) in WELLS {
            let edit_hwnd = GetDlgItem(hwnd, id);
            let readonly = GetWindowLongW(edit_hwnd, GWL_STYLE) & ES_READONLY != 0;
            let is_focused = focus_hwnd == edit_hwnd && !readonly;
            let box_rect = rect(bounds);
            let fill = if readonly { WELL_DISABLED } else { WELL };
            g.fill_round_rect(box_rect, well_r, argb(255, fill));

            if is_focused {
                let inset = scale(6) as f32;
                let bar_h = (scale(2) as f32).max(2.0);
                g.fill_line_pill(
                    box_rect.left as f32 + inset,
                    box_rect.bottom as f32 - bar_h - 1.0,
                    (box_rect.right - box_rect.left) as f32 - inset * 2.0,
                    bar_h,
                    argb(255, CYAN),
                );
            }
        }

        // Smooth circular status indicator dot with soft ambient halo
        let dot_x = scale(38) as f32;
        let dot_y = scale(530) as f32;
        let dot_d = scale(8) as f32;
        let halo_pad = scale(3) as f32;
        g.fill_circle(
            dot_x - halo_pad,
            dot_y - halo_pad,
            dot_d + halo_pad * 2.0,
            argb(48, vs.phase.color()),
        );
        g.fill_circle(dot_x, dot_y, dot_d, argb(255, vs.phase.color()));

        // Smooth 3px progress bar track & active bar
        let bar_x = scale(38) as f32;
        let bar_y = scale(573) as f32;
        let bar_w = scale(464) as f32;
        let bar_h = (scale(3) as f32).max(3.0);
        g.fill_line_pill(bar_x, bar_y, bar_w, bar_h, argb(255, SURFACE_RAISED));

        if vs.total > 0 {
            let ratio = vs.sent.min(vs.total) as f32 / vs.total as f32;
            let fill_w = (bar_w * ratio).max(bar_h);
            if vs.sent > 0 {
                g.fill_line_pill(bar_x, bar_y, fill_w, bar_h, argb(255, vs.phase.color()));
            }
        } else if vs.running {
            let span = scale(120) as f32;
            let travel = bar_w - span;
            let step = (vs.sent % 20) as i32;
            let phase_t = if step < 10 {
                step as f32 / 10.0
            } else {
                (20 - step) as f32 / 10.0
            };
            g.fill_line_pill(
                bar_x + travel * phase_t,
                bar_y,
                span,
                bar_h,
                argb(255, MINT),
            );
        }
    }

    let badge_icon = BADGE_ICON.get();
    if !badge_icon.is_null() {
        let icon_size = scale(42);
        DrawIconEx(
            dc,
            scale(22),
            scale(21),
            badge_icon,
            icon_size,
            icon_size,
            0,
            null_mut(),
            DI_NORMAL,
        );
    }
}

pub unsafe fn control_color(dc: HDC, control: HWND) -> LRESULT {
    let id = GetDlgCtrlID(control);
    let (background, text) = match id {
        ID_EDIT_HOURS | ID_EDIT_MINS | ID_EDIT_SECS | ID_EDIT_MS | ID_EDIT_REPEAT | ID_EDIT_X
        | ID_EDIT_Y => {
            let readonly = GetWindowLongW(control, GWL_STYLE) & ES_READONLY != 0;
            if readonly {
                (WELL_DISABLED, MUTED)
            } else {
                (WELL, TEXT)
            }
        }
        ID_HEADING => (CANVAS, TEXT),
        ID_SUBTITLE => (CANVAS, SECONDARY),
        ID_SEC_INTERVAL | ID_SEC_OPTIONS | ID_SEC_REPEAT | ID_SEC_CURSOR => (SURFACE, TEXT),
        ID_INTERVAL_SUMMARY | ID_TALLY => (SURFACE, CYAN_LIGHT),
        ID_STATUS_DETAIL => (SURFACE, SECONDARY),
        _ => (SURFACE, SECONDARY),
    };
    SetTextColor(dc, text);
    SetBkColor(dc, background);
    SetDCBrushColor(dc, background);
    GetStockObject(DC_BRUSH) as LRESULT
}

pub unsafe fn draw_button(item: &DRAWITEMSTRUCT) -> bool {
    if item.CtlType != ODT_BUTTON {
        return false;
    }

    let id = item.CtlID as i32;
    let vs = VISUAL.get();
    let cfg = vs.config;
    let dc = item.hDC;
    let bounds = item.rcItem;
    let w = (bounds.right - bounds.left).max(1);
    let h = (bounds.bottom - bounds.top).max(1);

    let hot = HOVER.get() == item.hwndItem;
    let disabled = item.itemState & ODS_DISABLED != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let show_focus = (item.itemState & ODS_FOCUS != 0) && (item.itemState & ODS_NOFOCUSRECT == 0);

    let is_segment = matches!(
        id,
        ID_LANG_EN
            | ID_LANG_UK
            | ID_LANG_RU
            | ID_BTN_LEFT
            | ID_BTN_RIGHT
            | ID_BTN_MIDDLE
            | ID_TYPE_SINGLE
            | ID_TYPE_DOUBLE
    );
    let is_radio = matches!(
        id,
        ID_RDO_REPEAT_COUNT | ID_RDO_REPEAT_UNTIL | ID_RDO_CURSOR_CURRENT | ID_RDO_CURSOR_FIXED
    );
    let checked = match id {
        ID_LANG_EN => cfg.lang == Lang::En,
        ID_LANG_UK => cfg.lang == Lang::Uk,
        ID_LANG_RU => cfg.lang == Lang::Ru,
        ID_BTN_LEFT => cfg.button == MouseButton::Left,
        ID_BTN_RIGHT => cfg.button == MouseButton::Right,
        ID_BTN_MIDDLE => cfg.button == MouseButton::Middle,
        ID_TYPE_SINGLE => cfg.click_type == ClickType::Single,
        ID_TYPE_DOUBLE => cfg.click_type == ClickType::Double,
        ID_RDO_REPEAT_COUNT => matches!(cfg.repeat_mode, RepeatMode::Count(_)),
        ID_RDO_REPEAT_UNTIL => matches!(cfg.repeat_mode, RepeatMode::UntilStopped),
        ID_RDO_CURSOR_CURRENT => cfg.cursor_mode == CursorMode::Current,
        ID_RDO_CURSOR_FIXED => cfg.cursor_mode == CursorMode::Fixed,
        ID_BTN_TOPMOST => cfg.topmost,
        _ => false,
    };

    let outer_bg = if is_segment {
        TRACK
    } else if matches!(
        id,
        ID_BTN_START | ID_BTN_STOP | ID_BTN_HOTKEY | ID_BTN_RESET_HOTKEY | ID_BTN_TOPMOST
    ) {
        CANVAS
    } else {
        SURFACE
    };

    // Double-buffer button painting for smooth antialiased corners & zero flicker
    let mem_dc = CreateCompatibleDC(dc);
    let mem_bmp = CreateCompatibleBitmap(dc, w, h);
    let old_bmp = if !mem_dc.is_null() && !mem_bmp.is_null() {
        SelectObject(mem_dc, mem_bmp)
    } else {
        null_mut()
    };
    let target_dc = if !old_bmp.is_null() { mem_dc } else { dc };
    let local = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };

    SetDCBrushColor(target_dc, outer_bg);
    FillRect(target_dc, &local, GetStockObject(DC_BRUSH));

    // Zero border on buttons; purely Luma & Filled Tonal depth!
    let (fill, text_color) = if id == ID_BTN_START {
        if disabled {
            (DISABLED_BG, MUTED)
        } else if pressed {
            (TONAL_CYAN_PRESS, CYAN_LIGHT)
        } else if hot {
            (TONAL_CYAN_HOVER, CYAN_LIGHT)
        } else {
            (TONAL_CYAN, CYAN)
        }
    } else if id == ID_BTN_STOP {
        if disabled {
            (DISABLED_BG, MUTED)
        } else if pressed || hot {
            (TONAL_ROSE_HOVER, ROSE_TEXT)
        } else {
            (TONAL_ROSE, ROSE_TEXT)
        }
    } else if id == ID_BTN_HOTKEY && vs.capturing_hotkey {
        (TONAL_AMBER, AMBER)
    } else if is_segment {
        if checked {
            (
                if hot && !disabled {
                    TONAL_CYAN_HOVER
                } else {
                    TONAL_CYAN
                },
                CYAN_LIGHT,
            )
        } else if hot && !disabled {
            (SURFACE_RAISED, TEXT)
        } else {
            (TRACK, if disabled { MUTED } else { SECONDARY })
        }
    } else if is_radio {
        if checked {
            (
                if hot && !disabled {
                    ROW_ACTIVE_HOVER
                } else {
                    ROW_ACTIVE
                },
                TEXT,
            )
        } else if hot && !disabled {
            (SURFACE_RAISED, TEXT)
        } else {
            (SURFACE, if disabled { MUTED } else { SECONDARY })
        }
    } else if id == ID_BTN_TOPMOST {
        (
            if pressed {
                SURFACE_PRESS
            } else if hot {
                SURFACE_HOVER
            } else {
                SURFACE
            },
            if checked { TEXT } else { SECONDARY },
        )
    } else {
        // ID_BTN_PICK / ID_BTN_HOTKEY
        (
            if disabled {
                DISABLED_BG
            } else if pressed {
                SURFACE_PRESS
            } else if hot {
                SURFACE_HOVER
            } else {
                SURFACE_RAISED
            },
            if disabled { MUTED } else { TEXT },
        )
    };

    let pill = local;

    if let Some(g) = Canvas2d::from_hdc(target_dc) {
        let radius = if id == ID_BTN_START || id == ID_BTN_STOP {
            scale(11) as f32
        } else if is_segment {
            scale(8) as f32
        } else {
            scale(9) as f32
        };

        if fill != outer_bg {
            g.fill_round_rect(pill, radius, argb(255, fill));
        }

        if show_focus {
            g.stroke_round_rect(local, radius, 1.5, argb(190, CYAN_LIGHT));
        }

        if is_radio {
            let dot_d = scale(14) as f32;
            let cx = pill.left as f32 + scale(10) as f32;
            let cy = (pill.top as f32 + pill.bottom as f32 - dot_d) * 0.5;
            if checked {
                g.stroke_circle(cx, cy, dot_d, 1.8, argb(255, CYAN));
                let inner_d = scale(6) as f32;
                let off = (dot_d - inner_d) * 0.5;
                g.fill_circle(cx + off, cy + off, inner_d, argb(255, CYAN_LIGHT));
            } else {
                g.stroke_circle(
                    cx,
                    cy,
                    dot_d,
                    1.5,
                    argb(255, if hot && !disabled { SECONDARY } else { MUTED }),
                );
            }
        }

        if id == ID_BTN_TOPMOST {
            let sw_w = scale(36) as f32;
            let sw_h = scale(18) as f32;
            let sx = pill.right as f32 - scale(14) as f32 - sw_w;
            let sy = (pill.top as f32 + pill.bottom as f32 - sw_h) * 0.5;
            let sw_rect = RECT {
                left: sx.round() as i32,
                top: sy.round() as i32,
                right: (sx + sw_w).round() as i32,
                bottom: (sy + sw_h).round() as i32,
            };
            g.fill_round_rect(
                sw_rect,
                sw_h * 0.5,
                argb(
                    255,
                    if checked {
                        TONAL_CYAN_HOVER
                    } else {
                        SWITCH_OFF
                    },
                ),
            );
            let knob_d = scale(12) as f32;
            let pad = (sw_h - knob_d) * 0.5;
            let knob_x = if checked {
                sx + sw_w - pad - knob_d
            } else {
                sx + pad
            };
            g.fill_circle(
                knob_x,
                sy + pad,
                knob_d,
                argb(255, if checked { CYAN } else { SWITCH_KNOB_OFF }),
            );
        }
    }

    let mut text_rect = pill;
    if is_radio {
        text_rect.left += scale(32);
        text_rect.right -= scale(6);
    } else if id == ID_BTN_TOPMOST {
        text_rect.left += scale(14);
        text_rect.right -= scale(58);
    }

    let mut label = [0u16; 96];
    let len = GetWindowTextW(item.hwndItem, label.as_mut_ptr(), label.len() as i32);
    let font_role = match id {
        ID_BTN_START | ID_BTN_STOP => FontRole::Label,
        _ => FontRole::Body,
    };
    let hfont = FONTS.get()[font_role as usize];
    let old_font = SelectObject(
        target_dc,
        if hfont.is_null() {
            stock_null_font_fallback()
        } else {
            hfont
        },
    );
    let old_mode = SetBkMode(target_dc, TRANSPARENT as i32);
    let old_color = SetTextColor(target_dc, text_color);

    let align = if is_radio || id == ID_BTN_TOPMOST {
        DT_LEFT
    } else {
        DT_CENTER
    };
    DrawTextW(
        target_dc,
        label.as_ptr(),
        len,
        &mut text_rect,
        align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
    );

    SetTextColor(target_dc, old_color);
    SetBkMode(target_dc, old_mode);
    SelectObject(target_dc, old_font);

    if !old_bmp.is_null() {
        BitBlt(dc, bounds.left, bounds.top, w, h, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
    }
    if !mem_bmp.is_null() {
        DeleteObject(mem_bmp);
    }
    if !mem_dc.is_null() {
        DeleteDC(mem_dc);
    }

    true
}

unsafe extern "system" fn button_subclass(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // Subclass runs strictly on GUI thread; removed cleanly in WM_NCDESTROY.
    if message == WM_LBUTTONDOWN {
        let parent = GetParent(hwnd);
        if !parent.is_null() {
            SendMessageW(
                parent,
                WM_CHANGEUISTATE,
                (UIS_SET | (UISF_HIDEFOCUS << 16)) as usize,
                0,
            );
        }
    }
    if message == WM_MOUSEMOVE && HOVER.get() != hwnd {
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        if TrackMouseEvent(&mut track) != 0 {
            let previous = HOVER.replace(hwnd);
            if !previous.is_null() {
                InvalidateRect(previous, null(), 0);
            }
            InvalidateRect(hwnd, null(), 0);
        }
    } else if (message == WM_MOUSELEAVE || message == WM_NCDESTROY) && HOVER.get() == hwnd {
        HOVER.set(null_mut());
        InvalidateRect(hwnd, null(), 0);
    }
    if message == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, Some(button_subclass), id);
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}
