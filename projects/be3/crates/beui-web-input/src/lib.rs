pub mod ime_mirror;
pub mod keys;
pub mod room;
pub mod wheel;

#[cfg(target_arch = "wasm32")]
mod agent;

#[cfg(target_arch = "wasm32")]
pub use agent::text_agent;

#[cfg(target_arch = "wasm32")]
pub mod preferences;

#[cfg(target_arch = "wasm32")]
pub mod links;

#[cfg(target_arch = "wasm32")]
pub mod opened;

#[cfg(target_arch = "wasm32")]
pub mod share;

#[cfg(target_arch = "wasm32")]
pub mod time_zone;
