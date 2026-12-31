//! A PipeWire/PulseAudio pipe source: whatever is written to its FIFO is what apps record.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::process::Command;

const NAME: &str = "MobileMic";
/// One page: about 43 ms of audio, which bounds the delay when nobody is recording.
const PIPE_BYTES: usize = 4096;

pub struct VirtualMic {
    fifo: File,
    module: String,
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
                .any(|w| w == format!("source_name={NAME}"));
        if let (true, Some(id)) = (ours, line.split_whitespace().next()) {
            pactl(&["unload-module", id])?;
        }
    }
    Ok(())
}

impl VirtualMic {
    pub fn create() -> io::Result<Self> {
        unload_stale()?;
        let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
        let path = format!("{dir}/mobilemic.fifo");
        let _ = std::fs::remove_file(&path);
        let module = pactl(&[
            "load-module",
            "module-pipe-source",
            &format!("source_name={NAME}"),
            &format!("source_properties=device.description={NAME}"),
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
        Ok(Self { fifo, module })
    }

    /// Never blocks. Audio that does not fit is dropped.
    pub fn write(&mut self, pcm: &[u8]) {
        // Pipe writes up to PIPE_BUF are all or nothing, so samples stay whole.
        for chunk in pcm.chunks(PIPE_BYTES.min(libc::PIPE_BUF)) {
            if self.fifo.write(chunk).is_err() {
                break;
            }
        }
    }
}

impl Drop for VirtualMic {
    fn drop(&mut self) {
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
        let listed = || pactl(&["list", "short", "sources"]).unwrap().contains(NAME);
        let mut mic = VirtualMic::create().unwrap();
        assert!(listed());
        let start = Instant::now();
        for _ in 0..1000 {
            mic.write(&[0; 960]);
        }
        assert!(start.elapsed() < Duration::from_secs(1));
        drop(mic);
        std::thread::sleep(Duration::from_millis(300));
        assert!(!listed());
    }
}
