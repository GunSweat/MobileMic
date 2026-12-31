//! RFCOMM server via BlueZ. The phone finds it by the service UUID.

use crate::level::level;
use crate::mic::linux::VirtualMic;
use crate::protocol::{Aligner, HEADER, SERVICE_UUID, check_header};
use crate::state::{Shared, Status};
use bluer::rfcomm::{Profile, Role, Stream};
use eframe::egui;
use futures::StreamExt;
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::runtime::Runtime;
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::timeout;

/// Dropping a stream leaves the link up, because BlueZ keeps its own copy of the socket.
fn hang_up(stream: &Stream) {
    // SAFETY: shutdown on a descriptor that `stream` keeps open.
    unsafe { libc::shutdown(stream.as_raw_fd(), libc::SHUT_RDWR) };
}

/// Dropping this stops the server and removes the microphone.
pub struct Server(Runtime);

pub fn start(state: Shared) -> std::io::Result<Server> {
    let runtime = Runtime::new()?;
    let mic = VirtualMic::create()?;
    runtime.spawn(serve(state, mic));
    Ok(Server(runtime))
}

impl Server {
    /// Close the window on Ctrl-C or kill, so the microphone is removed.
    pub fn close_on_signal(&self, ctx: &egui::Context) {
        for kind in [SignalKind::interrupt(), SignalKind::terminate()] {
            let ctx = ctx.clone();
            self.0.spawn(async move {
                if let Ok(mut s) = signal(kind) {
                    s.recv().await;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    ctx.request_repaint();
                }
            });
        }
    }
}

async fn serve(state: Shared, mut mic: VirtualMic) {
    if let Err(e) = run(&state, &mut mic).await {
        eprintln!("Bluetooth: {e}");
        state.lock().unwrap().status = Status::Error(format!("Bluetooth: {e}"));
    }
}

async fn run(state: &Shared, mic: &mut VirtualMic) -> bluer::Result<()> {
    let session = bluer::Session::new().await?;
    let mut incoming = session
        .register_profile(Profile {
            uuid: bluer::Uuid::from_u128(SERVICE_UUID),
            name: Some("MobileMic".into()),
            role: Some(Role::Server),
            // 0 lets BlueZ pick a channel. Without it no server is opened at all.
            channel: Some(0),
            require_authentication: Some(true),
            require_authorization: Some(false),
            ..Default::default()
        })
        .await?;

    let mut phone: Option<Stream> = None;
    let mut aligner = Aligner::default();
    let mut buf = [0u8; 4096];
    loop {
        tokio::select! {
            request = incoming.next() => {
                let Some(request) = request else {
                    return Err(std::io::Error::other("service was closed, restart the app").into());
                };
                let address = request.device();
                // A new phone connection replaces the old one, which may be a dead link.
                let Ok(mut stream) = request.accept() else {
                    continue;
                };
                let mut header = [0u8; HEADER.len()];
                let got = timeout(Duration::from_secs(5), stream.read_exact(&mut header)).await;
                if !matches!(got, Ok(Ok(_))) || !check_header(&header) {
                    hang_up(&stream);
                    continue;
                }
                let name = match session.default_adapter().await?.device(address) {
                    Ok(device) => device.alias().await.unwrap_or_else(|_| address.to_string()),
                    Err(_) => address.to_string(),
                };
                if let Some(old) = phone.replace(stream) {
                    hang_up(&old);
                }
                aligner = Aligner::default();
                state.lock().unwrap().status = Status::Connected(name);
            }
            read = async { phone.as_mut().unwrap().read(&mut buf).await }, if phone.is_some() => {
                match read {
                    Ok(n) if n > 0 => {
                        let pcm = aligner.push(&buf[..n]);
                        mic.write(&pcm);
                        state.lock().unwrap().level = Some((level(&pcm), Instant::now()));
                    }
                    _ => {
                        phone = None;
                        let mut s = state.lock().unwrap();
                        s.status = Status::Waiting;
                        s.level = None;
                    }
                }
            }
        }
    }
}
