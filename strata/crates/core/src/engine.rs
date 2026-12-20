//! Движок слоёв: какие слои активны в контексте и какое действие
//! получает нажатие. Правило простое и видимое пользователю:
//! побеждает активный слой с наибольшим приоритетом, который
//! не «прозрачен» для этой клавиши.

use crate::error::CoreError;
use crate::model::*;
use std::collections::HashSet;

impl Matcher {
    fn is_empty(&self) -> bool {
        self.process.is_none() && self.window_title_contains.is_none() && self.mode.is_none()
    }

    pub fn matches(&self, ctx: &Context) -> bool {
        // Пустое условие не должно включать слой всегда: это почти наверняка ошибка.
        if self.is_empty() {
            return false;
        }
        if let Some(p) = &self.process {
            match &ctx.process {
                Some(cp) if cp.eq_ignore_ascii_case(p) => {}
                _ => return false,
            }
        }
        if let Some(t) = &self.window_title_contains {
            match &ctx.window_title {
                Some(ct) if ct.to_lowercase().contains(&t.to_lowercase()) => {}
                _ => return false,
            }
        }
        if let Some(m) = self.mode {
            if ctx.mode != Some(m) {
                return false;
            }
        }
        true
    }
}

/// Активные слои от самого важного к базовому. `base` включён всегда.
pub fn active_layers<'a>(profile: &'a Profile, ctx: &Context) -> Vec<&'a Layer> {
    let mut ids: HashSet<&str> = HashSet::new();
    ids.insert(BASE_LAYER_ID);
    for r in &profile.rules {
        if r.when.matches(ctx) {
            ids.insert(r.layer.as_str());
        }
    }
    for m in &ctx.manual_layers {
        ids.insert(m.as_str());
    }
    let mut out: Vec<&Layer> = profile
        .layers
        .iter()
        .filter(|l| ids.contains(l.id.as_str()))
        .collect();
    out.sort_by_key(|l| std::cmp::Reverse(l.priority));
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub action: Action,
    /// Слой, который принял решение (для отображения в интерфейсе).
    pub layer_id: String,
}

/// Находит действие для клавиши и жеста. `None` — штатное поведение.
pub fn resolve(profile: &Profile, ctx: &Context, input: &InputId, g: Gesture) -> Option<Resolved> {
    for layer in active_layers(profile, ctx) {
        if let Some(b) = layer.bindings.iter().find(|b| &b.input == input) {
            let a = b.action_for(g);
            if *a != Action::Transparent {
                return Some(Resolved {
                    action: a.clone(),
                    layer_id: layer.id.clone(),
                });
            }
        }
    }
    None
}

/// Настройки указателя из самого важного активного слоя, где они заданы.
pub fn pointer_settings(profile: &Profile, ctx: &Context) -> Option<PointerSettings> {
    active_layers(profile, ctx).iter().find_map(|l| l.pointer)
}

