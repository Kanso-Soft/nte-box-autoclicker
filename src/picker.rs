use std::cell::RefCell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, DeleteObject, DrawTextW, EndPaint, FillRect, GetStockObject,
    InvalidateRect, LineTo, MoveToEx, RoundRect, ScreenToClient, SelectObject, SetBkColor,
    SetBkMode, SetDCBrushColor, SetDCPenColor, SetTextColor, DC_BRUSH, DC_PEN, DT_CENTER,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HFONT, NULL_PEN, PAINTSTRUCT, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetCursorPos, GetSystemMetrics,
    LoadCursorW, PostMessageW, RegisterClassW, SetForegroundWindow, SetLayeredWindowAttributes,
    ShowWindow, IDC_CROSS, LWA_ALPHA, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SW_SHOW, WM_APP, WM_DESTROY, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN,
    WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONDOWN, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

use crate::wide;

pub const WM_APP_PICKED: u32 = WM_APP + 3;
pub const WM_APP_PICK_CANCELLED: u32 = WM_APP + 4;

struct PickerState {
    owner: HWND,
    picker_hwnd: HWND,
    hint: String,
    font: HFONT,
    registered: bool,
    ready_for_focus_loss: bool,
}

thread_local! {
    static STATE: RefCell<PickerState> = const {
        RefCell::new(PickerState {
            owner: null_mut(),
            picker_hwnd: null_mut(),
            hint: String::new(),
            font: null_mut(),
            registered: false,
            ready_for_focus_loss: false,
        })
    };
}

pub fn is_active() -> bool {
    STATE.with(|s| !s.borrow().picker_hwnd.is_null())
}

pub unsafe fn open(owner: HWND, hint: &str) -> bool {
    if is_active() {
        return false;
    }

    let instance = GetModuleHandleW(null());
    let class_name = wide("NteBoxClickPicker");

    let needs_register = STATE.with(|s| !s.borrow().registered);
    if needs_register {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(picker_proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_CROSS),
            lpszClassName: class_name.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return false;
        }
        STATE.with(|s| s.borrow_mut().registered = true);
    }

    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);

    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.owner = owner;
        st.hint = hint.to_owned();
        st.ready_for_focus_loss = false;
        if st.font.is_null() {
            let face = wide("Segoe UI");
            st.font = CreateFontW(-15, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        }
    });

    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
        class_name.as_ptr(),
        wide("Pick Location").as_ptr(),
        WS_POPUP,
        vx,
        vy,
        vw,
        vh,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() {
        return false;
    }

    STATE.with(|s| s.borrow_mut().picker_hwnd = hwnd);
    SetLayeredWindowAttributes(hwnd, 0, 148, LWA_ALPHA);
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    STATE.with(|s| s.borrow_mut().ready_for_focus_loss = true);
    true
}

pub unsafe fn close_cancelled() {
    let (picker, owner) = STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.ready_for_focus_loss = false;
        (std::mem::replace(&mut st.picker_hwnd, null_mut()), st.owner)
    });
    if !picker.is_null() {
        DestroyWindow(picker);
    }
    if !owner.is_null() {
        PostMessageW(owner, WM_APP_PICK_CANCELLED, 0, 0);
    }
}

unsafe fn finish_picked(pt: POINT) {
    let (picker, owner) = STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.ready_for_focus_loss = false;
        (std::mem::replace(&mut st.picker_hwnd, null_mut()), st.owner)
    });
    if !picker.is_null() {
        DestroyWindow(picker);
    }
    if !owner.is_null() {
        PostMessageW(
            owner,
            WM_APP_PICKED,
            pt.x as isize as WPARAM,
            pt.y as isize as LPARAM,
        );
    }
}

