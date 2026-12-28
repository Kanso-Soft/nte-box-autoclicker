#![windows_subsystem = "windows"]

mod gfx;
mod gui;
mod i18n;
mod model;
mod picker;
mod worker;

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use windows_sys::core::PCWSTR;
use windows_sys::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleHandleW, SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, RegisterHotKey, SetFocus, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, VK_CONTROL, VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
    VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::gui::Phase;
use crate::i18n::Lang;
use crate::model::{
    load_config, parse_i32_clamped, parse_u32_clamped, save_config, AppConfig, ClickType,
    CursorMode, Hotkey, IntervalParts, MouseButton, RepeatMode, MAX_REPEAT_COUNT, MIN_REPEAT_COUNT,
};
use crate::picker::{WM_APP_PICKED, WM_APP_PICK_CANCELLED};
use crate::worker::{ClickWorker, RunPlan, WM_APP_CLICK_BLOCKED, WM_APP_CLICK_TICK};

const HOTKEY_ID: i32 = 1;

struct AppState {
    config: AppConfig,
    worker: Option<ClickWorker>,
    capturing_hotkey: bool,
    hotkey_registered: bool,
    updating_inputs: bool,
    sent: u32,
    total: u32,
    phase: Phase,
    detail_override: Option<String>,
}

impl AppState {
    fn new(config: AppConfig) -> Self {
        Self {
            config,
            worker: None,
            capturing_hotkey: false,
            hotkey_registered: false,
            updating_inputs: false,
            sent: 0,
            total: 0,
            phase: Phase::Ready,
            detail_override: None,
        }
    }
}

