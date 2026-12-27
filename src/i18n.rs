use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Uk,
    Ru,
}

impl Lang {
    #[cfg(test)]
    pub const ALL: [Lang; 3] = [Lang::En, Lang::Uk, Lang::Ru];

    pub fn detect() -> Self {
        // SAFETY: Querying thread-safe OS default UI LANGID requires no pointers.
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        Self::from_primary_lang_id(lang_id & 0x03ff)
    }

    pub const fn from_primary_lang_id(primary: u16) -> Self {
        match primary {
            0x22 => Self::Uk,
            0x19 => Self::Ru,
            _ => Self::En,
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Uk => "uk",
            Self::Ru => "ru",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "en" => Some(Self::En),
            "uk" | "ua" => Some(Self::Uk),
            "ru" => Some(Self::Ru),
            _ => None,
        }
    }

    pub const fn pill_label(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Uk => "UK",
            Self::Ru => "RU",
        }
    }

    pub const fn strings(self) -> &'static Strings {
        match self {
            Self::En => &EN,
            Self::Uk => &UK,
            Self::Ru => &RU,
        }
    }
}

pub struct Strings {
    pub window_title: &'static str,
    pub heading: &'static str,
    pub subtitle: &'static str,
    pub sec_interval: &'static str,
    pub sec_options: &'static str,
    pub sec_repeat: &'static str,
    pub sec_cursor: &'static str,
    pub unit_hours: &'static str,
    pub unit_mins: &'static str,
    pub unit_secs: &'static str,
    pub unit_ms: &'static str,
    pub btn_left: &'static str,
    pub btn_right: &'static str,
    pub btn_middle: &'static str,
    pub type_single: &'static str,
    pub type_double: &'static str,
    pub repeat_count: &'static str,
    pub repeat_times: &'static str,
    pub repeat_until: &'static str,
    pub cursor_current: &'static str,
    pub cursor_fixed: &'static str,
    pub pick_btn: &'static str,
    pub start_btn: &'static str,
    pub stop_btn: &'static str,
    pub hotkey_btn: &'static str,
    pub hotkey_reset_btn: &'static str,
    pub hotkey_listen: &'static str,
    pub topmost_label: &'static str,
    pub phase_ready: &'static str,
    pub phase_running: &'static str,
    pub phase_capture: &'static str,
    pub phase_picking: &'static str,
    pub phase_stopped: &'static str,
    pub phase_done: &'static str,
    pub phase_warning: &'static str,
    pub ready_detail_prefix: &'static str,
    pub running_current_detail: &'static str,
    pub running_fixed_detail: &'static str,
    pub capture_detail: &'static str,
    pub picking_detail: &'static str,
    pub stopped_detail: &'static str,
    pub done_detail: &'static str,
    pub hotkey_busy_detail: &'static str,
    pub invalid_number_detail: &'static str,
    pub invalid_hotkey_detail: &'static str,
    pub clicks_blocked_detail: &'static str,
    pub picker_hint: &'static str,
}

