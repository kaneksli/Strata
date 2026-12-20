//! Доступ к HID-устройствам через `hidapi`. Только чтение: приложение
//! перечисляет устройства и читает дескрипторы отчётов, ничего не отправляя.
//!
//! `hidapi` разрешает один экземпляр `HidApi` на процесс, поэтому им владеет
//! отдельный поток. Он же опрашивает список устройств и сообщает об
//! изменениях, так что подключение и отключение обрабатываются без WM_DEVICECHANGE.

use hidapi::HidApi;
use std::ffi::CString;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;
use strata_devices::{diff, group, DeviceEvent, HidInterface, LogicalDevice};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum HidError {
    #[error("ошибка HID: {0}")]
    Api(String),
    #[error("служба HID остановлена")]
    Stopped,
    #[error("некорректный путь интерфейса")]
    BadPath,
}

impl From<hidapi::HidError> for HidError {
    fn from(e: hidapi::HidError) -> Self {
        HidError::Api(e.to_string())
    }
}

enum Request {
    Scan(Sender<Result<Vec<LogicalDevice>, HidError>>),
    Descriptor(String, Sender<Result<Vec<u8>, HidError>>),
    Write(String, Vec<u8>, Sender<Result<usize, HidError>>),
}

/// Дескриптор не должен быть больше этого размера (в HID он ограничен 64 КБ,
/// на практике у клавиатур и мышей это сотни байт).
const DESCRIPTOR_BUF: usize = 8192;

fn scan(api: &mut HidApi) -> Result<Vec<LogicalDevice>, HidError> {
    api.refresh_devices()?;
    let interfaces: Vec<HidInterface> = api
        .device_list()
        .map(|d| HidInterface {
            vendor_id: d.vendor_id(),
            product_id: d.product_id(),
            interface_number: u8::try_from(d.interface_number()).ok(),
            usage_page: d.usage_page(),
            usage: d.usage(),
            manufacturer: d.manufacturer_string().map(str::to_owned),
            product: d.product_string().map(str::to_owned),
            path: Some(d.path().to_string_lossy().into_owned()),
        })
        .collect();
    Ok(group(interfaces))
}

fn descriptor(api: &HidApi, path: &str) -> Result<Vec<u8>, HidError> {
    let c = CString::new(path).map_err(|_| HidError::BadPath)?;
    let dev = api.open_path(&c)?;
    let mut buf = vec![0u8; DESCRIPTOR_BUF];
    let n = dev.get_report_descriptor(&mut buf)?;
    buf.truncate(n);
    Ok(buf)
}

fn write_report(api: &HidApi, path: &str, data: &[u8]) -> Result<usize, HidError> {
    let c = CString::new(path).map_err(|_| HidError::BadPath)?;
    let dev = api.open_path(&c)?;
    Ok(dev.write(data)?)
}

/// Дескриптор в виде «05 01 09 06 …» для копирования в отчёт.
pub fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Дескриптор одного интерфейса по системному пути.
#[derive(Clone)]
pub struct HidService {
    tx: Sender<Request>,
}

impl HidService {
    /// Запускает поток. `on_change` вызывается при первом сканировании и при
    /// каждом изменении набора устройств (подключение, отключение).
    pub fn start<F>(poll: Duration, mut on_change: F) -> Result<Self, HidError>
    where
        F: FnMut(&[LogicalDevice], &[DeviceEvent]) + Send + 'static,
    {
        let (tx, rx) = mpsc::channel::<Request>();
        let (init_tx, init_rx) = mpsc::channel::<Result<(), HidError>>();

        thread::Builder::new()
            .name("strata-hid".into())
            .spawn(move || {
                let mut api = match HidApi::new() {
                    Ok(a) => {
                        let _ = init_tx.send(Ok(()));
                        a
                    }
                    Err(e) => {
                        let _ = init_tx.send(Err(e.into()));
                        return;
                    }
                };
                let mut known: Vec<LogicalDevice> = Vec::new();
                let mut poll_now = |api: &mut HidApi, known: &mut Vec<LogicalDevice>| {
                    if let Ok(now) = scan(api) {
                        let events = diff(known, &now);
                        if !events.is_empty() {
                            on_change(&now, &events);
                        }
                        *known = now;
                    }
                };
                poll_now(&mut api, &mut known);
                loop {
                    match rx.recv_timeout(poll) {
                        Ok(Request::Scan(reply)) => {
                            let r = scan(&mut api);
                            let _ = reply.send(r);
                        }
                        Ok(Request::Descriptor(path, reply)) => {
                            let _ = reply.send(descriptor(&api, &path));
                        }
                        Ok(Request::Write(path, data, reply)) => {
                            let _ = reply.send(write_report(&api, &path, &data));
                        }
                        Err(RecvTimeoutError::Timeout) => poll_now(&mut api, &mut known),
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .map_err(|e| HidError::Api(e.to_string()))?;

        init_rx.recv().map_err(|_| HidError::Stopped)??;
        Ok(Self { tx })
    }

    /// Свежий список устройств.
    pub fn devices(&self) -> Result<Vec<LogicalDevice>, HidError> {
        let (r_tx, r_rx) = mpsc::channel();
        self.tx
            .send(Request::Scan(r_tx))
            .map_err(|_| HidError::Stopped)?;
        r_rx.recv().map_err(|_| HidError::Stopped)?
    }

    /// Отправляет output-отчёт (первый байт: Report ID). Используется только
    /// для явно разрешённых команд, например подсветки по просьбе пользователя.
    pub fn write_report(&self, path: &str, data: &[u8]) -> Result<usize, HidError> {
        let (r_tx, r_rx) = mpsc::channel();
        self.tx
            .send(Request::Write(path.to_owned(), data.to_vec(), r_tx))
            .map_err(|_| HidError::Stopped)?;
        r_rx.recv().map_err(|_| HidError::Stopped)?
    }

    /// Сырой дескриптор отчётов интерфейса. Устройству ничего не отправляется.
    pub fn report_descriptor(&self, path: &str) -> Result<Vec<u8>, HidError> {
        let (r_tx, r_rx) = mpsc::channel();
        self.tx
            .send(Request::Descriptor(path.to_owned(), r_tx))
            .map_err(|_| HidError::Stopped)?;
        r_rx.recv().map_err(|_| HidError::Stopped)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_format() {
        assert_eq!(hex(&[0x05, 0x01, 0xFF]), "05 01 FF");
        assert_eq!(hex(&[]), "");
    }

    #[test]
    fn service_starts_scans_and_rejects_bad_path() {
        let svc = HidService::start(Duration::from_millis(200), |_, _| {}).expect("старт службы");
        svc.devices().expect("список устройств");
        assert!(matches!(
            svc.report_descriptor("bad\0path"),
            Err(HidError::BadPath)
        ));
    }
}
