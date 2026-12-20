//! Подсветка клавиатур на чипе Winbond/Nuvoton с USB ID 0416:B23C.
//!
//! ЭКСПЕРИМЕНТАЛЬНО. Формат команд взят из публичного разбора протокола
//! (Pulsar PCMK TKL, тот же USB ID, проверка на Wireshark-захвате и железе
//! автора разбора). На других клавиатурах с этим ID (в том числе ZET Gaming)
//! он не проверялся. Мы отправляем только команду «задать эффект» (7) и
//! ничего не читаем и не пишем в память устройства намеренно.

use crate::group::HidInterface;
use crate::info::DeviceInfo;
use serde::{Deserialize, Serialize};

pub const VENDOR_ID: u16 = 0x0416;
pub const PRODUCT_ID: u16 = 0xB23C;
/// Вендорский канал настроек: страница 0xFF1B, usage 0x91.
pub const VENDOR_PAGE: u16 = 0xFF1B;
pub const VENDOR_USAGE: u16 = 0x91;
pub const REPORT_ID: u8 = 1;
/// Report ID + 63 байта данных.
pub const REPORT_LEN: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Static,
    Breathe,
    Wave,
    Neon,
    Snake,
    Reactive,
    Aurora,
    Ripple,
}

impl Effect {
    fn code(self) -> u8 {
        match self {
            Effect::Static => 0,
            Effect::Breathe => 1,
            Effect::Wave => 2,
            Effect::Neon => 3,
            Effect::Snake => 5,
            Effect::Reactive => 6,
            Effect::Aurora => 7,
            Effect::Ripple => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightingRequest {
    pub effect: Effect,
    /// 0..=4
    pub brightness: u8,
    /// 0..=4
    pub speed: u8,
    /// 0 вправо, 1 влево, 2 вверх, 3 вниз, 4 наружу, 5 внутрь, 6 по часовой, 7 против
    pub direction: u8,
    /// Все цвета радуги вместо двух заданных.
    pub full_color: bool,
    pub color: Rgb,
    pub background: Rgb,
}

/// Подходит ли устройство: тот же USB ID и вендорский канал на месте.
pub fn supported(info: &DeviceInfo, interfaces: &[HidInterface]) -> bool {
    info.vendor_id == VENDOR_ID
        && info.product_id == PRODUCT_ID
        && interfaces
            .iter()
            .any(|i| i.usage_page == VENDOR_PAGE && i.usage == VENDOR_USAGE)
}

/// Собирает 64-байтный отчёт «задать эффект».
pub fn effect_report(r: &LightingRequest) -> Result<[u8; REPORT_LEN], String> {
    if r.brightness > 4 {
        return Err("Яркость должна быть от 0 до 4".into());
    }
    if r.speed > 4 {
        return Err("Скорость должна быть от 0 до 4".into());
    }
    if r.direction > 7 {
        return Err("Направление должно быть от 0 до 7".into());
    }
    let mut b = [0u8; REPORT_LEN];
    b[0] = REPORT_ID;
    b[1] = 7; // команда «задать режим подсветки клавиш»
    b[5] = 0x0E;
    b[6] = r.effect.code();
    b[7] = r.brightness;
    b[8] = r.speed;
    b[9] = r.color.r;
    b[10] = r.color.g;
    b[11] = r.color.b;
    b[12] = r.background.r;
    b[13] = r.background.g;
    b[14] = r.background.b;
    b[15] = r.direction;
    b[16] = r.full_color as u8;
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::info::DeviceKind;

    const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };

    fn req(effect: Effect) -> LightingRequest {
        LightingRequest {
            effect,
            brightness: 3,
            speed: 3,
            direction: 0,
            full_color: false,
            color: Rgb { r: 0, g: 255, b: 0 },
            background: BLACK,
        }
    }

    /// Пример из описания протокола: «static green, brightness 3/4».
    #[test]
    fn matches_documented_static_green() {
        let b = effect_report(&req(Effect::Static)).unwrap();
        let doc = [
            0x01, 0x07, 0x00, 0x00, 0x00, 0x0e, 0x00, 0x03, 0x03, 0x00, 0xff, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00,
        ];
        assert_eq!(&b[..17], &doc);
        assert!(b[17..].iter().all(|x| *x == 0));
        assert_eq!(b.len(), 64);
    }

    /// Пример: «neon, bright 2, speed 1, red/black, full color».
    #[test]
    fn matches_documented_neon() {
        let r = LightingRequest {
            effect: Effect::Neon,
            brightness: 2,
            speed: 1,
            direction: 0,
            full_color: true,
            color: Rgb { r: 255, g: 0, b: 0 },
            background: BLACK,
        };
        let doc = [
            0x01, 0x07, 0x00, 0x00, 0x00, 0x0e, 0x03, 0x02, 0x01, 0xff, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x01,
        ];
        assert_eq!(&effect_report(&r).unwrap()[..17], &doc);
    }

    #[test]
    fn rejects_out_of_range_values() {
        let mut r = req(Effect::Wave);
        r.brightness = 5;
        assert!(effect_report(&r).is_err());
        let mut r = req(Effect::Wave);
        r.speed = 9;
        assert!(effect_report(&r).is_err());
        let mut r = req(Effect::Wave);
        r.direction = 8;
        assert!(effect_report(&r).is_err());
    }

    fn iface(page: u16, usage: u16) -> HidInterface {
        HidInterface {
            vendor_id: VENDOR_ID,
            product_id: PRODUCT_ID,
            interface_number: Some(2),
            usage_page: page,
            usage,
            manufacturer: None,
            product: None,
            path: None,
        }
    }

    fn info(vid: u16, pid: u16) -> DeviceInfo {
        DeviceInfo {
            vendor_id: vid,
            product_id: pid,
            manufacturer: None,
            product: None,
            kind: DeviceKind::Keyboard,
        }
    }

    #[test]
    fn support_needs_exact_id_and_vendor_channel() {
        let ok = [iface(1, 6), iface(VENDOR_PAGE, VENDOR_USAGE)];
        assert!(supported(&info(VENDOR_ID, PRODUCT_ID), &ok));
        assert!(!supported(&info(VENDOR_ID, 0x0123), &ok), "другой PID");
        assert!(
            !supported(&info(VENDOR_ID, PRODUCT_ID), &[iface(1, 6)]),
            "нет канала"
        );
    }
}
