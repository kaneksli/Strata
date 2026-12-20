//! «Паспорт устройства»: что за устройство и что приложение реально
//! может с ним делать. Недоступное объясняется причиной, а не скрывается.

use crate::adapter::Registry;
use crate::capability::CapabilityEntry;
use crate::descriptor::role;
use crate::group::LogicalDevice;
use crate::info::DeviceKind;
use crate::lighting;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct InterfaceSummary {
    pub interface_number: Option<u8>,
    pub usage_page: u16,
    pub usage: u16,
    pub role: &'static str,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Passport {
    /// "0416:B23C"
    pub id: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub kind: DeviceKind,
    pub display_name: String,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub adapter: String,
    pub capabilities: Vec<CapabilityEntry>,
    pub interfaces: Vec<InterfaceSummary>,
}

pub fn passport(reg: &Registry, dev: &LogicalDevice) -> Passport {
    let info = &dev.info;
    let adapter = reg.select(info);
    let brand = adapter.and_then(|a| a.brand());
    let kind_title = match info.kind {
        DeviceKind::Keyboard => "Клавиатура",
        DeviceKind::Mouse => "Мышь",
    };
    let model = info
        .product
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let display_name = match (brand, model) {
        (Some(b), Some(m)) if !m.to_lowercase().contains(&b.to_lowercase()) => format!("{b} {m}"),
        (_, Some(m)) => m.to_owned(),
        (Some(b), None) => format!("{b}, {}", kind_title.to_lowercase()),
        (None, None) => kind_title.to_owned(),
    };
    let mut interfaces: Vec<InterfaceSummary> = dev
        .interfaces
        .iter()
        .map(|i| InterfaceSummary {
            interface_number: i.interface_number,
            usage_page: i.usage_page,
            usage: i.usage,
            role: role(i.usage_page, i.usage),
            path: i.path.clone(),
        })
        .collect();
    let mut capabilities: Vec<CapabilityEntry> = adapter
        .map(|a| a.capabilities(info).entries())
        .unwrap_or_default();
    if lighting::supported(info, &dev.interfaces) {
        if let Some(c) = capabilities.iter_mut().find(|c| c.title == "Подсветка") {
            c.available = true;
            c.experimental = true;
            c.reason = Some(
                "Команды взяты из публичного разбора протокола для клавиатур с тем же USB ID. \
                 На вашей модели не проверялись."
                    .into(),
            );
        }
    }
    interfaces.sort_by_key(|i| (i.interface_number.unwrap_or(u8::MAX), i.usage_page, i.usage));
    Passport {
        id: format!("{:04X}:{:04X}", info.vendor_id, info.product_id),
        vendor_id: info.vendor_id,
        product_id: info.product_id,
        kind: info.kind,
        display_name,
        manufacturer: info.manufacturer.clone(),
        product: info.product.clone(),
        adapter: adapter.map(|a| a.id().to_owned()).unwrap_or_default(),
        capabilities,
        interfaces,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::default_registry;
    use crate::group::{group, HidInterface};

    fn iface(vid: u16, pid: u16, mi: u8, page: u16, usage: u16) -> HidInterface {
        HidInterface {
            vendor_id: vid,
            product_id: pid,
            interface_number: Some(mi),
            usage_page: page,
            usage,
            manufacturer: None,
            product: None,
            path: None,
        }
    }

    #[test]
    fn owner_mouse_passport() {
        let devs = group(vec![
            iface(0x25A7, 0xFA7C, 1, 1, 6),
            iface(0x25A7, 0xFA7C, 0, 1, 2),
            iface(0x25A7, 0xFA7C, 2, 0xFF00, 1),
        ]);
        let p = passport(&default_registry(), &devs[0]);
        assert_eq!(p.id, "25A7:FA7C");
        assert_eq!(p.kind, DeviceKind::Mouse);
        assert_eq!(p.adapter, "redragon");
        assert_eq!(p.display_name, "Redragon, мышь");
        assert_eq!(p.interfaces[0].role, "Мышь");
        assert!(p.interfaces.iter().any(|i| i.role == "Вендорский канал"));
        let dpi = p.capabilities.iter().find(|c| c.title == "DPI").unwrap();
        assert!(!dpi.available && dpi.reason.is_some());
    }

    #[test]
    fn owner_keyboard_gets_experimental_lighting() {
        let devs = group(vec![
            iface(0x0416, 0xB23C, 0, 1, 6),
            iface(0x0416, 0xB23C, 2, 0xFF1B, 0x91),
        ]);
        let p = passport(&default_registry(), &devs[0]);
        let l = p
            .capabilities
            .iter()
            .find(|c| c.title == "Подсветка")
            .unwrap();
        assert!(l.available && l.experimental);
        // Без вендорского канала подсветка остаётся недоступной.
        let devs = group(vec![iface(0x0416, 0xB23C, 0, 1, 6)]);
        let p = passport(&default_registry(), &devs[0]);
        let l = p
            .capabilities
            .iter()
            .find(|c| c.title == "Подсветка")
            .unwrap();
        assert!(!l.available);
    }

    #[test]
    fn product_name_is_not_duplicated_with_brand() {
        let mut d = group(vec![iface(0x0416, 0xB23C, 0, 1, 6)]).remove(0);
        d.info.product = Some("ZET GAMING Blade".into());
        assert_eq!(
            passport(&default_registry(), &d).display_name,
            "ZET GAMING Blade"
        );
    }
}
