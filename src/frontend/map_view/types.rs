//! Core map-view types re-exported from cohesive submodules.

#[cfg(feature = "frontend")]
pub(super) use super::particles::*;
#[cfg(feature = "frontend")]
pub(super) use super::sky::*;
#[cfg(feature = "frontend")]
pub(super) use super::view_weapon::*;
pub use super::weapon_rules::*;

mod animation;
mod bot_actor;
mod effects;
#[cfg(feature = "frontend")]
mod surface;
mod world;

pub use animation::*;
pub use bot_actor::*;
pub use effects::*;
#[cfg(feature = "frontend")]
pub(super) use surface::*;
pub use world::*;
