//! Рантайм привязок: превращает физические нажатия в действия с учётом
//! жестов (нажатие, удержание, двойное нажатие) и активных слоёв.
//!
//! Модуль не знает про ОС и не использует часы: время приходит параметром
//! в миллисекундах. Поэтому всё поведение проверяется тестами. Платформенный
//! слой только подаёт события и выполняет `Output`.

use crate::engine::{active_layers, pointer_settings, resolve};
use crate::model::*;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeConfig {
    /// Через сколько миллисекунд удержание считается удержанием.
    pub hold_ms: u64,
    /// Сколько ждать второе нажатие для «двойного».
    pub double_tap_ms: u64,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            hold_ms: 200,
            double_tap_ms: 250,
        }
    }
}

/// Что нужно сделать платформе: нажать или отпустить клавишу/кнопку.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Output {
    KeyDown(InputId),
    KeyUp(InputId),
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Step {
    /// Подавить исходное событие (оно не дойдёт до программ).
    pub swallow: bool,
    pub outputs: Vec<Output>,
    /// Набор активных слоёв изменился.
    pub layers_changed: bool,
}

/// Что «удерживается» от имени физической клавиши.
#[derive(Debug, Clone)]
enum Held {
    Keys(Vec<InputId>),
    /// Слой активен, пока удерживается эта физическая клавиша.
    Layer,
    Nothing,
}

#[derive(Debug, Clone)]
enum State {
    /// Клавиша проходит без изменений.
    Pass,
    /// Действие выполнено при нажатии, ждём отпускания.
    Active(Held),
    /// Ждём: отпустят (нажатие) или дождёмся таймера (удержание).
    Pending {
        down_at: u64,
        tap: Option<Action>,
        hold: Option<Action>,
        double: Option<Action>,
    },
    /// Сработало удержание.
    HoldFired(Held),
    /// Клавиша отпущена, ждём второе нажатие.
    WaitDouble {
        until: u64,
        tap: Option<Action>,
        double: Action,
    },
}

pub struct Runtime {
    profile: Profile,
    cfg: RuntimeConfig,
    process: Option<String>,
    window_title: Option<String>,
    mode: Option<GameMode>,
    toggled: Vec<String>,
    held_layers: HashMap<InputId, String>,
    states: HashMap<InputId, State>,
}

impl Runtime {
    pub fn new(profile: Profile, cfg: RuntimeConfig) -> Self {
        Self {
            profile,
            cfg,
            process: None,
            window_title: None,
            mode: None,
            toggled: Vec::new(),
            held_layers: HashMap::new(),
            states: HashMap::new(),
        }
    }

    fn context(&self) -> Context {
        let mut manual = self.toggled.clone();
        manual.extend(self.held_layers.values().cloned());
        Context {
            process: self.process.clone(),
            window_title: self.window_title.clone(),
            mode: self.mode,
            manual_layers: manual,
        }
    }

    pub fn active_layer_ids(&self) -> Vec<String> {
        active_layers(&self.profile, &self.context())
            .iter()
            .map(|l| l.id.clone())
            .collect()
    }

    pub fn pointer_settings(&self) -> Option<PointerSettings> {
        pointer_settings(&self.profile, &self.context())
    }

    pub fn set_profile(&mut self, profile: Profile) {
        self.profile = profile;
        let p = &self.profile;
        self.toggled.retain(|id| p.layer(id).is_some());
    }

    /// Новый контекст окна. Возвращает `true`, если набор слоёв изменился.
    pub fn set_context(&mut self, process: Option<String>, title: Option<String>) -> bool {
        let before = self.active_layer_ids();
        self.process = process;
        self.window_title = title;
        before != self.active_layer_ids()
    }

    pub fn process(&self) -> Option<&str> {
        self.process.as_deref()
    }

    pub fn window_title(&self) -> Option<&str> {
        self.window_title.as_deref()
    }

