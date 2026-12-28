//! Active game session facade re-exporting weapons, springs, and gameplay submodules.

mod gameplay;
mod springs;
#[cfg(test)]
mod tests;
mod weapons;

pub(super) use gameplay::*;
pub(super) use springs::*;
pub(super) use weapons::*;
