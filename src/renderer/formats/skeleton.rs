//! Bounded, approximate static SMD hierarchy for debug visualization.
//! This is not the original animation evaluator.

#[path = "../../../shared/smd_pose.rs"]
pub(crate) mod smd_pose;
pub use smd_pose::PoseBone;

mod parse;
mod pose;
mod skinning;
#[cfg(test)]
mod tests;

pub use pose::*;
