#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
pub const HINT: &str = "In Discord, OBS etc. choose the microphone \"MobileMic\".";

#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub const HINT: &str = "In Discord, OBS etc. choose the microphone \"CABLE Output\".";