    /// Следующий момент, когда нужен `tick`. `None` — таймеры не нужны.
    pub fn has_timers(&self) -> bool {
        self.states.values().any(|s| {
            matches!(
                s,
                State::Pending { hold: Some(_), .. } | State::WaitDouble { .. }
            )
        })
    }

    pub fn on_event(&mut self, input: &InputId, down: bool, now: u64) -> Step {
        let mut step = Step::default();
        self.expire(now, &mut step);
        if down {
            self.press(input, now, &mut step);
        } else {
            self.release(input, now, &mut step);
        }
        step
    }

    pub fn tick(&mut self, now: u64) -> Step {
        let mut step = Step::default();
        self.expire(now, &mut step);
        step
    }

    /// Отпускает всё, что нажато от нашего имени. Вызывается при выключении
    /// и аварийной остановке, чтобы клавиши не «залипли».
    pub fn release_all(&mut self) -> Step {
        let mut step = Step::default();
        let states: Vec<(InputId, State)> = self.states.drain().collect();
        for (input, st) in states {
            if let State::Active(h) | State::HoldFired(h) = st {
                self.release_held(h, &input, &mut step);
            }
        }
        if !self.held_layers.is_empty() || !self.toggled.is_empty() {
            step.layers_changed = true;
        }
        self.held_layers.clear();
        self.toggled.clear();
        step
    }

    fn press(&mut self, input: &InputId, now: u64, step: &mut Step) {
        if let Some(st) = self.states.get(input).cloned() {
            match st {
                State::Pass => step.swallow = false,
                State::Active(Held::Keys(keys)) | State::HoldFired(Held::Keys(keys)) => {
                    // Автоповтор: повторяем последнюю клавишу сочетания.
                    step.swallow = true;
                    if let Some(k) = keys.last() {
                        step.outputs.push(Output::KeyDown(k.clone()));
                    }
                }
                State::Active(_) | State::HoldFired(_) | State::Pending { .. } => {
                    step.swallow = true;
                }
                State::WaitDouble { double, .. } => {
                    step.swallow = true;
                    self.states.remove(input);
                    let held = self.execute_down(&double, input, step);
                    self.states.insert(input.clone(), State::Active(held));
                }
            }
            return;
        }

        let ctx = self.context();
        let act = |g| resolve(&self.profile, &ctx, input, g).map(|r| r.action);
        let (tap, hold, double) = (
            act(Gesture::Tap),
            act(Gesture::Hold),
            act(Gesture::DoubleTap),
        );

        if tap.is_none() && hold.is_none() && double.is_none() {
            self.states.insert(input.clone(), State::Pass);
            step.swallow = false;
            return;
        }
        step.swallow = true;
        if hold.is_none() && double.is_none() {
            // Только «нажатие»: действие сразу, без ожидания.
            if let Some(tap) = tap {
                let held = self.execute_down(&tap, input, step);
                self.states.insert(input.clone(), State::Active(held));
            }
        } else {
            self.states.insert(
                input.clone(),
                State::Pending {
                    down_at: now,
                    tap,
                    hold,
                    double,
                },
            );
        }
    }

    fn release(&mut self, input: &InputId, now: u64, step: &mut Step) {
        match self.states.remove(input) {
            None | Some(State::Pass) => step.swallow = false,
            Some(State::Active(h)) | Some(State::HoldFired(h)) => {
                step.swallow = true;
                self.release_held(h, input, step);
            }
            Some(State::Pending { tap, double, .. }) => {
                // Отпустили до срабатывания удержания: это нажатие.
                step.swallow = true;
                match double {
                    Some(double) => {
                        self.states.insert(
                            input.clone(),
                            State::WaitDouble {
                                until: now + self.cfg.double_tap_ms,
                                tap,
                                double,
                            },
                        );
                    }
                    None => self.fire_tap(tap, input, step),
                }
            }
            Some(st @ State::WaitDouble { .. }) => {
                step.swallow = true;
                self.states.insert(input.clone(), st);
            }
        }
    }

