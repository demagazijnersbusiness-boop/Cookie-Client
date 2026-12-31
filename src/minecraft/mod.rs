//! Versions, installation and launching of the game itself.

pub mod install;
pub mod launch;
pub mod manifest;
pub mod version;

#[cfg(all(test, unix))]
mod pipeline_test;
