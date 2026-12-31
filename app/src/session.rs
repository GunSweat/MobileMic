//! One phone's session: audio in, settings both ways.

use crate::app::Shared;
use crate::audio;
use crate::mic::Sink;
use pmb::host::Session;
use pmb::wire::Message;
use std::io;
use std::sync::atomic::Ordering;
use std::time::Instant;

pub fn run(session: &mut Session, app: &Shared, sink: &Sink) -> io::Result<()> {
    app.muted.store(false, Ordering::Relaxed);
    // Keep the sender alive: the window uses it until the session ends.
    let (_sender, mut receiving) = session.ready()?;
    loop {
        let message = receiving.receive()?;
        // A newer phone took over; its audio must not be mixed with ours.
        if !session.is_current() {
            return Ok(());
        }
        match message {
            Message::Data(mut pcm) => {
                let level = audio::process(&mut pcm, app.volume.load(Ordering::Relaxed));
                sink.write(&pcm);
                *app.level.lock().unwrap() = Some((level, Instant::now()));
            }
            Message::Control(key, value) if key == "mute" => {
                app.muted.store(value == "1", Ordering::Relaxed);
            }
            _ => {}
        }
    }
}
