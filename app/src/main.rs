// No console window next to the app on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bt;
mod level;
mod mic;
mod protocol;
#[cfg(any(windows, test))]
mod queue;
mod state;
mod ui;

use eframe::egui;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A second copy would fight over the microphone.
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let lock = std::fs::File::create(dir.join("mobilemic.lock"))?;
    lock.try_lock()
        .map_err(|_| "MobileMic is already running")?;

    let state = state::Shared::default();
    let server = bt::start(state.clone())?;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([360.0, 170.0])
            .with_app_id("mobilemic"),
        ..Default::default()
    };
    eframe::run_native(
        "MobileMic",
        options,
        Box::new(|cc| {
            #[cfg(target_os = "linux")]
            server.close_on_signal(&cc.egui_ctx);
            #[cfg(not(target_os = "linux"))]
            let _ = (cc, &server);
            Ok(Box::new(ui::Window { state }))
        }),
    )?;
    Ok(())
}
