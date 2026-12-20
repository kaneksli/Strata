use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Detection,
    SoftwareRemap,
    PointerSettings,
    SignalMeasurement,
    Dpi,
    PollingRate,
    Lighting,
    OnboardMemory,
}

impl Capability {
    pub fn title(self) -> &'static str {
        match self {
            Capability::Detection => "Обнаружение",
            Capability::SoftwareRemap => "Программный ремап",
            Capability::PointerSettings => "Настройки указателя Windows",
            Capability::SignalMeasurement => "Измерение сигнала (опрос, дребезг)",
            Capability::Dpi => "DPI",
            Capability::PollingRate => "Частота опроса",
            Capability::Lighting => "Подсветка",
            Capability::OnboardMemory => "Встроенная память",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", content = "reason", rename_all = "snake_case")]
pub enum CapabilityState {
    Available,
    /// Недоступно, с объяснением для «паспорта устройства».
    Unavailable(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Capabilities(pub Vec<(Capability, CapabilityState)>);

const NO_PROTOCOL: &str = "Протокол этого устройства не проверен. Управление через вендорский интерфейс отключено, чтобы не отправлять в устройство неизвестные команды.";

/// Возможность в удобном для интерфейса виде.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CapabilityEntry {
    pub id: Capability,
    pub title: &'static str,
    pub available: bool,
    /// Работает, но протокол не проверен именно на этой модели.
    pub experimental: bool,
    pub reason: Option<String>,
}

impl Capabilities {
    pub fn entries(&self) -> Vec<CapabilityEntry> {
        self.0
            .iter()
            .map(|(c, s)| CapabilityEntry {
                id: *c,
                title: c.title(),
                available: matches!(s, CapabilityState::Available),
                experimental: false,
                reason: match s {
                    CapabilityState::Unavailable(r) => Some(r.clone()),
                    CapabilityState::Available => None,
                },
            })
            .collect()
    }

    /// Что работает с любым HID-устройством без вендорского протокола.
    pub fn software_only(is_mouse: bool) -> Self {
        use Capability::*;
        use CapabilityState::*;
        let no = |s: &str| Unavailable(s.to_owned());
        Self(vec![
            (Detection, Available),
            (SoftwareRemap, Available),
            (SignalMeasurement, Available),
            (
                PointerSettings,
                if is_mouse {
                    Available
                } else {
                    no("Относится только к мыши")
                },
            ),
            (Dpi, no(NO_PROTOCOL)),
            (PollingRate, no(NO_PROTOCOL)),
            (Lighting, no(NO_PROTOCOL)),
            (OnboardMemory, no(NO_PROTOCOL)),
        ])
    }

    pub fn get(&self, c: Capability) -> Option<&CapabilityState> {
        self.0.iter().find(|(k, _)| *k == c).map(|(_, v)| v)
    }

    pub fn has(&self, c: Capability) -> bool {
        matches!(self.get(c), Some(CapabilityState::Available))
    }
}
