//! SMT IV series engine shared by the IV and Apocalypse frontends.
pub mod art;
pub mod camera;
pub mod i18n;
pub mod metrics;
pub mod mods;
pub mod pacing;
pub mod presenter;
pub mod saves;
pub mod scene;
pub mod sprites;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
