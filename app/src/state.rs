use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Default, PartialEq)]
pub enum Status {
    #[default]
    Waiting,
    Connected(String),
    Error(String),
}

#[derive(Default)]
pub struct State {
    pub status: Status,
    /// Latest peak level and when it arrived; old values are not shown.
    pub level: Option<(f32, Instant)>,
}

pub type Shared = Arc<Mutex<State>>;