    fn expire(&mut self, now: u64, step: &mut Step) {
        let keys: Vec<InputId> = self.states.keys().cloned().collect();
        for k in keys {
            let due = match self.states.get(&k) {
                Some(State::Pending {
                    down_at,
                    hold: Some(_),
                    ..
                }) => now.saturating_sub(*down_at) >= self.cfg.hold_ms,
                Some(State::WaitDouble { until, .. }) => now >= *until,
                _ => false,
            };
            if !due {
                continue;
            }
            match self.states.remove(&k) {
                Some(State::Pending {
                    hold: Some(hold), ..
                }) => {
                    let held = self.execute_down(&hold, &k, step);
                    self.states.insert(k, State::HoldFired(held));
                }
                Some(State::WaitDouble { tap, .. }) => self.fire_tap(tap, &k, step),
                _ => {}
            }
        }
    }

    /// «Клик»: нажатие и сразу отпускание. Без действия нажатия клавиша
    /// работает как обычно: исходное нажатие мы подавили, поэтому повторяем его.
    fn fire_tap(&mut self, tap: Option<Action>, input: &InputId, step: &mut Step) {
        match tap {
            None => {
                step.outputs.push(Output::KeyDown(input.clone()));
                step.outputs.push(Output::KeyUp(input.clone()));
            }
            Some(a) => {
                let held = self.execute_down(&a, input, step);
                self.release_held(held, input, step);
            }
        }
    }

    fn execute_down(&mut self, action: &Action, input: &InputId, step: &mut Step) -> Held {
        match action {
            Action::Transparent | Action::Block => Held::Nothing,
            // Макросы появятся на этапе 5; пока такое действие просто подавляет клавишу.
            Action::RunMacro(_) => Held::Nothing,
            Action::Key(k) => {
                step.outputs.push(Output::KeyDown(k.clone()));
                Held::Keys(vec![k.clone()])
            }
            Action::Chord(keys) => {
                for k in keys {
                    step.outputs.push(Output::KeyDown(k.clone()));
                }
                Held::Keys(keys.clone())
            }
            Action::ToggleLayer(id) => {
                if let Some(pos) = self.toggled.iter().position(|x| x == id) {
                    self.toggled.remove(pos);
                } else {
                    self.toggled.push(id.clone());
                }
                step.layers_changed = true;
                Held::Nothing
            }
            Action::HoldLayer(id) => {
                self.held_layers.insert(input.clone(), id.clone());
                step.layers_changed = true;
                Held::Layer
            }
        }
    }

