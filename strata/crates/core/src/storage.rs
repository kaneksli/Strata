//! Хранение профилей в читаемом TOML. Запись атомарная: сначала во
//! временный файл, затем переименование, чтобы сбой не испортил профиль.

use crate::engine::validate;
use crate::error::CoreError;
use crate::model::Profile;
use std::fs;
use std::path::Path;

pub fn to_toml(profile: &Profile) -> Result<String, CoreError> {
    validate(profile)?;
    Ok(toml::to_string_pretty(profile)?)
}

pub fn from_toml(text: &str) -> Result<Profile, CoreError> {
    let p: Profile = toml::from_str(text)?;
    validate(&p)?;
    Ok(p)
}

pub fn save(profile: &Profile, path: &Path) -> Result<(), CoreError> {
    let text = to_toml(profile)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load(path: &Path) -> Result<Profile, CoreError> {
    from_toml(&fs::read_to_string(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn roundtrip_via_file() {
        let mut p = Profile::new("roundtrip");
        p.layers[0].bindings.push(Binding {
            input: InputId::new("KeyQ"),
            tap: Action::Chord(vec![InputId::new("ControlLeft"), InputId::new("KeyC")]),
            hold: Action::Transparent,
            double_tap: Action::RunMacro("m1".into()),
        });
        let dir = std::env::temp_dir().join(format!("strata-test-{}", std::process::id()));
        let path = dir.join("p.toml");
        save(&p, &path).unwrap();
        assert_eq!(load(&path).unwrap(), p);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn invalid_profile_is_rejected_on_load() {
        assert!(from_toml("name = \"x\"\nlayers = []").is_err());
    }
}
