//! Сравнение двух снимков устройств: что подключилось и что отключилось.

use crate::group::LogicalDevice;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum DeviceEvent {
    Connected { vendor_id: u16, product_id: u16 },
    Disconnected { vendor_id: u16, product_id: u16 },
}

fn keys(list: &[LogicalDevice]) -> Vec<(u16, u16)> {
    list.iter()
        .map(|d| (d.info.vendor_id, d.info.product_id))
        .collect()
}

/// События перехода от `prev` к `next`. Устройство определяется парой VID:PID.
pub fn diff(prev: &[LogicalDevice], next: &[LogicalDevice]) -> Vec<DeviceEvent> {
    let (p, n) = (keys(prev), keys(next));
    let mut out = Vec::new();
    for &(v, d) in &p {
        if !n.contains(&(v, d)) {
            out.push(DeviceEvent::Disconnected {
                vendor_id: v,
                product_id: d,
            });
        }
    }
    for &(v, d) in &n {
        if !p.contains(&(v, d)) {
            out.push(DeviceEvent::Connected {
                vendor_id: v,
                product_id: d,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::info::{DeviceInfo, DeviceKind};

    fn dev(v: u16, p: u16) -> LogicalDevice {
        LogicalDevice {
            info: DeviceInfo {
                vendor_id: v,
                product_id: p,
                manufacturer: None,
                product: None,
                kind: DeviceKind::Mouse,
            },
            interfaces: vec![],
        }
    }

    #[test]
    fn detects_unplug_and_replug() {
        let both = vec![dev(1, 1), dev(2, 2)];
        let one = vec![dev(1, 1)];
        assert_eq!(
            diff(&both, &one),
            vec![DeviceEvent::Disconnected {
                vendor_id: 2,
                product_id: 2
            }]
        );
        assert_eq!(
            diff(&one, &both),
            vec![DeviceEvent::Connected {
                vendor_id: 2,
                product_id: 2
            }]
        );
        assert!(diff(&both, &both).is_empty());
    }

    #[test]
    fn first_scan_reports_everything_as_connected() {
        assert_eq!(diff(&[], &[dev(1, 1)]).len(), 1);
    }
}
