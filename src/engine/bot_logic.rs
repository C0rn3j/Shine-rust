//! Reader for the entity-based AI definitions in `Data/Scripts/*.map`.
//!
//! These records describe original-engine behavior; parsing them does not
//! execute the instruction, rule, objective, or procedure graph.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

// 0 = unset (fall back to SHINE_AI_LEGACY_OG_BUGS env var), 1 = force false, 2 = force true.
static LEGACY_OG_BUGS_OVERRIDE: AtomicU8 = AtomicU8::new(0);
static LEGACY_OG_BUGS_ENV: OnceLock<bool> = OnceLock::new();

thread_local! {
    static LEGACY_OG_BUGS_TLS: Cell<Option<bool>> = const { Cell::new(None) };
}

fn parse_legacy_og_bugs_env() -> bool {
    std::env::var("SHINE_AI_LEGACY_OG_BUGS").ok().is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

/// Returns `true` when parity testing mode simulating verified OG `ShineEng.dll`
/// AI bugs is enabled via `SHINE_AI_LEGACY_OG_BUGS=1`, `--legacy-og-bugs`, or
/// [`ScopedLegacyOgBugs`]. Defaults to `false`.
pub fn legacy_og_bugs_enabled() -> bool {
    if let Some(tls) = LEGACY_OG_BUGS_TLS.with(Cell::get) {
        return tls;
    }
    match LEGACY_OG_BUGS_OVERRIDE.load(Ordering::Relaxed) {
        1 => false,
        2 => true,
        _ => *LEGACY_OG_BUGS_ENV.get_or_init(parse_legacy_og_bugs_env),
    }
}

/// Overrides [`legacy_og_bugs_enabled`] process-wide (used by `--legacy-og-bugs`).
pub fn set_legacy_og_bugs(enabled: bool) {
    LEGACY_OG_BUGS_OVERRIDE.store(if enabled { 2 } else { 1 }, Ordering::Relaxed);
}

/// Thread-local guard enabling or disabling OG legacy bug simulation for the
/// current thread without racing parallel unit tests.
pub struct ScopedLegacyOgBugs(Option<bool>);

impl ScopedLegacyOgBugs {
    pub fn enter(enabled: bool) -> Self {
        let prev = LEGACY_OG_BUGS_TLS.with(|slot| slot.replace(Some(enabled)));
        Self(prev)
    }
}

impl Drop for ScopedLegacyOgBugs {
    fn drop(&mut self) {
        let prev = self.0;
        LEGACY_OG_BUGS_TLS.with(|slot| slot.set(prev));
    }
}


mod combat;
mod item_scoring;
mod mode_scoring;
mod navigation;
mod parser;
mod profile;
#[cfg(test)]
mod tests;

pub use combat::*;
pub use item_scoring::*;
pub use mode_scoring::*;
pub use navigation::*;
pub use parser::*;
pub(crate) use parser::patrol_graph_and_clusters_with_frames;
#[cfg(test)]
pub(crate) use parser::patrol_graph_with_frames;
pub use profile::*;
