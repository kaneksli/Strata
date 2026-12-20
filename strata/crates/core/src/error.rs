use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("ошибка ввода-вывода: {0}")]
    Io(#[from] std::io::Error),
    #[error("не удалось разобрать профиль: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("не удалось сохранить профиль: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("профиль некорректен: {0}")]
    Invalid(String),
}