static EN: Strings = Strings {
    window_title: "NTE BOX · Auto Clicker",
    heading: "Auto Clicker",
    subtitle: "NTE BOX · Windows utility",
    sec_interval: "Click interval",
    sec_options: "Click options",
    sec_repeat: "Click repeat",
    sec_cursor: "Cursor position",
    unit_hours: "hrs",
    unit_mins: "mins",
    unit_secs: "secs",
    unit_ms: "ms",
    btn_left: "Left",
    btn_right: "Right",
    btn_middle: "Middle",
    type_single: "Single",
    type_double: "Double",
    repeat_count: "Repeat",
    repeat_times: "times",
    repeat_until: "Repeat until stopped",
    cursor_current: "Current cursor",
    cursor_fixed: "Coords",
    pick_btn: "Pick...",
    start_btn: "Start",
    stop_btn: "Stop",
    hotkey_btn: "Hotkey",
    hotkey_reset_btn: "Reset F6",
    hotkey_listen: "Press new key...",
    topmost_label: "Always on top",
    phase_ready: "Ready",
    phase_running: "Clicking active",
    phase_capture: "Set new hotkey",
    phase_picking: "Picking coordinates",
    phase_stopped: "Stopped",
    phase_done: "Completed",
    phase_warning: "Warning",
    ready_detail_prefix: "Press Start or hotkey",
    running_current_detail: "Clicking at live cursor position.",
    running_fixed_detail: "Clicking fixed screen target",
    capture_detail: "Press any key or Ctrl/Alt/Shift combo (Esc to cancel).",
    picking_detail: "Click any point on screen. Esc or right-click cancels.",
    stopped_detail: "Clicking paused. Adjust options or start again.",
    done_detail: "Target click count finished.",
    hotkey_busy_detail: "is in use by another app. Use Start or pick another key.",
    invalid_number_detail: "Check numeric values (repeat >= 1, interval >= 1 ms).",
    invalid_hotkey_detail: "Key is reserved by Windows. Try F1-F12, a letter, digit, or combo.",
    clicks_blocked_detail:
        "Windows blocked synthetic clicks (target window may run as Administrator).",
    picker_hint: "Left-click anywhere to pick target (X, Y)   •   Right-click or Esc to cancel",
};

static UK: Strings = Strings {
    window_title: "NTE BOX · Автоклікер",
    heading: "Автоклікер",
    subtitle: "NTE BOX · Утиліта Windows",
    sec_interval: "Інтервал кліків",
    sec_options: "Параметри кліку",
    sec_repeat: "Повтор кліків",
    sec_cursor: "Позиція курсора",
    unit_hours: "год",
    unit_mins: "хв",
    unit_secs: "сек",
    unit_ms: "мс",
    btn_left: "Ліва",
    btn_right: "Права",
    btn_middle: "Середня",
    type_single: "Одиночний",
    type_double: "Подвійний",
    repeat_count: "Повтор",
    repeat_times: "разів",
    repeat_until: "Повторювати до зупинки",
    cursor_current: "За курсором",
    cursor_fixed: "Точка",
    pick_btn: "Обрати",
    start_btn: "Старт",
    stop_btn: "Стоп",
    hotkey_btn: "Клавіша",
    hotkey_reset_btn: "Скинути F6",
    hotkey_listen: "Натисніть нову клавішу...",
    topmost_label: "Поверх вікон",
    phase_ready: "Готовий до роботи",
    phase_running: "Клікер працює",
    phase_capture: "Зміна гарячої клавіші",
    phase_picking: "Вибір точки на екрані",
    phase_stopped: "Зупинено",
    phase_done: "Серію завершено",
    phase_warning: "Увага",
    ready_detail_prefix: "Натисніть Старт або клавішу",
    running_current_detail: "Кліки виконуються в поточній позиції курсора.",
    running_fixed_detail: "Кліки виконуються у точку",
    capture_detail: "Натисніть потрібну клавішу або з Ctrl/Alt/Shift (Esc — скасувати).",
    picking_detail: "Клікніть у потрібну точку екрана. Esc або ПКМ скасує.",
    stopped_detail: "Клікер зупинено. Можна змінити параметри або запустити знову.",
    done_detail: "Задана серія кліків виконана повністю.",
    hotkey_busy_detail: "зайнята іншою програмою. Натисніть Старт або оберіть іншу.",
    invalid_number_detail: "Перевірте числа (повторів >= 1, інтервал >= 1 мс).",
    invalid_hotkey_detail: "Клавіша зайнята системою. Оберіть F1-F12, літеру, цифру чи комбінацію.",
    clicks_blocked_detail:
        "Windows заблокувала клік (можливо, вікно запущене від імені адміністратора).",
    picker_hint: "ЛКМ — обрати точку (X, Y) на екрані   •   ПКМ або Esc — скасувати",
};

