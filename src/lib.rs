//! Portable engine and renderer library. Windows DLL hooks and ABI shims live in `win32_bridge`.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

pub mod engine;
pub mod frontend;
pub mod renderer;
#[path = "win32_bridge/rendogl_abi/mod.rs"]
pub mod rendogl_abi;

// 0 = unset (fall back to SHINE_LEGACY env var), 1 = force false, 2 = force true.
static LEGACY_MODE_OVERRIDE: AtomicU8 = AtomicU8::new(0);
static LEGACY_MODE_ENV: OnceLock<bool> = OnceLock::new();

thread_local! {
    static LEGACY_MODE_TLS: Cell<Option<bool>> = const { Cell::new(None) };
}

fn parse_legacy_mode_env() -> bool {
    std::env::var("SHINE_LEGACY").ok().is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

/// Returns `true` when strict OG parity mode is enabled via `--legacy`,
/// `SHINE_LEGACY=1` (or `?legacy` in `ShineWeb`), or [`ScopedLegacyMode`].
/// Defaults to `false`.
pub fn legacy_mode_enabled() -> bool {
    if let Some(tls) = LEGACY_MODE_TLS.with(Cell::get) {
        return tls;
    }
    match LEGACY_MODE_OVERRIDE.load(Ordering::Relaxed) {
        1 => false,
        2 => true,
        _ => *LEGACY_MODE_ENV.get_or_init(parse_legacy_mode_env),
    }
}

/// Overrides [`legacy_mode_enabled`] process-wide (used by `--legacy`).
pub fn set_legacy_mode(enabled: bool) {
    LEGACY_MODE_OVERRIDE.store(if enabled { 2 } else { 1 }, Ordering::Relaxed);
}

/// Thread-local guard enabling or disabling strict OG legacy mode for the
/// current thread without racing parallel tests.
pub struct ScopedLegacyMode(Option<bool>);

impl ScopedLegacyMode {
    pub fn enter(enabled: bool) -> Self {
        let prev = LEGACY_MODE_TLS.with(|slot| slot.replace(Some(enabled)));
        Self(prev)
    }
}

impl Drop for ScopedLegacyMode {
    fn drop(&mut self) {
        let prev = self.0;
        LEGACY_MODE_TLS.with(|slot| slot.set(prev));
    }
}

// Exercise the architecture-independent x86 byte generator on non-Windows too.
#[cfg(test)]
#[path = "win32_bridge/sound_trace.rs"]
mod sound_trace;

#[cfg(test)]
mod legacy_mode_tests {
    use super::*;

    #[test]
    fn legacy_mode_scoped_override_defaults_false_and_restores() {
        assert!(!legacy_mode_enabled());
        {
            let _outer = ScopedLegacyMode::enter(true);
            assert!(legacy_mode_enabled());
            {
                let _inner = ScopedLegacyMode::enter(false);
                assert!(!legacy_mode_enabled());
            }
            assert!(legacy_mode_enabled());
        }
        assert!(!legacy_mode_enabled());
    }
}
