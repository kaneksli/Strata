//! Каталог функций STRATA. Описания показываются в интерфейсе рядом
//! с каждой функцией: что она делает и что нужно для работы.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    MustHave,
    Advanced,
    Experimental,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Keyboard,
    Mouse,
    Both,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Feature {
    pub id: &'static str,
    pub title: &'static str,
    /// Что функция делает, простыми словами.
    pub description: &'static str,
    pub priority: Priority,
    pub scope: Scope,
    /// Нужна ли поддержка конкретной модели устройства.
    pub needs_device_support: bool,
    /// Этап разработки (1–9), на котором функция начинает работать целиком.
    pub stage: u8,
}

macro_rules! f {
    ($id:expr, $t:expr, $d:expr, $p:ident, $s:ident, $st:expr, $hw:expr) => {
        Feature {
            id: $id,
            title: $t,
            description: $d,
            priority: Priority::$p,
            scope: Scope::$s,
            needs_device_support: $hw,
            stage: $st,
        }
    };
}

/// Текущий этап разработки. Функции с `stage` не больше этого значения работают целиком.
pub const CURRENT_STAGE: u8 = 4;

pub const FEATURES: &[Feature] = &[
    f!("context_layers", "Context Layers",
       "Настройки собираются из слоёв: базовый, слой игры или программы, слой режима и временный слой, пока зажата клавиша. Верхний слой побеждает, и в интерфейсе видно, какой именно сработал.",
       MustHave, Both, 4, false),
    f!("key_behaviors", "Key Behaviors",
       "Одна клавиша или кнопка мыши выполняет разные действия: нажатие, удержание, двойное нажатие.",
       MustHave, Both, 4, false),
    f!("game_modes", "Game Modes",
       "Готовые наборы слоёв для FPS, MOBA, RPG, RTS и работы. Это стартовые шаблоны, которые вы правите под себя.",
       MustHave, Both, 5, false),
    f!("device_passport", "Device Passport",
       "Карточка устройства: производитель, модель, VID/PID и список того, что приложение реально может с ним делать. Недоступное отмечено вместе с причиной.",
       MustHave, Both, 3, false),
    f!("pointer_guard", "Pointer Guard",
       "Для каждого профиля задаёт скорость указателя Windows и повышенную точность (ускорение). Работает на любой мыши через системные настройки.",
       MustHave, Mouse, 4, false),
    f!("fair_play_shield", "Fair Play Shield",
       "Два режима работы. Активный: ремап и макросы через системные хуки. Пассивный: только чтение ввода, без перехвата и инъекций, для игр с античитом. Функций с нечестным преимуществом (компенсация отдачи, автострельба) нет.",
       MustHave, Both, 4, false),
    f!("macro_studio", "Macro Studio",
       "Визуальный редактор макросов: запись, правка задержек, условия, привязка к слою. Есть аварийная клавиша и автоматическое отпускание всех клавиш при сбое.",
       MustHave, Both, 5, false),
    f!("input_analytics", "Session Journal и Input Analytics",
       "Статистика сессий: длительность, нажатий в минуту, пробег мыши, частота клавиш, падение темпа со временем. Текст, который вы печатаете, не сохраняется, данные остаются на вашем компьютере.",
       MustHave, Both, 5, false),
    f!("signal_lab", "Signal Lab",
       "Измеряет реальную частоту опроса мыши и джиттер, находит двойные срабатывания (дребезг) переключателей клавиатуры и мыши. Подсказывает, когда свитч изнашивается.",
       Advanced, Both, 5, false),
    f!("flight_recorder", "Input Flight Recorder",
       "Хранит в памяти последние секунды ввода. По горячей клавише сохраняет их, и вы разбираете их на таймлайне. Работает только локально и только в игровом контексте.",
       Advanced, Both, 5, false),
    f!("ergo_radar", "Ergo Radar и Rebind Advisor",
       "Считает нагрузку на пальцы и кисти и предлагает перенести частые действия на удобные места. Использует простые эвристики по вашей статистике.",
       Advanced, Keyboard, 5, false),
    f!("time_machine", "Profile Time Machine",
       "Профили сохраняются версиями. Видно, что изменилось, и можно откатиться одним нажатием.",
       Advanced, Both, 6, false),
    f!("sens_bridge", "Sens Bridge",
       "Пересчитывает чувствительность мыши между играми так, чтобы поворот на 360° занимал то же расстояние (cm/360). Таблица коэффициентов лежит в открытом TOML-файле.",
       Advanced, Mouse, 5, false),
    f!("radial_overlay", "Radial Overlay",
       "Удержание клавиши открывает радиальное меню действий и индикатор активного слоя в прозрачном окне поверх экрана. В эксклюзивном полноэкранном режиме игры оверлей не виден.",
       Advanced, Both, 7, false),
    f!("hardware_adapters", "Hardware Adapters",
       "Управление DPI, частотой опроса, подсветкой и встроенной памятью через адаптеры под конкретные модели. Появляются только после проверки протокола на реальном устройстве.",
       Advanced, Both, 5, true),
    f!("layer_glow", "Layer Glow",
       "Подсветка показывает активный слой: цвет и зоны меняются вместе с контекстом. Нужна подсветка с доступным программным интерфейсом.",
       Advanced, Keyboard, 5, true),
    f!("safe_sharing", "Безопасный обмен профилями",
       "Профили экспортируются в файл .strata. При импорте файл проверяется, а макросы показываются вам и сами не запускаются.",
       Advanced, Both, 6, false),
    f!("per_device_remap", "Per-device Remap",
       "Вторая клавиатура или цифровой блок работает как макропад. Различие устройств идёт через Raw Input, но Windows не умеет подавлять клавишу для одного устройства, поэтому функция зависит от хуков и может быть нестабильной.",
       Experimental, Keyboard, 5, false),
    f!("openrgb_bridge", "OpenRGB Bridge",
       "Необязательное подключение к OpenRGB для устройств, подсветку которых иначе не включить.",
       Experimental, Both, 5, true),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_unique_and_descriptions_present() {
        let mut ids = HashSet::new();
        for f in FEATURES {
            assert!(ids.insert(f.id), "дубликат {}", f.id);
            assert!(
                f.description.chars().count() > 30,
                "короткое описание у {}",
                f.id
            );
        }
        assert_eq!(FEATURES.len(), 19);
        assert!(FEATURES.iter().all(|f| (1..=9).contains(&f.stage)));
    }
}
