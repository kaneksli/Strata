// В релизе не показываем консольное окно на Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Тонкая оболочка: команды для интерфейса поверх `strata-core`.
//! Бизнес-логики здесь нет, только ввод-вывод и преобразование ошибок.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;
use strata_core::engine;
use strata_core::features::{self, Feature};
use strata_core::model::*;
use strata_core::storage;
use strata_core::templates::{self, ModeInfo};
use strata_devices::descriptor::ReportKind;
use strata_devices::lighting::{self, LightingRequest};
use strata_devices::{default_registry, descriptor, passport, LogicalDevice, Passport};
use strata_hid::HidService;
use strata_platform::{EngineStatus, FairPlayMode, PlatformEngine};
use tauri::{Emitter, Manager};

/// Служба HID может не запуститься (например, нет доступа к подсистеме HID).
/// Тогда остальное приложение работает, а команды устройств возвращают причину.
struct AppState {
    hid: Result<HidService, String>,
    engine: PlatformEngine,
}

fn passports(devs: &[LogicalDevice]) -> Vec<Passport> {
    let reg = default_registry();
    devs.iter().map(|d| passport(&reg, d)).collect()
}

fn hid<'a>(state: &'a tauri::State<'_, AppState>) -> Result<&'a HidService, String> {
    state.hid.as_ref().map_err(|e| e.clone())
}

fn profile_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|d| d.join("profile.toml"))
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct AppInfo {
    version: &'static str,
    stage: u8,
    profile_path: String,
}

#[tauri::command]
fn app_info(app: tauri::AppHandle) -> Result<AppInfo, String> {
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        stage: features::CURRENT_STAGE,
        profile_path: profile_path(&app)?.display().to_string(),
    })
}

#[tauri::command]
fn list_features() -> Vec<Feature> {
    features::FEATURES.to_vec()
}

#[tauri::command]
fn list_modes() -> Vec<ModeInfo> {
    templates::catalog()
}

#[tauri::command]
fn load_profile(app: tauri::AppHandle) -> Result<Profile, String> {
    let path = profile_path(&app)?;
    if path.exists() {
        storage::load(&path).map_err(|e| e.to_string())
    } else {
        Ok(Profile::new("Основной"))
    }
}

/// Сохранение сразу применяет профиль в движке.
#[tauri::command]
fn save_profile(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    profile: Profile,
) -> Result<(), String> {
    storage::save(&profile, &profile_path(&app)?).map_err(|e| e.to_string())?;
    state.engine.set_profile(profile);
    Ok(())
}

#[tauri::command]
fn engine_status(state: tauri::State<'_, AppState>) -> EngineStatus {
    state.engine.status()
}

#[tauri::command]
fn engine_enable(
    state: tauri::State<'_, AppState>,
    enabled: bool,
) -> Result<EngineStatus, String> {
    state.engine.set_enabled(enabled)?;
    Ok(state.engine.status())
}

#[tauri::command]
fn engine_set_mode(
    state: tauri::State<'_, AppState>,
    mode: FairPlayMode,
) -> Result<EngineStatus, String> {
    state.engine.set_mode(mode)?;
    Ok(state.engine.status())
}

#[tauri::command]
fn add_mode_template(mut profile: Profile, mode: GameMode) -> Result<Profile, String> {
    templates::add_mode(&mut profile, mode).map_err(|e| e.to_string())?;
    Ok(profile)
}

/// Контекст из интерфейса (симулятор). В бою его заполняет платформенный слой.
#[derive(Deserialize)]
struct ContextDto {
    process: Option<String>,
    window_title: Option<String>,
    mode: Option<GameMode>,
    manual_layers: Vec<String>,
}

impl From<ContextDto> for Context {
    fn from(c: ContextDto) -> Self {
        Context {
            process: c.process.filter(|s| !s.is_empty()),
            window_title: c.window_title.filter(|s| !s.is_empty()),
            mode: c.mode,
            manual_layers: c.manual_layers,
        }
    }
}

