//! Ядро STRATA: модель профилей со слоями контекста, движок разрешения
//! действий, хранение в TOML и каталог функций. Здесь нет вызовов ОС.

pub mod engine;
pub mod error;
pub mod features;
pub mod model;
pub mod runtime;
pub mod storage;
pub mod templates;

pub use error::CoreError;
