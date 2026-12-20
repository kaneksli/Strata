use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Keyboard,
    Mouse,
}

/// То, что система сообщает об устройстве.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeviceInfo {
    pub vendor_id: u16,
    pub product_id: u16,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub kind: DeviceKind,
}

impl DeviceInfo {
    /// Название и производитель в нижнем регистре для сопоставления.
    pub fn haystack(&self) -> String {
        format!(
            "{} {}",
            self.manufacturer.as_deref().unwrap_or(""),
            self.product.as_deref().unwrap_or("")
        )
        .to_lowercase()
    }
}
