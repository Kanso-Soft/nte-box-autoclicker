use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEINPUT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, SetCursorPos, WM_APP};

use crate::model::{ClickType, CursorMode, MouseButton, RepeatMode};

pub const WM_APP_CLICK_TICK: u32 = WM_APP + 1;
pub const WM_APP_CLICK_BLOCKED: u32 = WM_APP + 2;

#[derive(Clone, Copy, Debug)]
pub struct RunPlan {
    pub interval_ms: u64,
    pub button: MouseButton,
    pub click_type: ClickType,
    pub repeat_mode: RepeatMode,
    pub cursor_mode: CursorMode,
    pub fixed_x: i32,
    pub fixed_y: i32,
}

struct SharedSignal {
    stop: AtomicBool,
    mutex: Mutex<()>,
    cond: Condvar,
}

impl SharedSignal {
    /// Sets the flag under the same mutex the sleeper holds while checking it, so the wakeup
    /// cannot fall between that check and `wait_timeout`.
    fn request_stop(&self) {
        let _guard = self.mutex.lock().unwrap_or_else(PoisonError::into_inner);
        self.stop.store(true, Ordering::Release);
        self.cond.notify_all();
    }
}

pub struct ClickWorker {
    signal: Arc<SharedSignal>,
    handle: Option<JoinHandle<()>>,
}

impl ClickWorker {
    pub fn start(hwnd: HWND, plan: RunPlan) -> Self {
        let hwnd_addr = hwnd as usize;
        let signal = Arc::new(SharedSignal {
            stop: AtomicBool::new(false),
            mutex: Mutex::new(()),
            cond: Condvar::new(),
        });
        let worker_signal = Arc::clone(&signal);
        let handle = thread::spawn(move || {
            run_loop(hwnd_addr, plan, &worker_signal);
        });
        Self {
            signal,
            handle: Some(handle),
        }
    }

    pub fn stop(mut self) {
        self.signal.request_stop();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for ClickWorker {
    fn drop(&mut self) {
        self.signal.request_stop();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn run_loop(hwnd_addr: usize, plan: RunPlan, signal: &SharedSignal) {
    let hwnd = hwnd_addr as HWND;
    let interval = Duration::from_millis(plan.interval_ms.max(1));
    let mut sent: u32 = 0;
    let target = match plan.repeat_mode {
        RepeatMode::UntilStopped => None,
        RepeatMode::Count(n) => Some(n.max(1)),
    };

    // Wait one full interval before clicking when user triggered via mouse click on Start so they
    // aren't clicking inside our Start button region; for very short intervals keep a small grace?
    // Wait: OP Auto Clicker waits or starts immediately on hotkey; a crisp immediate click if target
    // is fixed, or waiting 1 interval (capped nicely? No, exact interval or immediate 1st click) —
    // standard behavior: wait `interval` before each step OR perform first click right after a tiny pause
    // Wait: waiting `interval` before each click OR clicking immediately on start makes long intervals
    // (e.g. 5s) feel sluggish vs responsive! Wait: if `Current` location, user might have clicked `Start`
    // button (now disabled), waiting 120ms if triggered by pointer vs immediate click on hotkey?
    // Keeping OP Auto Clicker behavior: execute click -> check finished -> sleep interval.
    let mut next_tick = Instant::now();

    while !signal.stop.load(Ordering::Acquire) {
        if !emit_click(plan, signal) {
            // SAFETY: Posting thread-safe integer status code to live main HWND.
            unsafe {
                PostMessageW(hwnd, WM_APP_CLICK_BLOCKED, sent as WPARAM, 0);
            }
            break;
        }

        sent = sent.saturating_add(1);
        let finished = target.is_some_and(|limit| sent >= limit);

        // SAFETY: Posting click tally update to main window handle.
        unsafe {
            PostMessageW(
                hwnd,
                WM_APP_CLICK_TICK,
                sent as WPARAM,
                LPARAM::from(finished),
            );
        }

        if finished || signal.stop.load(Ordering::Acquire) {
            break;
        }

        next_tick += interval;
        let now = Instant::now();
        if now > next_tick {
            next_tick = now;
        }
        if !sleep_until_interruptible(next_tick, signal) {
            break;
        }
    }
}

fn sleep_until_interruptible(deadline: Instant, signal: &SharedSignal) -> bool {
    loop {
        if signal.stop.load(Ordering::Acquire) {
            return false;
        }
        let now = Instant::now();
        if now >= deadline {
            return true;
        }
        let remaining = deadline - now;
        if remaining > Duration::from_millis(4) {
            let sleep_chunk = remaining - Duration::from_millis(2);
            if let Ok(guard) = signal.mutex.lock() {
                if signal.stop.load(Ordering::Acquire) {
                    return false;
                }
                let _ = signal.cond.wait_timeout(guard, sleep_chunk);
            }
        } else {
            // Short final spin/yield keeps sub-10ms click intervals accurate without burning idle CPU.
            thread::yield_now();
        }
    }
}

fn button_flags(button: MouseButton) -> (u32, u32) {
    match button {
        MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    }
}

fn mouse_input(flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn emit_click(plan: RunPlan, signal: &SharedSignal) -> bool {
    if plan.cursor_mode == CursorMode::Fixed {
        // SAFETY: Moves pointer to explicit virtual screen coordinate on active desktop.
        let moved = unsafe { SetCursorPos(plan.fixed_x, plan.fixed_y) };
        if moved == 0 {
            return false;
        }
    }

    let (down, up) = button_flags(plan.button);
    let pair = [mouse_input(down), mouse_input(up)];
    // SAFETY: Valid 2-element stack array passed to SendInput with matching struct stride.
    let sent_first = unsafe { SendInput(2, pair.as_ptr(), size_of::<INPUT>() as i32) };
    if sent_first != 2 {
        return false;
    }

    if plan.click_type == ClickType::Double {
        let gap_ms = (plan.interval_ms / 4).clamp(2, 16);
        let second_at = Instant::now() + Duration::from_millis(gap_ms);
        if !sleep_until_interruptible(second_at, signal) {
            return true;
        }
        // SAFETY: Valid 2-element stack array passed to SendInput for second half of double-click.
        let sent_second = unsafe { SendInput(2, pair.as_ptr(), size_of::<INPUT>() as i32) };
        if sent_second != 2 {
            return false;
        }
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_is_not_lost_while_worker_goes_to_sleep() {
        for round in 0..3000_u32 {
            let worker_signal = Arc::new(SharedSignal {
                stop: AtomicBool::new(false),
                mutex: Mutex::new(()),
                cond: Condvar::new(),
            });
            let sleeper = Arc::clone(&worker_signal);
            let ready = Arc::new(AtomicBool::new(false));
            let started = Arc::clone(&ready);
            let handle = thread::spawn(move || {
                started.store(true, Ordering::Release);
                sleep_until_interruptible(Instant::now() + Duration::from_secs(3), &sleeper);
            });
            while !ready.load(Ordering::Acquire) {
                std::hint::spin_loop();
            }
            for _ in 0..(round % 400) {
                std::hint::spin_loop();
            }
            let worker = ClickWorker {
                signal: worker_signal,
                handle: Some(handle),
            };
            let stopping = Instant::now();
            worker.stop();
            assert!(
                stopping.elapsed() < Duration::from_secs(1),
                "stop hung on round {round}"
            );
        }
    }
}