    fn release_held(&mut self, held: Held, input: &InputId, step: &mut Step) {
        match held {
            Held::Keys(keys) => {
                for k in keys.into_iter().rev() {
                    step.outputs.push(Output::KeyUp(k));
                }
            }
            Held::Layer => {
                if self.held_layers.remove(input).is_some() {
                    step.layers_changed = true;
                }
            }
            Held::Nothing => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(s: &str) -> InputId {
        InputId::new(s)
    }
    fn key(s: &str) -> Action {
        Action::Key(id(s))
    }
    fn bind(input: &str, tap: Action, hold: Action, double: Action) -> Binding {
        Binding {
            input: id(input),
            tap,
            hold,
            double_tap: double,
        }
    }
    const T: Action = Action::Transparent;

    fn rt(bindings: Vec<Binding>) -> Runtime {
        let mut p = Profile::new("t");
        p.layers[0].bindings = bindings;
        p.layers.push(Layer {
            id: "nav".into(),
            name: "Nav".into(),
            priority: 50,
            bindings: vec![bind("KeyH", key("ArrowLeft"), T, T)],
            pointer: None,
        });
        Runtime::new(p, RuntimeConfig::default())
    }

    #[test]
    fn unbound_key_passes_through() {
        let mut r = rt(vec![]);
        let d = r.on_event(&id("KeyA"), true, 0);
        assert!(!d.swallow && d.outputs.is_empty());
        let u = r.on_event(&id("KeyA"), false, 10);
        assert!(!u.swallow && u.outputs.is_empty());
    }

    #[test]
    fn simple_remap_presses_and_releases_target() {
        let mut r = rt(vec![bind("CapsLock", key("Escape"), T, T)]);
        let d = r.on_event(&id("CapsLock"), true, 0);
        assert!(d.swallow);
        assert_eq!(d.outputs, vec![Output::KeyDown(id("Escape"))]);
        let u = r.on_event(&id("CapsLock"), false, 50);
        assert!(u.swallow);
        assert_eq!(u.outputs, vec![Output::KeyUp(id("Escape"))]);
    }

    #[test]
    fn block_swallows_both_edges_without_output() {
        let mut r = rt(vec![bind("MetaLeft", Action::Block, T, T)]);
        let d = r.on_event(&id("MetaLeft"), true, 0);
        let u = r.on_event(&id("MetaLeft"), false, 5);
        assert!(d.swallow && u.swallow && d.outputs.is_empty() && u.outputs.is_empty());
    }

    #[test]
    fn auto_repeat_repeats_target_key() {
        let mut r = rt(vec![bind("KeyA", key("KeyB"), T, T)]);
        r.on_event(&id("KeyA"), true, 0);
        let rep = r.on_event(&id("KeyA"), true, 500);
        assert!(rep.swallow);
        assert_eq!(rep.outputs, vec![Output::KeyDown(id("KeyB"))]);
    }

    #[test]
    fn tap_hold_quick_tap_clicks_tap_action() {
        let mut r = rt(vec![bind(
            "CapsLock",
            key("Escape"),
            Action::HoldLayer("nav".into()),
            T,
        )]);
        let d = r.on_event(&id("CapsLock"), true, 0);
        assert!(d.swallow && d.outputs.is_empty());
        let u = r.on_event(&id("CapsLock"), false, 100);
        assert!(u.swallow);
        assert_eq!(
            u.outputs,
            vec![Output::KeyDown(id("Escape")), Output::KeyUp(id("Escape"))]
        );
        assert_eq!(r.active_layer_ids(), vec!["base"]);
    }

    #[test]
    fn tap_hold_hold_activates_layer_until_release() {
        let mut r = rt(vec![bind(
            "CapsLock",
            key("Escape"),
            Action::HoldLayer("nav".into()),
            T,
        )]);
        r.on_event(&id("CapsLock"), true, 0);
        assert!(!r.tick(150).layers_changed);
        let t = r.tick(200);
        assert!(t.layers_changed);
        assert_eq!(r.active_layer_ids(), vec!["nav", "base"]);

        let h = r.on_event(&id("KeyH"), true, 250);
        assert_eq!(h.outputs, vec![Output::KeyDown(id("ArrowLeft"))]);
        r.on_event(&id("KeyH"), false, 260);

        let u = r.on_event(&id("CapsLock"), false, 400);
        assert!(u.swallow && u.layers_changed && u.outputs.is_empty());
        assert_eq!(r.active_layer_ids(), vec!["base"]);
        assert!(!r.on_event(&id("KeyH"), true, 450).swallow);
    }

    #[test]
    fn hold_without_tap_action_replays_native_key_on_tap() {
        let mut r = rt(vec![bind("KeyF", T, key("KeyG"), T)]);
        r.on_event(&id("KeyF"), true, 0);
        let u = r.on_event(&id("KeyF"), false, 60);
        assert_eq!(
            u.outputs,
            vec![Output::KeyDown(id("KeyF")), Output::KeyUp(id("KeyF"))]
        );
    }

    #[test]
    fn hold_action_key_stays_down_until_release() {
        let mut r = rt(vec![bind("KeyF", T, key("KeyG"), T)]);
        r.on_event(&id("KeyF"), true, 0);
        let t = r.tick(220);
        assert_eq!(t.outputs, vec![Output::KeyDown(id("KeyG"))]);
        let u = r.on_event(&id("KeyF"), false, 900);
        assert_eq!(u.outputs, vec![Output::KeyUp(id("KeyG"))]);
    }

    #[test]
    fn double_tap_fires_double_action() {
        let mut r = rt(vec![bind("KeyX", key("KeyA"), T, key("KeyB"))]);
        r.on_event(&id("KeyX"), true, 0);
        let u1 = r.on_event(&id("KeyX"), false, 50);
        assert!(u1.outputs.is_empty());
        let d2 = r.on_event(&id("KeyX"), true, 120);
        assert!(d2.swallow);
        assert_eq!(d2.outputs, vec![Output::KeyDown(id("KeyB"))]);
        let u2 = r.on_event(&id("KeyX"), false, 170);
        assert_eq!(u2.outputs, vec![Output::KeyUp(id("KeyB"))]);
    }

    #[test]
    fn single_tap_with_double_binding_fires_after_window() {
        let mut r = rt(vec![bind("KeyX", key("KeyA"), T, key("KeyB"))]);
        r.on_event(&id("KeyX"), true, 0);
        r.on_event(&id("KeyX"), false, 50);
        assert!(r.tick(299).outputs.is_empty());
        let t = r.tick(300);
        assert_eq!(
            t.outputs,
            vec![Output::KeyDown(id("KeyA")), Output::KeyUp(id("KeyA"))]
        );
        assert!(!r.has_timers());
    }

    #[test]
    fn release_all_releases_chord_in_reverse_order() {
        let mut r = rt(vec![bind(
            "KeyQ",
            Action::Chord(vec![id("ControlLeft"), id("KeyC")]),
            T,
            T,
        )]);
        r.on_event(&id("KeyQ"), true, 0);
        let s = r.release_all();
        assert_eq!(
            s.outputs,
            vec![Output::KeyUp(id("KeyC")), Output::KeyUp(id("ControlLeft"))]
        );
    }

    #[test]
    fn layer_change_mid_press_does_not_strand_keys() {
        let mut r = rt(vec![bind("KeyA", key("KeyB"), T, T)]);
        r.on_event(&id("KeyA"), true, 0);
        r.set_profile({
            let mut p = Profile::new("t");
            p.layers[0].bindings = vec![bind("KeyA", key("KeyC"), T, T)];
            p
        });
        let u = r.on_event(&id("KeyA"), false, 10);
        assert_eq!(u.outputs, vec![Output::KeyUp(id("KeyB"))]);
    }

    #[test]
    fn toggle_layer_flips_on_each_press() {
        let mut r = rt(vec![bind("F1", Action::ToggleLayer("nav".into()), T, T)]);
        let d = r.on_event(&id("F1"), true, 0);
        assert!(d.swallow && d.layers_changed);
        assert_eq!(r.active_layer_ids()[0], "nav");
        r.on_event(&id("F1"), false, 10);
        let d2 = r.on_event(&id("F1"), true, 20);
        assert!(d2.layers_changed);
        assert_eq!(r.active_layer_ids(), vec!["base"]);
    }

    #[test]
    fn context_change_reports_layer_change() {
        let mut p = Profile::new("t");
        p.layers.push(Layer {
            id: "g".into(),
            name: "G".into(),
            priority: 10,
            bindings: vec![],
            pointer: Some(PointerSettings {
                speed: 8,
                enhance_precision: false,
            }),
        });
        p.rules.push(ContextRule {
            layer: "g".into(),
            when: Matcher {
                process: Some("game.exe".into()),
                ..Default::default()
            },
        });
        let mut r = Runtime::new(p, RuntimeConfig::default());
        assert!(r.pointer_settings().is_none());
        assert!(r.set_context(Some("GAME.exe".into()), None));
        assert_eq!(r.pointer_settings().unwrap().speed, 8);
        assert!(!r.set_context(Some("game.exe".into()), Some("x".into())));
    }
}
