#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::start;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::start;