thread_local! {
    static APP: RefCell<AppState> = RefCell::new(AppState::new(load_config()));
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn read_edit_text(hwnd: HWND, id: i32) -> String {
    let mut buf = [0u16; 64];
    // SAFETY: Valid stack buffer with explicit bounds for Win32 GetDlgItemTextW.
    let len = unsafe { GetDlgItemTextW(hwnd, id, buf.as_mut_ptr(), buf.len() as i32) };
    let count = (len as usize).min(buf.len());
    String::from_utf16_lossy(&buf[..count])
}

unsafe fn register_configured_hotkey(hwnd: HWND) {
    let (hk, was_registered) = APP.with(|cell| {
        let app = cell.borrow();
        (app.config.hotkey, app.hotkey_registered)
    });
    if was_registered {
        UnregisterHotKey(hwnd, HOTKEY_ID);
    }
    let ok = RegisterHotKey(hwnd, HOTKEY_ID, hk.modifiers | MOD_NOREPEAT, hk.vk) != 0;
    APP.with(|cell| {
        let mut app = cell.borrow_mut();
        app.hotkey_registered = ok;
        if !ok {
            let s = app.config.lang.strings();
            app.phase = Phase::Warning;
            app.detail_override = Some(format!("{} {}", hk.format_label(), s.hotkey_busy_detail));
        } else if app.phase == Phase::Warning {
            app.phase = Phase::Ready;
            app.detail_override = None;
        }
    });
}

unsafe fn unregister_configured_hotkey(hwnd: HWND) {
    let was_registered = APP.with(|cell| {
        let mut app = cell.borrow_mut();
        let prev = app.hotkey_registered;
        app.hotkey_registered = false;
        prev
    });
    if was_registered {
        UnregisterHotKey(hwnd, HOTKEY_ID);
    }
}

unsafe fn sync_ui(hwnd: HWND) {
    APP.with(|cell| {
        let app = cell.borrow();
        gui::sync_state(
            hwnd,
            &app.config,
            app.worker.is_some(),
            app.capturing_hotkey,
            app.phase,
            app.sent,
            app.total,
            app.detail_override.as_deref(),
        );
    });
}

fn read_interval_from_ui(hwnd: HWND) -> Option<IntervalParts> {
    let hours = parse_u32_clamped(&read_edit_text(hwnd, gui::ID_EDIT_HOURS), 0, 24)?;
    let mins = parse_u32_clamped(&read_edit_text(hwnd, gui::ID_EDIT_MINS), 0, 59_999)?;
    let secs = parse_u32_clamped(&read_edit_text(hwnd, gui::ID_EDIT_SECS), 0, 86_400)?;
    let ms = parse_u32_clamped(&read_edit_text(hwnd, gui::ID_EDIT_MS), 0, 86_400_000)?;
    let parts = IntervalParts {
        hours,
        mins,
        secs,
        ms,
    };
    parts.total_ms()?;
    Some(parts)
}

unsafe fn start_clicking(hwnd: HWND) {
    let already_running = APP.with(|cell| {
        let app = cell.borrow();
        app.worker.is_some() || app.capturing_hotkey || picker::is_active()
    });
    if already_running {
        return;
    }

    let interval = read_interval_from_ui(hwnd);
    let (repeat_is_count, cursor_mode) = APP.with(|cell| {
        let app = cell.borrow();
        (
            matches!(app.config.repeat_mode, RepeatMode::Count(_)),
            app.config.cursor_mode,
        )
    });

    let repeat_count = if repeat_is_count {
        parse_u32_clamped(
            &read_edit_text(hwnd, gui::ID_EDIT_REPEAT),
            MIN_REPEAT_COUNT,
            MAX_REPEAT_COUNT,
        )
    } else {
        Some(APP.with(|cell| cell.borrow().config.repeat_count))
    };

    let coords = if cursor_mode == CursorMode::Fixed {
        let x = parse_i32_clamped(&read_edit_text(hwnd, gui::ID_EDIT_X), -32_768, 32_768);
        let y = parse_i32_clamped(&read_edit_text(hwnd, gui::ID_EDIT_Y), -32_768, 32_768);
        x.zip(y)
    } else {
        Some(APP.with(|cell| (cell.borrow().config.fixed_x, cell.borrow().config.fixed_y)))
    };

    let (Some(interval), Some(repeat_count), Some((fixed_x, fixed_y))) =
        (interval, repeat_count, coords)
    else {
        APP.with(|cell| {
            let mut app = cell.borrow_mut();
            let s = app.config.lang.strings();
            app.phase = Phase::Warning;
            app.detail_override = Some(s.invalid_number_detail.to_owned());
        });
        sync_ui(hwnd);
        return;
    };

    let total_ms = interval.total_ms().unwrap_or(100);
    let plan = APP.with(|cell| {
        let mut app = cell.borrow_mut();
        app.config.interval = interval;
        app.config.repeat_count = repeat_count;
        app.config.repeat_mode = if repeat_is_count {
            RepeatMode::Count(repeat_count)
        } else {
            RepeatMode::UntilStopped
        };
        app.config.fixed_x = fixed_x;
        app.config.fixed_y = fixed_y;
        save_config(&app.config);

        app.sent = 0;
        app.total = match app.config.repeat_mode {
            RepeatMode::UntilStopped => 0,
            RepeatMode::Count(n) => n,
        };
        app.phase = Phase::Running;
        app.detail_override = None;

        RunPlan {
            interval_ms: total_ms,
            button: app.config.button,
            click_type: app.config.click_type,
            repeat_mode: app.config.repeat_mode,
            cursor_mode: app.config.cursor_mode,
            fixed_x,
            fixed_y,
        }
    });

    let worker = ClickWorker::start(hwnd, plan);
    APP.with(|cell| {
        cell.borrow_mut().worker = Some(worker);
    });
    sync_ui(hwnd);
}

unsafe fn stop_clicking(hwnd: HWND, next_phase: Phase, custom_detail: Option<String>) {
    let worker = APP.with(|cell| {
        let mut app = cell.borrow_mut();
        app.phase = next_phase;
        app.detail_override = custom_detail;
        app.worker.take()
    });
    if let Some(w) = worker {
        w.stop();
    }
    sync_ui(hwnd);
}

unsafe fn enter_hotkey_capture(hwnd: HWND) {
    let blocked = APP.with(|cell| {
        let app = cell.borrow();
        app.worker.is_some() || app.capturing_hotkey || picker::is_active()
    });
    if blocked {
        return;
    }

    unregister_configured_hotkey(hwnd);
    APP.with(|cell| {
        let mut app = cell.borrow_mut();
        app.capturing_hotkey = true;
        app.phase = Phase::Capture;
        app.detail_override = None;
    });
    sync_ui(hwnd);
}

unsafe fn reset_hotkey_default(hwnd: HWND) {
    let blocked = APP.with(|cell| {
        let app = cell.borrow();
        app.worker.is_some() || picker::is_active()
    });
    if blocked {
        return;
    }

    APP.with(|cell| {
        let mut app = cell.borrow_mut();
        app.config.hotkey = Hotkey::default();
        app.capturing_hotkey = false;
        app.phase = Phase::Ready;
        app.detail_override = None;
        save_config(&app.config);
    });
    register_configured_hotkey(hwnd);
    sync_ui(hwnd);
}

unsafe fn handle_captured_key(hwnd: HWND, vk: u32) {
    let is_pure_modifier = matches!(
        vk as u16,
        VK_SHIFT
            | VK_CONTROL
            | VK_MENU
            | VK_LSHIFT
            | VK_RSHIFT
            | VK_LCONTROL
            | VK_RCONTROL
            | VK_LMENU
            | VK_RMENU
            | VK_LWIN
            | VK_RWIN
    );
    if is_pure_modifier {
        return;
    }

    if vk == VK_ESCAPE as u32 {
        APP.with(|cell| {
            let mut app = cell.borrow_mut();
            app.capturing_hotkey = false;
            app.phase = Phase::Ready;
            app.detail_override = None;
        });
        register_configured_hotkey(hwnd);
        sync_ui(hwnd);
        return;
    }

    let mut modifiers = 0u32;
    if GetKeyState(i32::from(VK_CONTROL)) < 0 {
        modifiers |= MOD_CONTROL;
    }
    if GetKeyState(i32::from(VK_MENU)) < 0 {
        modifiers |= MOD_ALT;
    }
    if GetKeyState(i32::from(VK_SHIFT)) < 0 {
        modifiers |= MOD_SHIFT;
    }

    if !Hotkey::is_valid_trigger(vk, modifiers) {
        APP.with(|cell| {
            let mut app = cell.borrow_mut();
            let s = app.config.lang.strings();
            app.detail_override = Some(s.invalid_hotkey_detail.to_owned());
        });
        sync_ui(hwnd);
        return;
    }

    APP.with(|cell| {
        let mut app = cell.borrow_mut();
        app.config.hotkey = Hotkey { modifiers, vk };
        app.capturing_hotkey = false;
        app.phase = Phase::Ready;
        app.detail_override = None;
        save_config(&app.config);
    });
    register_configured_hotkey(hwnd);
    sync_ui(hwnd);
}

unsafe fn handle_command(hwnd: HWND, id: i32, notify: u32) {
    if notify == EN_SETFOCUS || notify == EN_KILLFOCUS {
        InvalidateRect(hwnd, null(), 0);
        return;
    }

    if notify == EN_CHANGE {
        let is_updating = APP.with(|cell| cell.borrow().updating_inputs);
        if is_updating {
            return;
        }
        if matches!(
            id,
            gui::ID_EDIT_HOURS | gui::ID_EDIT_MINS | gui::ID_EDIT_SECS | gui::ID_EDIT_MS
        ) {
            if let Some(parts) = read_interval_from_ui(hwnd) {
                APP.with(|cell| {
                    let mut app = cell.borrow_mut();
                    app.config.interval = parts;
                    gui::update_interval_summary(hwnd, &app.config);
                    save_config(&app.config);
                });
            }
        } else if id == gui::ID_EDIT_REPEAT {
            if let Some(n) = parse_u32_clamped(
                &read_edit_text(hwnd, gui::ID_EDIT_REPEAT),
                MIN_REPEAT_COUNT,
                MAX_REPEAT_COUNT,
            ) {
                APP.with(|cell| {
                    let mut app = cell.borrow_mut();
                    app.config.repeat_count = n;
                    if matches!(app.config.repeat_mode, RepeatMode::Count(_)) {
                        app.config.repeat_mode = RepeatMode::Count(n);
                    }
                    save_config(&app.config);
                });
            }
        } else if id == gui::ID_EDIT_X || id == gui::ID_EDIT_Y {
            if let (Some(x), Some(y)) = (
                parse_i32_clamped(&read_edit_text(hwnd, gui::ID_EDIT_X), -32_768, 32_768),
                parse_i32_clamped(&read_edit_text(hwnd, gui::ID_EDIT_Y), -32_768, 32_768),
            ) {
                APP.with(|cell| {
                    let mut app = cell.borrow_mut();
                    app.config.fixed_x = x;
                    app.config.fixed_y = y;
                    save_config(&app.config);
                });
            }
        }
        return;
    }

    if notify != BN_CLICKED {
        return;
    }

    match id {
        gui::ID_LANG_EN | gui::ID_LANG_UK | gui::ID_LANG_RU => {
            let lang = match id {
                gui::ID_LANG_EN => Lang::En,
                gui::ID_LANG_UK => Lang::Uk,
                _ => Lang::Ru,
            };
            APP.with(|cell| {
                let mut app = cell.borrow_mut();
                app.config.lang = lang;
                app.detail_override = None;
                save_config(&app.config);
            });
            sync_ui(hwnd);
        }
        gui::ID_BTN_LEFT | gui::ID_BTN_RIGHT | gui::ID_BTN_MIDDLE => {
            let btn = match id {
                gui::ID_BTN_LEFT => MouseButton::Left,
                gui::ID_BTN_RIGHT => MouseButton::Right,
                _ => MouseButton::Middle,
            };
            APP.with(|cell| {
                let mut app = cell.borrow_mut();
                app.config.button = btn;
                save_config(&app.config);
            });
            sync_ui(hwnd);
        }
        gui::ID_TYPE_SINGLE | gui::ID_TYPE_DOUBLE => {
            let ct = if id == gui::ID_TYPE_DOUBLE {
                ClickType::Double
            } else {
                ClickType::Single
            };
            APP.with(|cell| {
                let mut app = cell.borrow_mut();
                app.config.click_type = ct;
                save_config(&app.config);
            });
            sync_ui(hwnd);
        }
        gui::ID_RDO_REPEAT_COUNT => {
            APP.with(|cell| {
                let mut app = cell.borrow_mut();
                app.config.repeat_mode = RepeatMode::Count(app.config.repeat_count);
                save_config(&app.config);
            });
            sync_ui(hwnd);
            SetFocus(GetDlgItem(hwnd, gui::ID_EDIT_REPEAT));
        }
        gui::ID_RDO_REPEAT_UNTIL => {
            APP.with(|cell| {
                let mut app = cell.borrow_mut();
                app.config.repeat_mode = RepeatMode::UntilStopped;
                save_config(&app.config);
            });
            sync_ui(hwnd);
        }
        gui::ID_RDO_CURSOR_CURRENT => {
            APP.with(|cell| {
                let mut app = cell.borrow_mut();
                app.config.cursor_mode = CursorMode::Current;
                save_config(&app.config);
            });
            sync_ui(hwnd);
        }
        gui::ID_RDO_CURSOR_FIXED => {
            APP.with(|cell| {
                let mut app = cell.borrow_mut();
                app.config.cursor_mode = CursorMode::Fixed;
                save_config(&app.config);
            });
            sync_ui(hwnd);
            SetFocus(GetDlgItem(hwnd, gui::ID_EDIT_X));
        }
        gui::ID_BTN_PICK => {
            let running = APP.with(|cell| cell.borrow().worker.is_some());
            if running {
                return;
            }
            let hint = APP.with(|cell| {
                let mut app = cell.borrow_mut();
                app.phase = Phase::Picking;
                app.detail_override = None;
                app.config.lang.strings().picker_hint
            });
            sync_ui(hwnd);
            ShowWindow(hwnd, SW_HIDE);
            if !picker::open(hwnd, hint) {
                ShowWindow(hwnd, SW_SHOW);
                APP.with(|cell| cell.borrow_mut().phase = Phase::Ready);
                sync_ui(hwnd);
            }
        }
        gui::ID_BTN_START => start_clicking(hwnd),
        gui::ID_BTN_STOP => stop_clicking(hwnd, Phase::Stopped, None),
        gui::ID_BTN_HOTKEY => enter_hotkey_capture(hwnd),
        gui::ID_BTN_RESET_HOTKEY => reset_hotkey_default(hwnd),
        gui::ID_BTN_TOPMOST => {
            let topmost = APP.with(|cell| {
                let mut app = cell.borrow_mut();
                app.config.topmost = !app.config.topmost;
                save_config(&app.config);
                app.config.topmost
            });
            gui::apply_topmost(hwnd, topmost);
            sync_ui(hwnd);
        }
        _ => {}
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CREATE => {
            APP.with(|cell| cell.borrow_mut().updating_inputs = true);
            let created = APP.with(|cell| gui::create(hwnd, &cell.borrow().config));
            APP.with(|cell| cell.borrow_mut().updating_inputs = false);
            if !created {
                return -1;
            }
            register_configured_hotkey(hwnd);
            sync_ui(hwnd);
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xffff) as i32;
            let notify = ((wparam >> 16) & 0xffff) as u32;
            handle_command(hwnd, id, notify);
            0
        }
        WM_HOTKEY if wparam as i32 == HOTKEY_ID => {
            let (is_running, busy) = APP.with(|cell| {
                let app = cell.borrow();
                (
                    app.worker.is_some(),
                    app.capturing_hotkey || picker::is_active(),
                )
            });
            if !busy {
                if is_running {
                    stop_clicking(hwnd, Phase::Stopped, None);
                } else {
                    start_clicking(hwnd);
                }
            }
            0
        }
        WM_ACTIVATE if (wparam & 0xffff) as u32 == WA_INACTIVE => {
            let was_capturing = APP.with(|cell| {
                let mut app = cell.borrow_mut();
                if app.capturing_hotkey {
                    app.capturing_hotkey = false;
                    app.phase = Phase::Ready;
                    app.detail_override = None;
                    true
                } else {
                    false
                }
            });
            if was_capturing {
                register_configured_hotkey(hwnd);
                sync_ui(hwnd);
            }
            0
        }
        WM_APP_CLICK_TICK => {
            let sent = wparam as u32;
            let finished = lparam != 0;
            APP.with(|cell| cell.borrow_mut().sent = sent);
            gui::update_progress(hwnd, sent);
            if finished {
                stop_clicking(hwnd, Phase::Done, None);
            }
            0
        }
        WM_APP_CLICK_BLOCKED => {
            let detail = APP.with(|cell| {
                cell.borrow()
                    .config
                    .lang
                    .strings()
                    .clicks_blocked_detail
                    .to_owned()
            });
            stop_clicking(hwnd, Phase::Warning, Some(detail));
            0
        }
        WM_APP_PICKED => {
            let x = (wparam as isize) as i32;
            let y = lparam as i32;
            APP.with(|cell| {
                let mut app = cell.borrow_mut();
                app.config.fixed_x = x;
                app.config.fixed_y = y;
                app.config.cursor_mode = CursorMode::Fixed;
                app.phase = Phase::Ready;
                app.detail_override = None;
                app.updating_inputs = true;
                save_config(&app.config);
            });
            gui::populate_coords(hwnd, x, y);
            APP.with(|cell| cell.borrow_mut().updating_inputs = false);
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            sync_ui(hwnd);
            0
        }
        WM_APP_PICK_CANCELLED => {
            APP.with(|cell| {
                let mut app = cell.borrow_mut();
                app.phase = Phase::Ready;
                app.detail_override = None;
            });
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            sync_ui(hwnd);
            0
        }
        WM_DPICHANGED => {
            // SAFETY: lparam is valid pointer to Windows-provided suggested RECT.
            let suggested = *(lparam as *const RECT);
            gui::layout(
                hwnd,
                (wparam & 0xffff) as u32,
                Some(POINT {
                    x: suggested.left,
                    y: suggested.top,
                }),
            );
            sync_ui(hwnd);
            0
        }
        WM_DRAWITEM => {
            // SAFETY: lparam is valid DRAWITEMSTRUCT pointer for WM_DRAWITEM.
            LRESULT::from(gui::draw_button(&*(lparam as *const DRAWITEMSTRUCT)))
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => gui::control_color(wparam as _, lparam as _),
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            gui::paint(hwnd);
            0
        }
        WM_CLOSE => {
            if picker::is_active() {
                picker::close_cancelled();
            }
            let worker = APP.with(|cell| cell.borrow_mut().worker.take());
            if let Some(w) = worker {
                w.stop();
            }
            unregister_configured_hotkey(hwnd);
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            let worker = APP.with(|cell| cell.borrow_mut().worker.take());
            if let Some(w) = worker {
                w.stop();
            }
            unregister_configured_hotkey(hwnd);
            gui::destroy();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

fn main() {
    // SAFETY: Runs before any library is loaded by name; it only narrows the search path.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };

    let _gdiplus = gfx::GdiplusGuard::init();

    // SAFETY: Process-wide initialization, window class registration, icon loading, and standard
    // Win32 message loop running exclusively on the GUI thread.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(null());
        let class_name: PCWSTR = w!("NteBoxAutoClickerWindow");
        let (big_icon, small_icon) = gui::load_window_icons();

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hIcon: big_icon,
            hIconSm: small_icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class_name,
            ..Default::default()
        };

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let hwnd = if RegisterClassExW(&wc) == 0 {
            null_mut()
        } else {
            let initial_title = APP.with(|cell| cell.borrow().config.lang.strings().window_title);
            CreateWindowExW(
                WS_EX_CONTROLPARENT,
                class_name,
                wide(initial_title).as_ptr(),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                gui::CLIENT_WIDTH,
                gui::CLIENT_HEIGHT,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };

        if hwnd.is_null() {
            return;
        }

        if !big_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, big_icon as LPARAM);
        }
        if !small_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, small_icon as LPARAM);
        }

        ShowWindow(hwnd, SW_SHOWDEFAULT);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let capturing = APP.with(|cell| cell.borrow().capturing_hotkey);
            if capturing && (msg.message == WM_KEYDOWN || msg.message == WM_SYSKEYDOWN) {
                handle_captured_key(hwnd, msg.wParam as u32);
                continue;
            }
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
