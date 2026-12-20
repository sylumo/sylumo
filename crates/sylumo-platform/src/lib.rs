//! Platform trait, headless backend, and Linux desktop helpers.

#![allow(missing_docs)]
#![allow(
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::upper_case_acronyms
)]

#[cfg(target_os = "linux")]
pub mod desktop;
pub mod null;
pub mod platform;

pub use null::NullPlatform;
pub use platform::{Platform, WindowHandle};