/// Идентификаторы активных слоёв от важного к базовому.
#[tauri::command]
fn preview_layers(profile: Profile, ctx: ContextDto) -> Vec<String> {
    let ctx: Context = ctx.into();
    engine::active_layers(&profile, &ctx)
        .iter()
        .map(|l| l.id.clone())
        .collect()
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum GestureDto {
    Tap,
    Hold,
    DoubleTap,
}

#[derive(Serialize)]
struct ResolvedDto {
    action: Action,
    layer_id: String,
}

/// Какое действие получит клавиша в данном контексте.
#[tauri::command]
fn resolve_input(
    profile: Profile,
    ctx: ContextDto,
    input: String,
    gesture: GestureDto,
) -> Option<ResolvedDto> {
    let g = match gesture {
        GestureDto::Tap => Gesture::Tap,
        GestureDto::Hold => Gesture::Hold,
        GestureDto::DoubleTap => Gesture::DoubleTap,
    };
    let ctx: Context = ctx.into();
    engine::resolve(&profile, &ctx, &InputId(input), g).map(|r| ResolvedDto {
        action: r.action,
        layer_id: r.layer_id,
    })
}

#[tauri::command]
fn list_devices(state: tauri::State<'_, AppState>) -> Result<Vec<Passport>, String> {
    let devs = hid(&state)?.devices().map_err(|e| e.to_string())?;
    Ok(passports(&devs))
}

#[derive(Serialize)]
struct ProbeReport {
    id: String,
    display_name: String,
    /// Готовый текст для копирования. Путей устройств и серийных номеров в нём нет.
    text: String,
}

/// Читает дескрипторы отчётов всех интерфейсов устройства. Устройству
/// ничего не отправляется, только запрашивается описание его отчётов.
#[tauri::command]
fn probe_device(
    state: tauri::State<'_, AppState>,
    vendor_id: u16,
    product_id: u16,
) -> Result<ProbeReport, String> {
    let svc = hid(&state)?;
    let devs = svc.devices().map_err(|e| e.to_string())?;
    let dev = devs
        .iter()
        .find(|d| d.info.vendor_id == vendor_id && d.info.product_id == product_id)
        .ok_or("Устройство не найдено: возможно, оно отключено")?;
    let reg = default_registry();
    let pass = passport(&reg, dev);

    let mut text = format!(
        "STRATA HID report\nУстройство: {} ({})\nПроизводитель: {}\nПродукт: {}\n",
        pass.display_name,
        pass.id,
        pass.manufacturer.as_deref().unwrap_or("не указан"),
        pass.product.as_deref().unwrap_or("не указан"),
    );
    for iface in &dev.interfaces {
        let mi = iface
            .interface_number
            .map_or("MI_?".to_owned(), |n| format!("MI_{n:02}"));
        text.push_str(&format!(
            "\n[{mi}] страница 0x{:04X}, usage 0x{:04X}\n",
            iface.usage_page, iface.usage
        ));
        match iface.path.as_deref().map(|p| svc.report_descriptor(p)) {
            None => text.push_str("Путь интерфейса недоступен\n"),
            Some(Err(e)) => text.push_str(&format!("Дескриптор не прочитан: {e}\n")),
            Some(Ok(bytes)) => {
                text.push_str(&format!(
                    "Дескриптор ({} байт): {}\n",
                    bytes.len(),
                    strata_hid::hex(&bytes)
                ));
                text.push_str(&descriptor::to_text(&descriptor::parse(&bytes)));
            }
        }
    }
    Ok(ProbeReport {
        id: pass.id,
        display_name: pass.display_name,
        text,
    })
}

/// ЭКСПЕРИМЕНТАЛЬНО: задаёт эффект подсветки клавиатуры. Перед отправкой
/// сверяет USB ID, наличие вендорского канала и структуру его отчётов.
#[tauri::command]
fn set_lighting(
    state: tauri::State<'_, AppState>,
    vendor_id: u16,
    product_id: u16,
    request: LightingRequest,
) -> Result<(), String> {
    let svc = hid(&state)?;
    let devs = svc.devices().map_err(|e| e.to_string())?;
    let dev = devs
        .iter()
        .find(|d| d.info.vendor_id == vendor_id && d.info.product_id == product_id)
        .ok_or("Устройство не найдено: возможно, оно отключено")?;
    if !lighting::supported(&dev.info, &dev.interfaces) {
        return Err("Для этого устройства подсветка не поддерживается".into());
    }
    let path = dev
        .interfaces
        .iter()
        .find(|i| i.usage_page == lighting::VENDOR_PAGE && i.usage == lighting::VENDOR_USAGE)
        .and_then(|i| i.path.as_deref())
        .ok_or("Путь вендорского канала недоступен")?;

    // Сверяем реальную структуру канала с ожидаемой, прежде чем что-то отправлять.
    let desc = svc.report_descriptor(path).map_err(|e| e.to_string())?;
    let expected = (lighting::REPORT_LEN - 1) as u32;
    let matches = descriptor::parse(&desc).collections.iter().any(|c| {
        c.usage_page == lighting::VENDOR_PAGE
            && c.reports.iter().any(|r| {
                r.kind == ReportKind::Output
                    && r.report_id == lighting::REPORT_ID
                    && r.bytes() == expected
            })
    });
    if !matches {
        return Err("Структура канала не совпадает с ожидаемой. Команда не отправлена, чтобы не испортить настройки клавиатуры.".into());
    }

    let report = lighting::effect_report(&request)?;
    svc.write_report(path, &report).map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            let hid = HidService::start(Duration::from_millis(1500), move |devs, _events| {
                // Интерфейс получает свежий список при каждом подключении и отключении.
                let _ = handle.emit("devices-changed", passports(devs));
            })
            .map_err(|e| e.to_string());
            // Движок стартует выключенным: перехват ввода включает сам пользователь.
            let profile = profile_path(app.handle())
                .ok()
                .filter(|p| p.exists())
                .and_then(|p| storage::load(&p).ok())
                .unwrap_or_else(|| Profile::new("Основной"));
            let handle = app.handle().clone();
            let engine = PlatformEngine::new(profile, move |status| {
                let _ = handle.emit("engine-status", status);
            });
            app.manage(AppState { hid, engine });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_devices,
            probe_device,
            set_lighting,
            list_features,
            list_modes,
            load_profile,
            save_profile,
            engine_status,
            engine_enable,
            engine_set_mode,
            add_mode_template,
            preview_layers,
            resolve_input
        ])
        .build(tauri::generate_context!())
        .expect("не удалось собрать приложение STRATA")
        .run(|app, event| {
            // При выходе отпускаем клавиши и возвращаем настройки указателя.
            if let tauri::RunEvent::Exit = event {
                let _ = app.state::<AppState>().engine.set_enabled(false);
            }
        });
}
