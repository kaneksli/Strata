//! Windows показывает один физический девайс как несколько HID-интерфейсов
//! (клавиатура + медиаклавиши + «мышь» для макросов и т. д.). Здесь они
//! склеиваются в одно логическое устройство по паре VID:PID.

use crate::info::{DeviceInfo, DeviceKind};

const PAGE_GENERIC_DESKTOP: u16 = 0x01;
const USAGE_MOUSE: u16 = 0x02;
const USAGE_KEYBOARD: u16 = 0x06;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidInterface {
    pub vendor_id: u16,
    pub product_id: u16,
    /// Номер интерфейса (MI_xx в ИД оборудования), если известен.
    pub interface_number: Option<u8>,
    pub usage_page: u16,
    pub usage: u16,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    /// Системный путь интерфейса (нужен, чтобы прочитать его дескриптор).
    pub path: Option<String>,
}

impl HidInterface {
    fn kind(&self) -> Option<DeviceKind> {
        match (self.usage_page, self.usage) {
            (PAGE_GENERIC_DESKTOP, USAGE_KEYBOARD) => Some(DeviceKind::Keyboard),
            (PAGE_GENERIC_DESKTOP, USAGE_MOUSE) => Some(DeviceKind::Mouse),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalDevice {
    pub info: DeviceInfo,
    pub interfaces: Vec<HidInterface>,
}

/// Группирует интерфейсы по VID:PID. Тип устройства определяется
/// интерфейсом клавиатуры/мыши с наименьшим номером: у мыши на первом
/// месте обычно мышь, у клавиатуры клавиатура, остальное дополнительные
/// функции того же корпуса. Группы без клавиатуры и мыши отбрасываются.
pub fn group(interfaces: Vec<HidInterface>) -> Vec<LogicalDevice> {
    let mut groups: Vec<((u16, u16), Vec<HidInterface>)> = Vec::new();
    for i in interfaces {
        let key = (i.vendor_id, i.product_id);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(i),
            None => groups.push((key, vec![i])),
        }
    }
    groups
        .into_iter()
        .filter_map(|((vid, pid), ifs)| {
            let kind = ifs
                .iter()
                .enumerate()
                .filter_map(|(idx, i)| {
                    i.kind()
                        .map(|k| (i.interface_number.unwrap_or(u8::MAX), idx, k))
                })
                .min_by_key(|(n, idx, _)| (*n, *idx))
                .map(|(_, _, k)| k)?;
            let manufacturer = ifs.iter().find_map(|i| i.manufacturer.clone());
            let product = ifs.iter().find_map(|i| i.product.clone());
            Some(LogicalDevice {
                info: DeviceInfo {
                    vendor_id: vid,
                    product_id: pid,
                    manufacturer,
                    product,
                    kind,
                },
                interfaces: ifs,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i(vid: u16, pid: u16, mi: u8, page: u16, usage: u16) -> HidInterface {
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

    /// Реальная картина из Диспетчера устройств владельца:
    /// 0416:B23C даёт MI_00 клавиатуру и MI_01 клавиатуру+мышь,
    /// 25A7:FA7C даёт MI_00 мышь и MI_01 клавиатуру.
    #[test]
    fn owner_setup_collapses_to_two_devices() {
        let devs = group(vec![
            i(0x0416, 0xB23C, 1, 1, 6),
            i(0x0416, 0xB23C, 1, 1, 2),
            i(0x0416, 0xB23C, 0, 1, 6),
            i(0x25A7, 0xFA7C, 1, 1, 6),
            i(0x25A7, 0xFA7C, 0, 1, 2),
            i(0x0416, 0xB23C, 1, 0xFF00, 1),
        ]);
        assert_eq!(devs.len(), 2);
        let kb = devs.iter().find(|d| d.info.vendor_id == 0x0416).unwrap();
        let ms = devs.iter().find(|d| d.info.vendor_id == 0x25A7).unwrap();
        assert_eq!(kb.info.kind, DeviceKind::Keyboard);
        assert_eq!(ms.info.kind, DeviceKind::Mouse);
        assert_eq!(kb.interfaces.len(), 4);
    }

    #[test]
    fn groups_without_keyboard_or_mouse_are_dropped() {
        assert!(group(vec![i(1, 2, 0, 0xFF00, 1)]).is_empty());
    }
}
