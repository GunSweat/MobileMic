#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{Sink, VirtualMic};
#[cfg(target_os = "linux")]
pub const HINT: &str = "In Discord, OBS etc. choose the microphone \"MobileMic\".";

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{Sink, VirtualMic};
#[cfg(windows)]
pub const HINT: &str = "In Discord, OBS etc. choose the microphone \"CABLE Output\".";