/// Проверка профиля перед сохранением и применением.
pub fn validate(profile: &Profile) -> Result<(), CoreError> {
    let bad = |m: String| Err(CoreError::Invalid(m));
    let mut seen = HashSet::new();
    for l in &profile.layers {
        if !seen.insert(l.id.as_str()) {
            return bad(format!("повторяющийся слой «{}»", l.id));
        }
        if let Some(p) = l.pointer {
            if !(1..=20).contains(&p.speed) {
                return bad(format!(
                    "слой «{}»: скорость указателя должна быть 1–20",
                    l.id
                ));
            }
        }
    }
    match profile.layer(BASE_LAYER_ID) {
        None => return bad("нет базового слоя «base»".into()),
        Some(b) if b.priority != 0 => return bad("у «base» приоритет должен быть 0".into()),
        _ => {}
    }
    for r in &profile.rules {
        if profile.layer(&r.layer).is_none() {
            return bad(format!(
                "правило ссылается на неизвестный слой «{}»",
                r.layer
            ));
        }
        if r.when.is_empty() {
            return bad(format!("у правила для «{}» пустое условие", r.layer));
        }
    }
    for l in &profile.layers {
        for b in &l.bindings {
            for a in [&b.tap, &b.hold, &b.double_tap] {
                match a {
                    Action::Key(k) if k.0.is_empty() => {
                        return bad(format!(
                            "«{}»: у клавиши {} не выбрана целевая клавиша",
                            l.id, b.input.0
                        ));
                    }
                    Action::Chord(v) if v.is_empty() || v.iter().any(|k| k.0.is_empty()) => {
                        return bad(format!(
                            "«{}»: у клавиши {} не задано сочетание",
                            l.id, b.input.0
                        ));
                    }
                    _ => {}
                }
                if let Action::ToggleLayer(t) | Action::HoldLayer(t) = a {
                    if profile.layer(t).is_none() {
                        return bad(format!(
                            "«{}»: действие ссылается на неизвестный слой «{}»",
                            l.id, t
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Profile {
        let mut p = Profile::new("test");
        p.layers[0].bindings.push(Binding {
            input: InputId::new("CapsLock"),
            tap: Action::Key(InputId::new("Escape")),
            hold: Action::HoldLayer("nav".into()),
            double_tap: Action::Transparent,
        });
        p.layers.push(Layer {
            id: "fps".into(),
            name: "FPS".into(),
            priority: 20,
            bindings: vec![Binding {
                input: InputId::new("CapsLock"),
                tap: Action::Block,
                hold: Action::Transparent,
                double_tap: Action::Transparent,
            }],
            pointer: Some(PointerSettings {
                speed: 10,
                enhance_precision: false,
            }),
        });
        p.layers.push(Layer {
            id: "nav".into(),
            name: "Nav".into(),
            priority: 50,
            bindings: vec![],
            pointer: None,
        });
        p.rules.push(ContextRule {
            layer: "fps".into(),
            when: Matcher {
                process: Some("CS2.exe".into()),
                ..Default::default()
            },
        });
        p
    }

    #[test]
    fn base_applies_without_context() {
        let p = sample();
        let r = resolve(
            &p,
            &Context::default(),
            &InputId::new("CapsLock"),
            Gesture::Tap,
        )
        .unwrap();
        assert_eq!(r.layer_id, "base");
    }

    #[test]
    fn app_layer_overrides_base_case_insensitive() {
        let p = sample();
        let ctx = Context {
            process: Some("cs2.EXE".into()),
            ..Default::default()
        };
        let r = resolve(&p, &ctx, &InputId::new("CapsLock"), Gesture::Tap).unwrap();
        assert_eq!((r.layer_id.as_str(), r.action), ("fps", Action::Block));
    }

    #[test]
    fn transparent_falls_through_to_lower_layer() {
        let p = sample();
        let ctx = Context {
            process: Some("cs2.exe".into()),
            ..Default::default()
        };
        let r = resolve(&p, &ctx, &InputId::new("CapsLock"), Gesture::Hold).unwrap();
        assert_eq!(r.layer_id, "base");
    }

    #[test]
    fn unbound_key_is_passthrough() {
        let p = sample();
        assert!(resolve(&p, &Context::default(), &InputId::new("KeyW"), Gesture::Tap).is_none());
    }

    #[test]
    fn manual_layer_has_priority_order() {
        let p = sample();
        let ctx = Context {
            manual_layers: vec!["nav".into()],
            ..Default::default()
        };
        assert_eq!(active_layers(&p, &ctx)[0].id, "nav");
    }

    #[test]
    fn pointer_comes_from_top_layer_that_sets_it() {
        let p = sample();
        let ctx = Context {
            process: Some("cs2.exe".into()),
            ..Default::default()
        };
        assert!(!pointer_settings(&p, &ctx).unwrap().enhance_precision);
        assert!(pointer_settings(&p, &Context::default()).is_none());
    }

    #[test]
    fn empty_matcher_never_matches() {
        assert!(!Matcher::default().matches(&Context::default()));
    }

    #[test]
    fn validation_catches_errors() {
        assert!(validate(&sample()).is_ok());
        let mut p = sample();
        p.rules[0].layer = "ghost".into();
        assert!(validate(&p).is_err());
        let mut p = sample();
        p.layers[1].pointer = Some(PointerSettings {
            speed: 99,
            enhance_precision: true,
        });
        assert!(validate(&p).is_err());
        let mut p = sample();
        p.layers[0].bindings[0].hold = Action::HoldLayer("ghost".into());
        assert!(validate(&p).is_err());
        let mut p = sample();
        p.layers[0].bindings[0].tap = Action::Key(InputId::new(""));
        assert!(validate(&p).is_err());
        let mut p = sample();
        p.layers[0].bindings[0].tap = Action::Chord(vec![]);
        assert!(validate(&p).is_err());
    }
}
