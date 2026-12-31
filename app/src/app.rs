//! What the window and the phone session share.

use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Default)]
pub struct App {
    /// Volume in percent.
    pub volume: AtomicU32,
    /// What the phone last reported.
    pub muted: AtomicBool,
    /// Latest peak level and when it arrived; old values are not shown.
    pub level: Mutex<Option<(f32, Instant)>>,
    pub audio_error: Mutex<Option<String>>,
}

pub type Shared = Arc<App>;
