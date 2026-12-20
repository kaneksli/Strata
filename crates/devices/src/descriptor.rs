//! Разбор дескриптора отчётов HID. Нужен, чтобы увидеть, какие каналы
//! есть у устройства, в том числе вендорские (usage page 0xFF00 и выше):
//! именно там обычно живёт управление DPI, опросом и подсветкой.
//! Парсер только читает байты и ничего не отправляет в устройство.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportKind {
    Input,
    Output,
    Feature,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReportInfo {
    pub kind: ReportKind,
    /// 0 — отчёт без идентификатора.
    pub report_id: u8,
    /// Размер данных в битах.
    pub bits: u32,
}

impl ReportInfo {
    /// Размер данных в байтах (с округлением вверх).
    pub fn bytes(&self) -> u32 {
        self.bits.div_ceil(8)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TopCollection {
    pub usage_page: u16,
    pub usage: u16,
    pub role: &'static str,
    pub vendor_defined: bool,
    pub reports: Vec<ReportInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DescriptorSummary {
    pub collections: Vec<TopCollection>,
}

/// Человекочитаемая роль по паре usage page / usage.
pub fn role(usage_page: u16, usage: u16) -> &'static str {
    match (usage_page, usage) {
        (0x01, 0x06) => "Клавиатура",
        (0x01, 0x02) => "Мышь",
        (0x01, 0x80) => "Системное управление",
        (0x0C, _) => "Медиаклавиши",
        (p, _) if p >= 0xFF00 => "Вендорский канал",
        _ => "Прочее",
    }
}

#[derive(Default, Clone)]
struct Globals {
    usage_page: u16,
    report_size: u32,
    report_count: u32,
    report_id: u8,
}

/// Разбирает дескриптор. Повреждённый хвост игнорируется, а то, что
/// успели разобрать, возвращается: для диагностики этого достаточно.
pub fn parse(bytes: &[u8]) -> DescriptorSummary {
    let mut out: Vec<TopCollection> = Vec::new();
    let mut g = Globals::default();
    let mut stack: Vec<Globals> = Vec::new();
    let mut usages: Vec<u16> = Vec::new();
    let mut depth = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        let prefix = bytes[i];
        if prefix == 0xFE {
            // Длинный элемент: [0xFE, длина, тег, данные...]. Пропускаем.
            let len = bytes.get(i + 1).copied().unwrap_or(0) as usize;
            i += 3 + len;
            continue;
        }
        let size = match prefix & 0x03 {
            3 => 4,
            n => n as usize,
        };
        let kind = (prefix >> 2) & 0x03;
        let tag = prefix >> 4;
        if i + 1 + size > bytes.len() {
            break;
        }
        let mut value: u32 = 0;
        for (k, b) in bytes[i + 1..i + 1 + size].iter().enumerate() {
            value |= (*b as u32) << (8 * k);
        }
        i += 1 + size;

        match (kind, tag) {
            // Main
            (0, 0x8..=0xB) if tag != 0xA => {
                if let Some(top) = out.last_mut() {
                    if depth > 0 {
                        let kind = match tag {
                            0x8 => ReportKind::Input,
                            0x9 => ReportKind::Output,
                            _ => ReportKind::Feature,
                        };
                        let bits = g.report_size.saturating_mul(g.report_count);
                        match top
                            .reports
                            .iter_mut()
                            .find(|r| r.kind == kind && r.report_id == g.report_id)
                        {
                            Some(r) => r.bits = r.bits.saturating_add(bits),
                            None => top.reports.push(ReportInfo {
                                kind,
                                report_id: g.report_id,
                                bits,
                            }),
                        }
                    }
                }
                usages.clear();
            }
            (0, 0xA) => {
                if depth == 0 {
                    let usage = usages.first().copied().unwrap_or(0);
                    out.push(TopCollection {
                        usage_page: g.usage_page,
                        usage,
                        role: role(g.usage_page, usage),
                        vendor_defined: g.usage_page >= 0xFF00,
                        reports: Vec::new(),
                    });
                }
                depth += 1;
                usages.clear();
            }
            (0, 0xC) => {
                depth = depth.saturating_sub(1);
                usages.clear();
            }
            // Global
            (1, 0x0) => g.usage_page = value as u16,
            (1, 0x7) => g.report_size = value,
            (1, 0x8) => g.report_id = value as u8,
            (1, 0x9) => g.report_count = value,
            (1, 0xA) => stack.push(g.clone()),
            (1, 0xB) => {
                if let Some(prev) = stack.pop() {
                    g = prev;
                }
            }
            // Local
            (2, 0x0) => usages.push(value as u16),
            _ => {}
        }
    }
    DescriptorSummary { collections: out }
}

/// Текстовое описание для отчёта пользователя.
pub fn to_text(s: &DescriptorSummary) -> String {
    let mut t = String::new();
    for c in &s.collections {
        t.push_str(&format!(
            "{} (страница 0x{:04X}, usage 0x{:04X})\n",
            c.role, c.usage_page, c.usage
        ));
        for r in &c.reports {
            let k = match r.kind {
                ReportKind::Input => "Input",
                ReportKind::Output => "Output",
                ReportKind::Feature => "Feature",
            };
            t.push_str(&format!(
                "  {k} отчёт id={} данных {} байт\n",
                r.report_id,
                r.bytes()
            ));
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Стандартная загрузочная клавиатура из спецификации HID.
    const BOOT_KEYBOARD: &[u8] = &[
        0x05, 0x01, 0x09, 0x06, 0xA1, 0x01, 0x05, 0x07, 0x19, 0xE0, 0x29, 0xE7, 0x15, 0x00, 0x25,
        0x01, 0x75, 0x01, 0x95, 0x08, 0x81, 0x02, 0x95, 0x01, 0x75, 0x08, 0x81, 0x01, 0x95, 0x05,
        0x75, 0x01, 0x05, 0x08, 0x19, 0x01, 0x29, 0x05, 0x91, 0x02, 0x95, 0x01, 0x75, 0x03, 0x91,
        0x01, 0x95, 0x06, 0x75, 0x08, 0x15, 0x00, 0x25, 0x65, 0x05, 0x07, 0x19, 0x00, 0x29, 0x65,
        0x81, 0x00, 0xC0,
    ];

    #[test]
    fn parses_boot_keyboard() {
        let s = parse(BOOT_KEYBOARD);
        assert_eq!(s.collections.len(), 1);
        let c = &s.collections[0];
        assert_eq!((c.usage_page, c.usage, c.role), (0x01, 0x06, "Клавиатура"));
        assert!(!c.vendor_defined);
        let input = c
            .reports
            .iter()
            .find(|r| r.kind == ReportKind::Input)
            .unwrap();
        let output = c
            .reports
            .iter()
            .find(|r| r.kind == ReportKind::Output)
            .unwrap();
        assert_eq!(input.bytes(), 8);
        assert_eq!(output.bytes(), 1);
    }

    #[test]
    fn finds_vendor_feature_report() {
        // Вендорская страница 0xFF00, Feature-отчёт id 4 на 63 байта.
        let d = [
            0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x04, 0x15, 0x00, 0x26, 0xFF, 0x00,
            0x75, 0x08, 0x95, 0x3F, 0x09, 0x02, 0xB1, 0x02, 0xC0,
        ];
        let s = parse(&d);
        let c = &s.collections[0];
        assert!(c.vendor_defined);
        assert_eq!(c.role, "Вендорский канал");
        assert_eq!(
            c.reports,
            vec![ReportInfo {
                kind: ReportKind::Feature,
                report_id: 4,
                bits: 504
            }]
        );
        assert!(to_text(&s).contains("Feature отчёт id=4 данных 63 байт"));
    }

    #[test]
    fn truncated_and_garbage_input_does_not_panic() {
        assert!(parse(&[]).collections.is_empty());
        let _ = parse(&[0x06]);
        let _ = parse(&BOOT_KEYBOARD[..20]);
        let _ = parse(&[0xFE, 0xFF, 0x00]);
        let _ = parse(&[0xA1, 0x01, 0xA1, 0x01, 0xC0, 0xC0, 0xC0, 0xC0]);
    }

    #[test]
    fn push_pop_restores_globals() {
        // push; report size 8; pop; report size/count по умолчанию снова 0.
        let d = [
            0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0xA4, 0x75, 0x08, 0x95, 0x02, 0xB4, 0x81, 0x02,
            0xC0,
        ];
        let s = parse(&d);
        assert_eq!(s.collections[0].reports[0].bits, 0);
    }
}
