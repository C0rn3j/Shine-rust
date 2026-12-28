//! Bounded SMA action metadata. This does not execute animation or callbacks.

mod clock_parse;
mod preview_gates;
mod slot_state;
#[cfg(test)]
mod tests;

pub use clock_parse::*;
pub use preview_gates::*;
pub use slot_state::*;