unsafe fn paint_picker(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    if dc.is_null() {
        return;
    }

    let bg: COLORREF = 0x0014_0c08; // rgb(8, 12, 20) in BGR
    let card: COLORREF = 0x0026_1710; // rgb(16, 23, 38)
    let cyan: COLORREF = 0x00f8_bd38; // rgb(56, 189, 248)
    let text: COLORREF = 0x00fa_f5f1; // rgb(241, 245, 250)

    SetDCBrushColor(dc, bg);
    FillRect(dc, &ps.rcPaint, GetStockObject(DC_BRUSH));

    let mut screen_pt = POINT::default();
    GetCursorPos(&mut screen_pt);
    let mut client_pt = screen_pt;
    ScreenToClient(hwnd, &mut client_pt);

    let mut client_rect = RECT::default();
    GetClientRect(hwnd, &mut client_rect);

    // Subtle full-span crosshair lines centered on current mouse coordinate
    let old_pen = SelectObject(dc, GetStockObject(DC_PEN));
    SetDCPenColor(dc, cyan);
    MoveToEx(dc, client_rect.left, client_pt.y, null_mut());
    LineTo(dc, client_rect.right, client_pt.y);
    MoveToEx(dc, client_pt.x, client_rect.top, null_mut());
    LineTo(dc, client_pt.x, client_rect.bottom);
    SelectObject(dc, old_pen);

    // Top-center instruction + live (X, Y) banner
    let hint = STATE.with(|s| s.borrow().hint.clone());
    let font = STATE.with(|s| s.borrow().font);
    let banner_w = 640.min((client_rect.right - client_rect.left - 40).max(260));
    let banner_h = 44;
    let bx = (client_rect.right + client_rect.left - banner_w) / 2;
    let by = 28;
    let mut banner = RECT {
        left: bx,
        top: by,
        right: bx + banner_w,
        bottom: by + banner_h,
    };

    let old_brush = SelectObject(dc, GetStockObject(DC_BRUSH));
    let no_pen = SelectObject(dc, GetStockObject(NULL_PEN));
    SetDCBrushColor(dc, cyan);
    RoundRect(
        dc,
        banner.left - 1,
        banner.top - 1,
        banner.right + 1,
        banner.bottom + 1,
        16,
        16,
    );
    SetDCBrushColor(dc, card);
    RoundRect(
        dc,
        banner.left,
        banner.top,
        banner.right,
        banner.bottom,
        14,
        14,
    );
    SelectObject(dc, no_pen);

    let label = format!("X: {}  Y: {}   |   {hint}", screen_pt.x, screen_pt.y);
    let wlabel = wide(&label);
    let old_font = if !font.is_null() {
        SelectObject(dc, font)
    } else {
        null_mut()
    };
    let old_mode = SetBkMode(dc, TRANSPARENT as i32);
    let old_color = SetTextColor(dc, text);
    SetBkColor(dc, card);
    DrawTextW(
        dc,
        wlabel.as_ptr(),
        (wlabel.len().saturating_sub(1)) as i32,
        &mut banner,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SetTextColor(dc, old_color);
    SetBkMode(dc, old_mode);
    if !old_font.is_null() {
        SelectObject(dc, old_font);
    }
    SelectObject(dc, old_brush);

    EndPaint(hwnd, &ps);
}

unsafe extern "system" fn picker_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_MOUSEMOVE => {
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_LBUTTONDOWN => {
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt) != 0 {
                finish_picked(pt);
            } else {
                close_cancelled();
            }
            0
        }
        WM_RBUTTONDOWN => {
            close_cancelled();
            0
        }
        WM_KEYDOWN if wparam as u32 == 0x1B => {
            close_cancelled();
            0
        }
        WM_KILLFOCUS => {
            let active = STATE.with(|s| {
                let st = s.borrow();
                st.ready_for_focus_loss && st.picker_hwnd == hwnd
            });
            if active {
                close_cancelled();
            }
            0
        }
        WM_PAINT => {
            paint_picker(hwnd);
            0
        }
        WM_DESTROY => {
            STATE.with(|s| {
                let mut st = s.borrow_mut();
                if st.picker_hwnd == hwnd {
                    st.picker_hwnd = null_mut();
                }
                if !st.font.is_null() {
                    DeleteObject(st.font);
                    st.font = null_mut();
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}
