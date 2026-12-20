use serde::{Deserialize, Serialize};

/// Идентификатор физической клавиши или кнопки мыши, например "KeyW", "MouseSide1".
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct InputId(pub String);

impl InputId {
    pub fn new(s: &str) -> Self {
        Self(s.to_owned())
    }
}

/// Что происходит при срабатывании привязки.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", content = "value")]
pub enum Action {
    /// Слой ничего не говорит о клавише: решение берётся из слоя ниже.
    #[default]
    Transparent,
    /// Клавиша подавляется.
    Block,
    /// Нажать другую клавишу.
    Key(InputId),
    /// Нажать сочетание.
    Chord(Vec<InputId>),
    /// Запустить макрос по идентификатору.
    RunMacro(String),
    /// Переключить слой (вкл/выкл).
    ToggleLayer(String),
    /// Слой активен, пока клавиша удерживается.
    HoldLayer(String),
}

/// Жест, по которому выбирается действие.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    Tap,
    Hold,
    DoubleTap,
}

/// Привязка: одна клавиша — до трёх действий по жесту.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub input: InputId,
    #[serde(default)]
    pub tap: Action,
    #[serde(default)]
    pub hold: Action,
    #[serde(default)]
    pub double_tap: Action,
}

impl Binding {
    pub fn action_for(&self, g: Gesture) -> &Action {
        match g {
            Gesture::Tap => &self.tap,
            Gesture::Hold => &self.hold,
            Gesture::DoubleTap => &self.double_tap,
        }
    }
}

/// Настройки указателя Windows (работают на любой мыши).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointerSettings {
    /// 1..=20, как в панели управления Windows (по умолчанию 10).
    pub speed: u8,
    /// «Повышенная точность установки указателя» (ускорение).
    pub enhance_precision: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: String,
    pub name: String,
    /// Больше — важнее. Слой `base` имеет приоритет 0.
    pub priority: u8,
    #[serde(default)]
    pub bindings: Vec<Binding>,
    #[serde(default)]
    pub pointer: Option<PointerSettings>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GameMode {
    Fps,
    Moba,
    Rpg,
    Rts,
    Work,
}

impl GameMode {
    pub const ALL: [GameMode; 5] = [
        GameMode::Fps,
        GameMode::Moba,
        GameMode::Rpg,
        GameMode::Rts,
        GameMode::Work,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            GameMode::Fps => "fps",
            GameMode::Moba => "moba",
            GameMode::Rpg => "rpg",
            GameMode::Rts => "rts",
            GameMode::Work => "work",
        }
    }
}

/// Условие включения слоя. Задано несколько полей — должны совпасть все.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Matcher {
    /// Имя процесса, без учёта регистра: "cs2.exe".
    #[serde(default)]
    pub process: Option<String>,
    /// Подстрока заголовка окна, без учёта регистра.
    #[serde(default)]
    pub window_title_contains: Option<String>,
    #[serde(default)]
    pub mode: Option<GameMode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextRule {
    pub layer: String,
    pub when: Matcher,
}

/// Текущий контекст, который сообщает платформенный слой.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context {
    pub process: Option<String>,
    pub window_title: Option<String>,
    pub mode: Option<GameMode>,
    /// Слои, включённые вручную (ToggleLayer) или удержанием (HoldLayer).
    pub manual_layers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub rules: Vec<ContextRule>,
}

pub const BASE_LAYER_ID: &str = "base";

impl Profile {
    /// Новый профиль с пустым базовым слоем.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            layers: vec![Layer {
                id: BASE_LAYER_ID.into(),
                name: "Base".into(),
                priority: 0,
                bindings: vec![],
                pointer: None,
            }],
            rules: vec![],
        }
    }

    pub fn layer(&self, id: &str) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }
}
