//! A headless browser per feature that agents drive through the DevTools protocol, and the person watches in the pane.

pub mod browser;
pub mod camera;
pub mod cdp;
pub mod engine;
pub mod keys;
pub mod manager;
pub mod profiles;
pub mod snapshot;

pub use camera::HeadlessCamera;
pub use manager::{Browsers, Preview};
