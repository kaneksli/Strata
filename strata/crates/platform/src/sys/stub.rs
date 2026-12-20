use crate::Handler;
use std::sync::Arc;
use strata_core::model::{InputId, PointerSettings};

pub const SUPPORTED: bool = false;

pub fn foreground() -> Option<(String, String)> {
    None
}

pub fn inject(_input: &InputId, _down: bool) {}

pub struct Hooks;

impl Hooks {
    pub fn install(_handler: Arc<Handler>) -> Result<Hooks, String> {
        Err("Перехват ввода доступен только в Windows".into())
    }
}

pub struct PointerGuard;

impl PointerGuard {
    pub fn new() -> Self {
        PointerGuard
    }
    pub fn apply(&mut self, _settings: Option<PointerSettings>) {}
}

impl Default for PointerGuard {
    fn default() -> Self {
        Self::new()
    }
}
