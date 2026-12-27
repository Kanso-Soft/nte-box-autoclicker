use std::path::PathBuf;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, VK_F6};

use crate::i18n::Lang;

pub const MIN_INTERVAL_MS: u64 = 1;
pub const MAX_INTERVAL_MS: u64 = 86_400_000;
pub const MIN_REPEAT_COUNT: u32 = 1;
pub const MAX_REPEAT_COUNT: u32 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl MouseButton {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Middle => "middle",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            "middle" => Some(Self::Middle),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickType {
    Single,
    Double,
}

impl ClickType {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Double => "double",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "single" => Some(Self::Single),
            "double" => Some(Self::Double),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepeatMode {
    UntilStopped,
    Count(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorMode {
    Current,
    Fixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntervalParts {
    pub hours: u32,
    pub mins: u32,
    pub secs: u32,
    pub ms: u32,
}

impl Default for IntervalParts {
    fn default() -> Self {
        Self {
            hours: 0,
            mins: 0,
            secs: 0,
            ms: 100,
        }
    }
}

impl IntervalParts {
    pub fn total_ms(self) -> Option<u64> {
        let total = u64::from(self.hours)
            .saturating_mul(3_600_000)
            .saturating_add(u64::from(self.mins).saturating_mul(60_000))
            .saturating_add(u64::from(self.secs).saturating_mul(1_000))
            .saturating_add(u64::from(self.ms));
        if (MIN_INTERVAL_MS..=MAX_INTERVAL_MS).contains(&total) {
            Some(total)
        } else {
            None
        }
    }

    pub fn format_summary(self, lang: Lang) -> String {
        let s = lang.strings();
        let total = self.total_ms().unwrap_or(0);
        if total == 0 {
            return format!("0 {}", s.unit_ms);
        }
        let has_coarse = self.hours > 0 || self.mins > 0 || self.secs > 0;
        let mut parts = Vec::new();
        if self.hours > 0 {
            parts.push(format!("{}{}", self.hours, s.unit_hours));
        }
        if self.mins > 0 {
            parts.push(format!("{}{}", self.mins, s.unit_mins));
        }
        if self.secs > 0 {
            parts.push(format!("{}{}", self.secs, s.unit_secs));
        }
        if self.ms > 0 || parts.is_empty() {
            parts.push(format!("{} {}", self.ms, s.unit_ms));
        }
        if has_coarse {
            format!("{} ({total} {})", parts.join(" "), s.unit_ms)
        } else {
            parts.join(" ")
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub modifiers: u32,
    pub vk: u32,
}

impl Default for Hotkey {
    fn default() -> Self {
        Self {
            modifiers: 0,
            vk: VK_F6 as u32,
        }
    }
}

impl Hotkey {
    pub fn is_valid_trigger(vk: u32, modifiers: u32) -> bool {
        // Ignore pure modifiers, mouse buttons, Escape, PrintScreen, and system keys.
        let is_pure_modifier = matches!(
            vk,
            0x10..=0x12 | 0x5B..=0x5D | 0xA0..=0xA5
        );
        let is_mouse = matches!(vk, 0x01 | 0x02 | 0x04..=0x06);
        let is_reserved_nav = matches!(vk, 0x1B | 0x2C | 0x13..=0x14 | 0x91) && modifiers == 0
            || (matches!(vk, 0x08 | 0x09 | 0x0D) && modifiers == 0);
        if is_pure_modifier || is_mouse || is_reserved_nav {
            return false;
        }
        matches!(
            vk,
            0x20..=0x28 | 0x2D..=0x2E | 0x30..=0x39 | 0x41..=0x5A | 0x60..=0x6F | 0x70..=0x87
        ) || (vk == 0x13 && modifiers == 0)
    }

    pub fn format_label(self) -> String {
        let mut out = String::new();
        if self.modifiers & MOD_CONTROL != 0 {
            out.push_str("Ctrl+");
        }
        if self.modifiers & MOD_ALT != 0 {
            out.push_str("Alt+");
        }
        if self.modifiers & MOD_SHIFT != 0 {
            out.push_str("Shift+");
        }
        out.push_str(&format_vk(self.vk));
        out
    }
}

pub fn format_vk(vk: u32) -> String {
    match vk {
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => {
            let ch = char::from_u32(vk).unwrap_or('?');
            ch.to_string()
        }
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x6A => "Num*".into(),
        0x6B => "Num+".into(),
        0x6D => "Num-".into(),
        0x6E => "Num.".into(),
        0x6F => "Num/".into(),
        0x20 => "Space".into(),
        0x21 => "PgUp".into(),
        0x22 => "PgDn".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2D => "Ins".into(),
        0x2E => "Del".into(),
        0x08 => "Back".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x13 => "Pause".into(),
        _ => format!("VK_{vk:02X}"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppConfig {
    pub lang: Lang,
    pub interval: IntervalParts,
    pub button: MouseButton,
    pub click_type: ClickType,
    pub repeat_mode: RepeatMode,
    pub repeat_count: u32,
    pub cursor_mode: CursorMode,
    pub fixed_x: i32,
    pub fixed_y: i32,
    pub hotkey: Hotkey,
    pub topmost: bool,
}

impl AppConfig {
    pub fn with_detected_lang() -> Self {
        Self {
            lang: Lang::detect(),
            interval: IntervalParts::default(),
            button: MouseButton::Left,
            click_type: ClickType::Single,
            repeat_mode: RepeatMode::UntilStopped,
            repeat_count: 10,
            cursor_mode: CursorMode::Current,
            fixed_x: 0,
            fixed_y: 0,
            hotkey: Hotkey::default(),
            topmost: false,
        }
    }

    pub fn serialize(&self) -> String {
        let repeat_kind = match self.repeat_mode {
            RepeatMode::UntilStopped => "until_stopped",
            RepeatMode::Count(_) => "count",
        };
        let cursor_kind = match self.cursor_mode {
            CursorMode::Current => "current",
            CursorMode::Fixed => "fixed",
        };
        format!(
            "lang={}\nhours={}\nmins={}\nsecs={}\nms={}\nbutton={}\nclick_type={}\nrepeat_mode={}\nrepeat_count={}\ncursor_mode={}\nfixed_x={}\nfixed_y={}\nhotkey_mod={}\nhotkey_vk={}\ntopmost={}\n",
            self.lang.code(),
            self.interval.hours,
            self.interval.mins,
            self.interval.secs,
            self.interval.ms,
            self.button.code(),
            self.click_type.code(),
            repeat_kind,
            self.repeat_count.clamp(MIN_REPEAT_COUNT, MAX_REPEAT_COUNT),
            cursor_kind,
            self.fixed_x,
            self.fixed_y,
            self.hotkey.modifiers,
            self.hotkey.vk,
            u8::from(self.topmost),
        )
    }

    pub fn apply_serialized(&mut self, text: &str) {
        let mut wants_count_repeat = false;
        for line in text.lines() {
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let val = val.trim();
            match key {
                "lang" => {
                    if let Some(lang) = Lang::from_code(val) {
                        self.lang = lang;
                    }
                }
                "hours" => {
                    if let Ok(n) = val.parse::<u32>() {
                        self.interval.hours = n.min(24);
                    }
                }
                "mins" => {
                    if let Ok(n) = val.parse::<u32>() {
                        self.interval.mins = n.min(59_999);
                    }
                }
                "secs" => {
                    if let Ok(n) = val.parse::<u32>() {
                        self.interval.secs = n.min(86_400);
                    }
                }
                "ms" => {
                    if let Ok(n) = val.parse::<u32>() {
                        self.interval.ms = n.min(86_400_000);
                    }
                }
                "button" => {
                    if let Some(btn) = MouseButton::from_code(val) {
                        self.button = btn;
                    }
                }
                "click_type" => {
                    if let Some(ct) = ClickType::from_code(val) {
                        self.click_type = ct;
                    }
                }
                "repeat_mode" => {
                    wants_count_repeat = val == "count";
                }
                "repeat_count" => {
                    if let Ok(n) = val.parse::<u32>() {
                        self.repeat_count = n.clamp(MIN_REPEAT_COUNT, MAX_REPEAT_COUNT);
                    }
                }
                "cursor_mode" => {
                    self.cursor_mode = if val == "fixed" {
                        CursorMode::Fixed
                    } else {
                        CursorMode::Current
                    };
                }
                "fixed_x" => {
                    if let Ok(x) = val.parse::<i32>() {
                        self.fixed_x = x.clamp(-32_768, 32_768);
                    }
                }
                "fixed_y" => {
                    if let Ok(y) = val.parse::<i32>() {
                        self.fixed_y = y.clamp(-32_768, 32_768);
                    }
                }
                "hotkey_mod" => {
                    if let Ok(m) = val.parse::<u32>() {
                        self.hotkey.modifiers = m & (MOD_CONTROL | MOD_ALT | MOD_SHIFT);
                    }
                }
                "hotkey_vk" => {
                    if let Ok(vk) = val.parse::<u32>() {
                        if Hotkey::is_valid_trigger(vk, self.hotkey.modifiers) {
                            self.hotkey.vk = vk;
                        }
                    }
                }
                "topmost" => {
                    self.topmost = val == "1" || val.eq_ignore_ascii_case("true");
                }
                _ => {}
            }
        }
        self.repeat_mode = if wants_count_repeat {
            RepeatMode::Count(self.repeat_count)
        } else {
            RepeatMode::UntilStopped
        };
        if self.interval.total_ms().is_none() {
            self.interval = IntervalParts::default();
        }
    }
}

pub fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("NTE-BOX").join("clicker.cfg"))
}

pub fn load_config() -> AppConfig {
    let mut cfg = AppConfig::with_detected_lang();
    if let Some(path) = config_path() {
        if let Ok(content) = std::fs::read_to_string(&path) {
            cfg.apply_serialized(&content);
        }
    }
    cfg
}

pub fn save_config(cfg: &AppConfig) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("cfg.tmp");
    if std::fs::write(&tmp, cfg.serialize()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

pub fn parse_i32_clamped(text: &str, min: i32, max: i32) -> Option<i32> {
    let n = text.trim().parse::<i32>().ok()?;
    if (min..=max).contains(&n) {
        Some(n)
    } else {
        None
    }
}

pub fn parse_u32_clamped(text: &str, min: u32, max: u32) -> Option<u32> {
    let n = text.trim().parse::<u32>().ok()?;
    if (min..=max).contains(&n) {
        Some(n)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_total_handles_bounds_and_units() {
        let parts = IntervalParts {
            hours: 1,
            mins: 2,
            secs: 3,
            ms: 45,
        };
        assert_eq!(parts.total_ms(), Some(3_723_045));

        let zero = IntervalParts {
            hours: 0,
            mins: 0,
            secs: 0,
            ms: 0,
        };
        assert_eq!(zero.total_ms(), None);

        let over = IntervalParts {
            hours: 25,
            mins: 0,
            secs: 0,
            ms: 0,
        };
        assert_eq!(over.total_ms(), None);

        let sub_sec = IntervalParts::default();
        assert_eq!(sub_sec.format_summary(Lang::En), "100 ms");
        assert_eq!(
            parts.format_summary(Lang::En),
            "1hrs 2mins 3secs 45 ms (3723045 ms)"
        );
    }

    #[test]
    fn hotkey_formatting_and_validation() {
        let f6 = Hotkey::default();
        assert_eq!(f6.format_label(), "F6");
        assert!(Hotkey::is_valid_trigger(0x75, 0));

        let combo = Hotkey {
            modifiers: MOD_CONTROL | MOD_SHIFT,
            vk: b'K' as u32,
        };
        assert_eq!(combo.format_label(), "Ctrl+Shift+K");
        assert!(Hotkey::is_valid_trigger(combo.vk, combo.modifiers));

        assert!(!Hotkey::is_valid_trigger(0x1B, 0)); // Esc
        assert!(!Hotkey::is_valid_trigger(0x11, 0)); // Pure Ctrl
        assert!(!Hotkey::is_valid_trigger(0x01, 0)); // LBUTTON
    }

    #[test]
    fn config_roundtrip_preserves_negative_coords_and_settings() {
        let cfg = AppConfig {
            lang: Lang::Uk,
            interval: IntervalParts {
                hours: 0,
                mins: 1,
                secs: 5,
                ms: 250,
            },
            button: MouseButton::Middle,
            click_type: ClickType::Double,
            repeat_mode: RepeatMode::Count(42),
            repeat_count: 42,
            cursor_mode: CursorMode::Fixed,
            fixed_x: -1280,
            fixed_y: 440,
            hotkey: Hotkey {
                modifiers: MOD_CONTROL,
                vk: 0x77, // F8
            },
            topmost: true,
        };

        let mut parsed = AppConfig::with_detected_lang();
        parsed.apply_serialized(&cfg.serialize());
        assert_eq!(parsed, cfg);
    }
}
