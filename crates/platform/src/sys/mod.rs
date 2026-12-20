//! Вызовы ОС. На Windows настоящие, на остальных платформах заглушки,
//! чтобы остальной код собирался и тестировался везде.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
mod stub;
#[cfg(not(windows))]
pub use stub::*;
