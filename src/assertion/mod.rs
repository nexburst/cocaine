//! Platform-specific "stay awake" assertions.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
pub use linux::Assertion;
#[cfg(target_os = "macos")]
pub use macos::Assertion;

/// What kind of sleep to prevent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Prevent idle system sleep; the display may still turn off.
    System,
    /// Prevent the display from blanking/locking too (which also keeps the system awake).
    Display,
}
