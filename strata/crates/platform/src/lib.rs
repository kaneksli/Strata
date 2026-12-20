//! Платформенный слой STRATA: перехват ввода, внедрение нажатий, слежение
//! за активным окном и настройки указателя.
//!
//! Режимы Fair Play Shield:
//! * активный: хуки ввода и внедрение нажатий (ремап, удержание, слои);
//! * пассивный: хуков и внедрения нет вообще, остаются только слежение за
//!   окном и настройки указателя Windows. Для игр с античитом.
//!
//! Безопасность ввода: аварийная комбинация Ctrl+Alt+Shift+Backspace
//! мгновенно отключает перехват и отпускает все нажатые от нашего имени
//! клавиши. При любом выключении залипшие клавиши тоже отпускаются.

pub mod keymap;
mod sys;

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use strata_core::model::{InputId, PointerSettings, Profile};
use strata_core::runtime::{Output, Runtime, RuntimeConfig, Step};

/// Обработчик события ввода. `true` — событие подавить.
pub type Handler = dyn Fn(&InputId, bool) -> bool + Send + Sync;
type Injector = dyn Fn(&InputId, bool) + Send + Sync;
type StatusFn = dyn Fn(EngineStatus) + Send + Sync;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FairPlayMode {
    Active,
    Passive,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineStatus {
    /// Перехват ввода поддерживается на этой ОС.
    pub supported: bool,
    pub enabled: bool,
    pub mode: FairPlayMode,
    /// Хуки установлены и обрабатывают ввод.
    pub hooks_active: bool,
    pub process: Option<String>,
    pub window_title: Option<String>,
    pub active_layers: Vec<String>,
    /// Сработало аварийное отключение.
    pub panic: bool,
    pub error: Option<String>,
}

const MOD_CTRL: u8 = 0b000011;
const MOD_SHIFT: u8 = 0b001100;
const MOD_ALT: u8 = 0b110000;

struct Shared {
    runtime: Mutex<Runtime>,
    start: Instant,
    injector: Box<Injector>,
    enabled: AtomicBool,
    mode_active: AtomicBool,
    hooks_live: AtomicBool,
    panic: AtomicBool,
    dirty: AtomicBool,
    mods: AtomicU8,
    error: Mutex<Option<String>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    fn new(runtime: Runtime, injector: Box<Injector>) -> Self {
        Self {
            runtime: Mutex::new(runtime),
            start: Instant::now(),
            injector,
            enabled: AtomicBool::new(false),
            mode_active: AtomicBool::new(true),
            hooks_live: AtomicBool::new(false),
            panic: AtomicBool::new(false),
            dirty: AtomicBool::new(true),
            mods: AtomicU8::new(0),
            error: Mutex::new(None),
        }
    }

    fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    fn track_modifier(&self, input: &InputId, down: bool) {
        let bit = match input.0.as_str() {
            "ControlLeft" => 0b000001,
            "ControlRight" => 0b000010,
            "ShiftLeft" => 0b000100,
            "ShiftRight" => 0b001000,
            "AltLeft" => 0b010000,
            "AltRight" => 0b100000,
            _ => return,
        };
        if down {
            self.mods.fetch_or(bit, SeqCst);
        } else {
            self.mods.fetch_and(!bit, SeqCst);
        }
    }

    fn panic_combo(&self) -> bool {
        let m = self.mods.load(SeqCst);
        m & MOD_CTRL != 0 && m & MOD_SHIFT != 0 && m & MOD_ALT != 0
    }

    /// Выполняет шаг рантайма: внедряет нажатия и отмечает изменения.
    fn apply(&self, step: Step) -> bool {
        for o in &step.outputs {
            match o {
                Output::KeyDown(k) => (self.injector)(k, true),
                Output::KeyUp(k) => (self.injector)(k, false),
            }
        }
        if step.layers_changed {
            self.dirty.store(true, SeqCst);
        }
        step.swallow
    }

    /// Вызывается из хука на каждое физическое событие.
    fn handle(&self, input: &InputId, down: bool) -> bool {
        self.track_modifier(input, down);
        if down && input.0 == "Backspace" && self.panic_combo() {
            self.trigger_panic();
            return true;
        }
        if !self.hooks_live.load(SeqCst) {
            return false;
        }
        let step = lock(&self.runtime).on_event(input, down, self.now_ms());
        self.apply(step)
    }

    fn release_all(&self) {
        let step = lock(&self.runtime).release_all();
        self.apply(step);
    }

    fn trigger_panic(&self) {
        self.hooks_live.store(false, SeqCst);
        self.release_all();
        self.panic.store(true, SeqCst);
        self.dirty.store(true, SeqCst);
    }

    fn status(&self) -> EngineStatus {
        let rt = lock(&self.runtime);
        EngineStatus {
            supported: sys::SUPPORTED,
            enabled: self.enabled.load(SeqCst),
            mode: if self.mode_active.load(SeqCst) {
                FairPlayMode::Active
            } else {
                FairPlayMode::Passive
            },
            hooks_active: self.hooks_live.load(SeqCst),
            process: rt.process().map(str::to_owned),
            window_title: rt.window_title().map(str::to_owned),
            active_layers: rt.active_layer_ids(),
            panic: self.panic.load(SeqCst),
            error: lock(&self.error).clone(),
        }
    }
}

struct Ticker {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl Ticker {
    fn spawn(shared: Arc<Shared>, on_status: Arc<StatusFn>) -> Ticker {
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let join = thread::Builder::new()
            .name("strata-ticker".into())
            .spawn(move || ticker_loop(shared, on_status, stop2))
            .ok();
        Ticker { stop, join }
    }

    fn stop(mut self) {
        self.stop.store(true, SeqCst);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// Таймеры жестов, слежение за окном, настройки указателя, события для UI.
fn ticker_loop(shared: Arc<Shared>, on_status: Arc<StatusFn>, stop: Arc<AtomicBool>) {
    let mut pointer = sys::PointerGuard::new();
    let mut last_pointer: Option<Option<PointerSettings>> = None;
    let mut last_window = Instant::now() - Duration::from_secs(1);
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    while !stop.load(SeqCst) {
        let step = lock(&shared.runtime).tick(shared.now_ms());
        shared.apply(step);

        if last_window.elapsed() >= Duration::from_millis(400) {
            last_window = Instant::now();
            let (process, title) = match sys::foreground() {
                Some((p, t)) => ((!p.is_empty()).then_some(p), Some(t)),
                None => (None, None),
            };
            let mut rt = lock(&shared.runtime);
            let changed = rt.process().map(str::to_owned) != process
                || rt.window_title().map(str::to_owned) != title;
            rt.set_context(process, title);
            if changed {
                shared.dirty.store(true, SeqCst);
            }
        }

        let want = lock(&shared.runtime).pointer_settings();
        if last_pointer != Some(want) {
            pointer.apply(want);
            last_pointer = Some(want);
        }

        if last_emit.elapsed() >= Duration::from_millis(100) && shared.dirty.swap(false, SeqCst) {
            last_emit = Instant::now();
            on_status(shared.status());
        }
        thread::sleep(Duration::from_millis(8));
    }
    // `pointer` выходит из области видимости и возвращает прежние настройки.
}

struct Control {
    hooks: Option<sys::Hooks>,
    ticker: Option<Ticker>,
}

pub struct PlatformEngine {
    shared: Arc<Shared>,
    on_status: Arc<StatusFn>,
    ctl: Mutex<Control>,
}

impl PlatformEngine {
    pub fn new<F>(profile: Profile, on_status: F) -> Self
    where
        F: Fn(EngineStatus) + Send + Sync + 'static,
    {
        let runtime = Runtime::new(profile, RuntimeConfig::default());
        Self {
            shared: Arc::new(Shared::new(runtime, Box::new(sys::inject))),
            on_status: Arc::new(on_status),
            ctl: Mutex::new(Control {
                hooks: None,
                ticker: None,
            }),
        }
    }

    fn emit(&self) {
        (self.on_status)(self.shared.status());
    }

    fn install_hooks(&self, ctl: &mut Control) -> Result<(), String> {
        let shared = self.shared.clone();
        let handler: Arc<Handler> = Arc::new(move |i, d| shared.handle(i, d));
        match sys::Hooks::install(handler) {
            Ok(h) => {
                ctl.hooks = Some(h);
                self.shared.hooks_live.store(true, SeqCst);
                Ok(())
            }
            Err(e) => {
                *lock(&self.shared.error) = Some(e.clone());
                Err(e)
            }
        }
    }

    fn remove_hooks(&self, ctl: &mut Control) {
        // Сначала делаем обработчик «прозрачным», потом снимаем хуки и
        // отпускаем всё, что успели нажать.
        self.shared.hooks_live.store(false, SeqCst);
        ctl.hooks = None;
        self.shared.release_all();
    }

    pub fn set_profile(&self, profile: Profile) {
        lock(&self.shared.runtime).set_profile(profile);
        self.shared.dirty.store(true, SeqCst);
    }

    pub fn status(&self) -> EngineStatus {
        self.shared.status()
    }

    pub fn set_enabled(&self, enabled: bool) -> Result<(), String> {
        let mut ctl = lock(&self.ctl);
        if enabled {
            if !sys::SUPPORTED {
                return Err("Перехват ввода доступен только в Windows".into());
            }
            *lock(&self.shared.error) = None;
            if ctl.ticker.is_some() {
                // Уже включено: «Вернуть управление» после аварийного отключения.
                if self.shared.panic.swap(false, SeqCst)
                    && self.shared.mode_active.load(SeqCst)
                    && ctl.hooks.is_some()
                {
                    self.shared.hooks_live.store(true, SeqCst);
                }
                self.shared.dirty.store(true, SeqCst);
                drop(ctl);
                self.emit();
                return Ok(());
            }
            self.shared.panic.store(false, SeqCst);
            if self.shared.mode_active.load(SeqCst) {
                self.install_hooks(&mut ctl)?;
            }
            self.shared.enabled.store(true, SeqCst);
            ctl.ticker = Some(Ticker::spawn(self.shared.clone(), self.on_status.clone()));
        } else {
            self.remove_hooks(&mut ctl);
            if let Some(t) = ctl.ticker.take() {
                t.stop();
            }
            self.shared.enabled.store(false, SeqCst);
            self.shared.panic.store(false, SeqCst);
        }
        self.shared.dirty.store(true, SeqCst);
        drop(ctl);
        self.emit();
        Ok(())
    }

    pub fn set_mode(&self, mode: FairPlayMode) -> Result<(), String> {
        let mut ctl = lock(&self.ctl);
        self.shared
            .mode_active
            .store(mode == FairPlayMode::Active, SeqCst);
        if self.shared.enabled.load(SeqCst) {
            match mode {
                FairPlayMode::Active if ctl.hooks.is_none() => self.install_hooks(&mut ctl)?,
                FairPlayMode::Passive => self.remove_hooks(&mut ctl),
                _ => {}
            }
        }
        self.shared.dirty.store(true, SeqCst);
        drop(ctl);
        self.emit();
        Ok(())
    }
}

impl Drop for PlatformEngine {
    fn drop(&mut self) {
        let _ = self.set_enabled(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use strata_core::model::{Action, Binding, InputId};

    type Log = Arc<Mutex<Vec<(String, bool)>>>;

    fn shared_with(bindings: Vec<Binding>) -> (Arc<Shared>, Log) {
        let mut p = Profile::new("t");
        p.layers[0].bindings = bindings;
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        let l = log.clone();
        let s = Shared::new(
            Runtime::new(p, RuntimeConfig::default()),
            Box::new(move |k, d| lock(&l).push((k.0.clone(), d))),
        );
        s.hooks_live.store(true, SeqCst);
        (Arc::new(s), log)
    }

    fn caps_to_esc() -> Binding {
        Binding {
            input: InputId::new("CapsLock"),
            tap: Action::Key(InputId::new("Escape")),
            hold: Action::Transparent,
            double_tap: Action::Transparent,
        }
    }

    fn id(s: &str) -> InputId {
        InputId::new(s)
    }

    #[test]
    fn remap_goes_through_injector_and_swallows() {
        let (s, log) = shared_with(vec![caps_to_esc()]);
        assert!(s.handle(&id("CapsLock"), true));
        assert!(s.handle(&id("CapsLock"), false));
        assert_eq!(
            *lock(&log),
            vec![("Escape".to_string(), true), ("Escape".to_string(), false)]
        );
        assert!(
            !s.handle(&id("KeyA"), true),
            "непривязанная клавиша проходит"
        );
    }

    #[test]
    fn passive_mode_does_nothing() {
        let (s, log) = shared_with(vec![caps_to_esc()]);
        s.hooks_live.store(false, SeqCst);
        assert!(!s.handle(&id("CapsLock"), true));
        assert!(lock(&log).is_empty());
    }

    #[test]
    fn panic_combo_disables_and_releases_held_keys() {
        let (s, log) = shared_with(vec![caps_to_esc()]);
        s.handle(&id("CapsLock"), true); // Escape зажат
        s.handle(&id("ControlLeft"), true);
        s.handle(&id("ShiftRight"), true);
        s.handle(&id("AltLeft"), true);
        assert!(s.handle(&id("Backspace"), true), "Backspace подавлен");
        assert!(s.panic.load(SeqCst));
        assert!(!s.hooks_live.load(SeqCst));
        assert!(
            lock(&log).contains(&("Escape".to_string(), false)),
            "клавиша отпущена"
        );
        // После аварийного отключения всё проходит как обычно.
        assert!(!s.handle(&id("CapsLock"), true));
    }

    #[test]
    fn partial_combo_is_not_panic() {
        let (s, _) = shared_with(vec![]);
        s.handle(&id("ControlLeft"), true);
        s.handle(&id("ShiftLeft"), true);
        assert!(!s.handle(&id("Backspace"), true));
        assert!(!s.panic.load(SeqCst));
    }

    #[test]
    fn modifier_release_clears_combo() {
        let (s, _) = shared_with(vec![]);
        for k in ["ControlLeft", "ShiftLeft", "AltLeft"] {
            s.handle(&id(k), true);
        }
        s.handle(&id("AltLeft"), false);
        assert!(!s.handle(&id("Backspace"), true));
    }

    #[test]
    fn engine_cannot_be_enabled_without_os_support() {
        if !sys::SUPPORTED {
            let e = PlatformEngine::new(Profile::new("t"), |_| {});
            assert!(e.set_enabled(true).is_err());
            assert!(!e.status().enabled);
        }
    }
}