static RU: Strings = Strings {
    window_title: "NTE BOX · Автокликер",
    heading: "Автокликер",
    subtitle: "NTE BOX · Утилита Windows",
    sec_interval: "Интервал кликов",
    sec_options: "Параметры клика",
    sec_repeat: "Повтор кликов",
    sec_cursor: "Позиция курсора",
    unit_hours: "ч",
    unit_mins: "мин",
    unit_secs: "сек",
    unit_ms: "мс",
    btn_left: "Левая",
    btn_right: "Правая",
    btn_middle: "Средняя",
    type_single: "Одиночный",
    type_double: "Двойной",
    repeat_count: "Повтор",
    repeat_times: "раз",
    repeat_until: "Повторять до остановки",
    cursor_current: "Под курсором",
    cursor_fixed: "Точка",
    pick_btn: "Выбрать",
    start_btn: "Старт",
    stop_btn: "Стоп",
    hotkey_btn: "Клавиша",
    hotkey_reset_btn: "Сброс F6",
    hotkey_listen: "Нажмите новую клавишу...",
    topmost_label: "Поверх окон",
    phase_ready: "Готов к работе",
    phase_running: "Кликер работает",
    phase_capture: "Смена горячей клавиши",
    phase_picking: "Выбор точки на экране",
    phase_stopped: "Остановлено",
    phase_done: "Серия завершена",
    phase_warning: "Внимание",
    ready_detail_prefix: "Нажмите Старт или клавишу",
    running_current_detail: "Клики выполняются в текущей позиции курсора.",
    running_fixed_detail: "Клики выполняются в точку",
    capture_detail: "Нажмите нужную клавишу или с Ctrl/Alt/Shift (Esc — отмена).",
    picking_detail: "Кликните в нужную точку экрана. Esc или ПКМ отменит.",
    stopped_detail: "Клики остановлены. Измените настройки или запустите снова.",
    done_detail: "Заданное количество кликов выполнено.",
    hotkey_busy_detail: "занята другой программой. Нажмите Старт или выберите другую.",
    invalid_number_detail: "Проверьте значения (повторов >= 1, интервал >= 1 мс).",
    invalid_hotkey_detail: "Клавиша зарезервирована. Выберите F1-F12, букву, цифру или сочетание.",
    clicks_blocked_detail:
        "Windows заблокировала клик (возможно, целевое окно запущено от администратора).",
    picker_hint: "ЛКМ — выбрать точку (X, Y) на экране   •   ПКМ или Esc — отмена",
};

#[cfg(test)]
mod tests {
    use super::Lang;

    #[test]
    fn maps_primary_lang_ids_accurately() {
        assert_eq!(Lang::from_primary_lang_id(0x22), Lang::Uk);
        assert_eq!(Lang::from_primary_lang_id(0x19), Lang::Ru);
        assert_eq!(Lang::from_primary_lang_id(0x09), Lang::En);
        assert_eq!(Lang::from_primary_lang_id(0x07), Lang::En);
    }

    #[test]
    fn parses_codes_case_insensitively() {
        assert_eq!(Lang::from_code("EN"), Some(Lang::En));
        assert_eq!(Lang::from_code("uk"), Some(Lang::Uk));
        assert_eq!(Lang::from_code("UA"), Some(Lang::Uk));
        assert_eq!(Lang::from_code(" ru "), Some(Lang::Ru));
        assert_eq!(Lang::from_code("fr"), None);
    }

    #[test]
    fn all_translations_have_non_empty_strings() {
        for lang in Lang::ALL {
            let s = lang.strings();
            assert!(!s.window_title.is_empty());
            assert!(!s.heading.is_empty());
            assert!(!s.subtitle.is_empty());
            assert!(!s.sec_interval.is_empty());
            assert!(!s.sec_options.is_empty());
            assert!(!s.sec_repeat.is_empty());
            assert!(!s.sec_cursor.is_empty());
            assert!(!s.start_btn.is_empty());
            assert!(!s.stop_btn.is_empty());
            assert!(!s.hotkey_btn.is_empty());
            assert!(!s.picker_hint.is_empty());
        }
    }
}
