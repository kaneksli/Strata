use crate::capability::Capabilities;
use crate::info::{DeviceInfo, DeviceKind};

/// Адаптер производителя. Новый бренд = новая реализация этого трейта.
pub trait DeviceAdapter: Send + Sync {
    fn id(&self) -> &'static str;
    /// Название бренда для интерфейса, если адаптер брендовый.
    fn brand(&self) -> Option<&'static str> {
        None
    }
    /// Подходит ли адаптер для устройства.
    fn matches(&self, dev: &DeviceInfo) -> bool;
    /// Реальные возможности устройства с этим адаптером.
    fn capabilities(&self, dev: &DeviceInfo) -> Capabilities;
}

/// Универсальный адаптер: только то, что работает без протокола вендора.
pub struct GenericHid;

impl DeviceAdapter for GenericHid {
    fn id(&self) -> &'static str {
        "generic-hid"
    }
    fn matches(&self, _: &DeviceInfo) -> bool {
        true
    }
    fn capabilities(&self, dev: &DeviceInfo) -> Capabilities {
        Capabilities::software_only(dev.kind == DeviceKind::Mouse)
    }
}

/// Пары VID:PID, которые владелец определил в Диспетчере устройств и
/// подтвердил, чьи это устройства. VID здесь принадлежит производителю
/// чипа (Winbond 0x0416, 0x25A7) и встречается у многих брендов, поэтому
/// сопоставляем только точную пару, а не один VID.
const ZET_IDS: &[(u16, u16)] = &[(0x0416, 0xB23C)];
const REDRAGON_IDS: &[(u16, u16)] = &[(0x25A7, 0xFA7C)];

fn id_in(dev: &DeviceInfo, list: &[(u16, u16)]) -> bool {
    list.contains(&(dev.vendor_id, dev.product_id))
}

/// Redragon. Распознаём бренд по строкам устройства, но вендорские команды
/// не отправляем, пока протокол конкретной модели не проверен. До этого
/// устройство получает программный уровень возможностей.
pub struct Redragon;

impl DeviceAdapter for Redragon {
    fn id(&self) -> &'static str {
        "redragon"
    }
    fn brand(&self) -> Option<&'static str> {
        Some("Redragon")
    }
    fn matches(&self, dev: &DeviceInfo) -> bool {
        id_in(dev, REDRAGON_IDS) || dev.haystack().contains("redragon")
    }
    fn capabilities(&self, dev: &DeviceInfo) -> Capabilities {
        Capabilities::software_only(dev.kind == DeviceKind::Mouse)
    }
}

/// ZET Gaming. Та же логика, что у Redragon.
pub struct ZetGaming;

impl DeviceAdapter for ZetGaming {
    fn id(&self) -> &'static str {
        "zet-gaming"
    }
    fn brand(&self) -> Option<&'static str> {
        Some("ZET Gaming")
    }
    fn matches(&self, dev: &DeviceInfo) -> bool {
        let h = dev.haystack();
        id_in(dev, ZET_IDS)
            || h.contains("zet gaming")
            || h.contains("zet-gaming")
            || h.contains("zetgaming")
    }
    fn capabilities(&self, dev: &DeviceInfo) -> Capabilities {
        Capabilities::software_only(dev.kind == DeviceKind::Mouse)
    }
}

pub struct Registry {
    adapters: Vec<Box<dyn DeviceAdapter>>,
}

impl Registry {
    pub fn new(adapters: Vec<Box<dyn DeviceAdapter>>) -> Self {
        Self { adapters }
    }

    /// Первый подходящий адаптер. Универсальный стоит последним.
    pub fn select(&self, dev: &DeviceInfo) -> Option<&dyn DeviceAdapter> {
        self.adapters
            .iter()
            .find(|a| a.matches(dev))
            .map(|a| a.as_ref())
    }
}

pub fn default_registry() -> Registry {
    Registry::new(vec![
        Box::new(Redragon),
        Box::new(ZetGaming),
        Box::new(GenericHid),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::Capability;

    fn dev(m: &str, p: &str, kind: DeviceKind) -> DeviceInfo {
        DeviceInfo {
            vendor_id: 0x1234,
            product_id: 0x5678,
            manufacturer: Some(m.into()),
            product: Some(p.into()),
            kind,
        }
    }

    #[test]
    fn brand_adapters_are_selected_by_name() {
        let r = default_registry();
        assert_eq!(
            r.select(&dev("Redragon", "M711 Cobra", DeviceKind::Mouse))
                .unwrap()
                .id(),
            "redragon"
        );
        assert_eq!(
            r.select(&dev("", "ZET GAMING Blade", DeviceKind::Keyboard))
                .unwrap()
                .id(),
            "zet-gaming"
        );
        assert_eq!(
            r.select(&dev("Acme", "Mouse", DeviceKind::Mouse))
                .unwrap()
                .id(),
            "generic-hid"
        );
    }

    #[test]
    fn owner_devices_match_by_exact_vid_pid() {
        let r = default_registry();
        let mut kb = dev("", "", DeviceKind::Keyboard);
        (kb.vendor_id, kb.product_id) = (0x0416, 0xB23C);
        assert_eq!(r.select(&kb).unwrap().id(), "zet-gaming");
        let mut ms = dev("", "", DeviceKind::Mouse);
        (ms.vendor_id, ms.product_id) = (0x25A7, 0xFA7C);
        assert_eq!(r.select(&ms).unwrap().id(), "redragon");
        // Тот же VID, другой PID: чужое устройство, универсальный адаптер.
        ms.product_id = 0x0001;
        assert_eq!(r.select(&ms).unwrap().id(), "generic-hid");
    }

    #[test]
    fn unverified_protocol_never_claims_hardware_control() {
        let r = default_registry();
        let d = dev("Redragon", "M711", DeviceKind::Mouse);
        let caps = r.select(&d).unwrap().capabilities(&d);
        assert!(caps.has(Capability::SoftwareRemap));
        assert!(caps.has(Capability::PointerSettings));
        assert!(!caps.has(Capability::Dpi));
        assert!(!caps.has(Capability::Lighting));
    }

    #[test]
    fn keyboard_has_no_pointer_settings() {
        let d = dev("ZET GAMING", "K", DeviceKind::Keyboard);
        assert!(!default_registry()
            .select(&d)
            .unwrap()
            .capabilities(&d)
            .has(Capability::PointerSettings));
    }
}
