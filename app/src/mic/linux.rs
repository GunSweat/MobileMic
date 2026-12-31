//! A PipeWire/PulseAudio pipe source: whatever is written to its FIFO is what apps record.

use crate::app::Shared;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::process::Command;
use std::sync::Arc;

/// One page: about 43 ms of audio, which bounds the delay when nobody is recording.
const PIPE_BYTES: usize = 4096;

pub struct VirtualMic {
    fifo: Arc<File>,
    module: String,
    /// The default source before we took it over.
    previous: Option<String>,
}

/// Writes into the microphone from another thread.
pub struct Sink(Arc<File>);

impl Sink {
    /// Never blocks. Audio that does not fit is dropped.
    pub fn write(&self, pcm: &[u8]) {
        // Pipe writes up to PIPE_BUF are all or nothing, so samples stay whole.
        for chunk in pcm.chunks(PIPE_BYTES.min(libc::PIPE_BUF)) {
            if (&*self.0).write(chunk).is_err() {
                break;
            }
        }
    }
}

/// Debug builds can use another name, to test next to a running MobileMic.
fn name() -> String {
    cfg!(debug_assertions)
        .then(|| std::env::var("MOBILEMIC_SOURCE").ok())
        .flatten()
        .unwrap_or_else(|| "MobileMic".into())
}

fn pactl(args: &[&str]) -> io::Result<String> {
    let out = Command::new("pactl").args(args).output()?;
    if !out.status.success() {
        let msg = String::from_utf8_lossy(&out.stderr);
        return Err(io::Error::other(format!("pactl: {}", msg.trim())));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Removes a source left behind by a run that did not exit cleanly.
fn unload_stale() -> io::Result<()> {
    for line in pactl(&["list", "short", "modules"])?.lines() {
        let ours = line.contains("module-pipe-source")
            && line
                .split_whitespace()
                .any(|w| w == format!("source_name={}", name()));
        if let (true, Some(id)) = (ours, line.split_whitespace().next()) {
            pactl(&["unload-module", id])?;
        }
    }
    Ok(())
}

impl VirtualMic {
    pub fn create(_: &Shared) -> Result<Self, String> {
        Self::open().map_err(|e| format!("Could not create the microphone: {e}"))
    }

    fn open() -> io::Result<Self> {
        unload_stale()?;
        let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
        let path = format!("{dir}/mobilemic.fifo");
        let _ = std::fs::remove_file(&path);
        let module = pactl(&[
            "load-module",
            "module-pipe-source",
            &format!("source_name={}", name()),
            &format!("source_properties=device.description={}", name()),
            &format!("file={path}"),
            "format=s16le",
            "rate=48000",
            "channels=1",
        ])?;
        let fifo = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&path)
            .inspect_err(|_| {
                let _ = pactl(&["unload-module", &module]);
            })?;
        // SAFETY: fcntl on a descriptor we own, with an integer argument.
        unsafe {
            libc::fcntl(
                fifo.as_raw_fd(),
                libc::F_SETPIPE_SZ,
                PIPE_BYTES as libc::c_int,
            )
        };
        Ok(Self {
            fifo: Arc::new(fifo),
            module,
            previous: None,
        })
    }

    pub fn sink(&self) -> Sink {
        Sink(self.fifo.clone())
    }

    /// Makes apps record from this microphone, or puts the old choice back.
    pub fn set_default(&mut self, on: bool) -> io::Result<()> {
        if on {
            let current = pactl(&["get-default-source"])?;
            if current != name() {
                self.previous = Some(current);
            }
            pactl(&["set-default-source", &name()])?;
        } else if let Some(previous) = self.previous.take() {
            pactl(&["set-default-source", &previous])?;
        }
        Ok(())
    }
}

impl Drop for VirtualMic {
    fn drop(&mut self) {
        let _ = self.set_default(false);
        let _ = pactl(&["unload-module", &self.module]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    #[ignore = "needs a running audio server"]
    fn creates_source_and_write_never_blocks() {
        let listed = || {
            pactl(&["list", "short", "sources"])
                .unwrap()
                .contains(&name())
        };
        let mic = VirtualMic::open().unwrap();
        let sink = mic.sink();
        assert!(listed());
        let start = Instant::now();
        for _ in 0..1000 {
            sink.write(&[0; 960]);
        }
        assert!(start.elapsed() < Duration::from_secs(1));
        drop(mic);
        std::thread::sleep(Duration::from_millis(300));
        assert!(!listed());
    }
}
