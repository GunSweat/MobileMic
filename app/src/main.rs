// No console window next to the app on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod audio;
mod mic;
#[cfg(any(windows, test))]
mod queue;
mod session;
mod ui;

use eframe::egui;
use pmb::host::{Config, Host};
use pmb::prefs::Prefs;
use std::sync::atomic::Ordering;

const CONFIG: Config = Config {
    app: "mic",
    service: "MobileMic",
    port: 47601,
    bluetooth: Some(0x7f3a9c2e_5b1d_4e8a_9f60_2c4d8b1a6e35),
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A second copy would fight over the microphone.
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let lock = std::fs::File::create(dir.join("mobilemic.lock"))?;
    lock.try_lock()
        .map_err(|_| "MobileMic is already running")?;

    let prefs = Prefs::load("mobilemic");
    let shared = app::Shared::default();
    shared
        .volume
        .store(prefs.get("volume", 100), Ordering::Relaxed);

    // Debug builds can leave Bluetooth to a MobileMic that is already running.
    let mut config = CONFIG;
    if cfg!(debug_assertions) && std::env::var_os("MOBILEMIC_NO_BLUETOOTH").is_some() {
        config.bluetooth = None;
    }

    // Without a microphone the window stays open to say why.
    let mic = match mic::VirtualMic::create(&shared) {
        Ok(mic) => Some(mic),
        Err(message) => {
            eprintln!("{message}");
            *shared.audio_error.lock().unwrap() = Some(message);
            None
        }
    };
    let host = match &mic {
        Some(mic) => {
            let (app, sink) = (shared.clone(), mic.sink());
            Some(Host::start(config, move |s| session::run(s, &app, &sink)))
        }
        None => None,
    };
    let host = host.unwrap_or_else(|| {
        let none = Config {
            port: 0,
            bluetooth: None,
            ..CONFIG
        };
        Host::start(none, |_| Ok(()))
    });

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([400.0, 470.0])
            .with_min_inner_size([340.0, 300.0])
            .with_app_id("mobilemic"),
        ..Default::default()
    };
    eframe::run_native(
        "MobileMic",
        options,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            host.on_change(move || ctx.request_repaint());
            #[cfg(target_os = "linux")]
            close_on_signal(cc.egui_ctx.clone());
            Ok(Box::new(ui::Window::new(
                &cc.egui_ctx,
                host,
                shared,
                prefs,
                mic,
            )))
        }),
    )?;
    Ok(())
}

/// Close the window on Ctrl-C or kill, so the microphone is removed.
#[cfg(target_os = "linux")]
fn close_on_signal(ctx: egui::Context) {
    use tokio::signal::unix::{SignalKind, signal};
    std::thread::spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        runtime.block_on(async {
            let (Ok(mut interrupt), Ok(mut terminate)) = (
                signal(SignalKind::interrupt()),
                signal(SignalKind::terminate()),
            ) else {
                return;
            };
            tokio::select! {
                _ = interrupt.recv() => {}
                _ = terminate.recv() => {}
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            ctx.request_repaint();
        });
    });
}
