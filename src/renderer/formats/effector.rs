//! Strict, portable recognition of the shipped Cursor material.
//! This does not construct an engine object or submit drawing commands.

mod cursor;
mod script;
mod ui;
#[cfg(test)]
mod tests;

pub use cursor::*;
pub use script::*;
pub use ui::*;
