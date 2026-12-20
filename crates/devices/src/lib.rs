//! Устройства и адаптеры. Базовый уровень (обнаружение, ремап, макросы,
//! аналитика) работает с любой HID-периферией. Всё, что требует
//! вендорского протокола (DPI, опрос, подсветка, память), выдаётся только
//! адаптером, чей протокол проверен на реальном устройстве.

pub mod adapter;
pub mod capability;
pub mod descriptor;
pub mod diff;
pub mod group;
pub mod info;
pub mod lighting;
pub mod passport;

pub use adapter::{default_registry, DeviceAdapter, Registry};
pub use capability::{Capabilities, Capability, CapabilityEntry, CapabilityState};
pub use diff::{diff, DeviceEvent};
pub use group::{group, HidInterface, LogicalDevice};
pub use info::{DeviceInfo, DeviceKind};
pub use passport::{passport, InterfaceSummary, Passport};
