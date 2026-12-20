//! Стартовые шаблоны слоёв для игровых режимов. Это отправная точка,
//! которую пользователь правит под себя, а не «правильные» настройки.

use crate::engine::validate;
use crate::error::CoreError;
use crate::model::*;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ModeInfo {
    pub mode: GameMode,
    pub title: &'static str,
    pub description: &'static str,
    pub layer_id: String,
}

pub fn layer_id(mode: GameMode) -> String {
    format!("mode-{}", mode.slug())
}

fn title(mode: GameMode) -> &'static str {
    match mode {
        GameMode::Fps => "FPS",
        GameMode::Moba => "MOBA",
        GameMode::Rpg => "RPG",
        GameMode::Rts => "Стратегии",
        GameMode::Work => "Работа",
    }
}

fn description(mode: GameMode) -> &'static str {
    match mode {
        GameMode::Fps => "Указатель без ускорения: одно и то же движение руки всегда даёт один и тот же поворот. Клавиши Windows блокируются, чтобы случайно не свернуть игру.",
        GameMode::Moba => "Скорость указателя чуть выше для быстрых кликов по карте и интерфейсу, без ускорения.",
        GameMode::Rpg => "Спокойный режим без ускорения указателя. Клавиши не меняются: добавьте свои привязки под панель умений.",
        GameMode::Rts => "Повышенная скорость указателя для перемещения по большой карте, без ускорения.",
        GameMode::Work => "Обычные настройки Windows: скорость 10 и повышенная точность включена.",
    }
}

pub fn catalog() -> Vec<ModeInfo> {
    GameMode::ALL
        .iter()
        .map(|&m| ModeInfo {
            mode: m,
            title: title(m),
            description: description(m),
            layer_id: layer_id(m),
        })
        .collect()
}

fn build_layer(mode: GameMode) -> Layer {
    let (speed, enhance) = match mode {
        GameMode::Fps | GameMode::Rpg => (10, false),
        GameMode::Moba => (12, false),
        GameMode::Rts => (13, false),
        GameMode::Work => (10, true),
    };
    let bindings = if mode == GameMode::Fps {
        ["MetaLeft", "MetaRight"]
            .iter()
            .map(|k| Binding {
                input: InputId::new(k),
                tap: Action::Block,
                hold: Action::Transparent,
                double_tap: Action::Transparent,
            })
            .collect()
    } else {
        vec![]
    };
    Layer {
        id: layer_id(mode),
        name: title(mode).to_owned(),
        priority: 20,
        bindings,
        pointer: Some(PointerSettings {
            speed,
            enhance_precision: enhance,
        }),
    }
}

/// Добавляет слой режима и правило «контекст.режим = этот режим».
pub fn add_mode(profile: &mut Profile, mode: GameMode) -> Result<(), CoreError> {
    let id = layer_id(mode);
    if profile.layer(&id).is_some() {
        return Err(CoreError::Invalid(format!(
            "слой режима «{}» уже добавлен",
            title(mode)
        )));
    }
    profile.layers.push(build_layer(mode));
    profile.rules.push(ContextRule {
        layer: id,
        when: Matcher {
            mode: Some(mode),
            ..Default::default()
        },
    });
    validate(profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{pointer_settings, resolve};

    #[test]
    fn every_mode_template_is_valid_and_unique() {
        let mut p = Profile::new("t");
        for m in GameMode::ALL {
            add_mode(&mut p, m).unwrap();
        }
        assert_eq!(p.layers.len(), 6);
        assert!(add_mode(&mut p, GameMode::Fps).is_err());
    }

    #[test]
    fn fps_template_blocks_win_key_only_in_fps_context() {
        let mut p = Profile::new("t");
        add_mode(&mut p, GameMode::Fps).unwrap();
        let fps = Context {
            mode: Some(GameMode::Fps),
            ..Default::default()
        };
        let key = InputId::new("MetaLeft");
        assert_eq!(
            resolve(&p, &fps, &key, Gesture::Tap).unwrap().action,
            Action::Block
        );
        assert!(resolve(&p, &Context::default(), &key, Gesture::Tap).is_none());
        assert!(!pointer_settings(&p, &fps).unwrap().enhance_precision);
    }
}
