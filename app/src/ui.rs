use crate::app::Shared;
use crate::mic::VirtualMic;
use eframe::egui;
use pmb::host::Host;
use pmb::prefs::Prefs;
use pmb::ui;
use std::sync::atomic::Ordering;
use std::time::Duration;

pub struct Window {
    host: Host,
    app: Shared,
    prefs: Prefs,
    mic: Option<VirtualMic>,
    address: Option<String>,
    volume: u32,
    on_top: bool,
    make_default: bool,
}

impl Window {
    pub fn new(
        ctx: &egui::Context,
        host: Host,
        app: Shared,
        prefs: Prefs,
        mic: Option<VirtualMic>,
    ) -> Self {
        ui::apply(ctx);
        let on_top = prefs.get("on_top", false);
        let make_default = prefs.get("default_mic", false);
        let mut window = Self {
            volume: app.volume.load(Ordering::Relaxed),
            address: pmb::discovery::local_address(),
            host,
            app,
            prefs,
            mic,
            on_top,
            make_default,
        };
        window.apply_on_top(ctx);
        if make_default {
            window.apply_default();
        }
        window
    }

    fn apply_on_top(&self, ctx: &egui::Context) {
        let level = if self.on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
    }

    fn apply_default(&mut self) {
        if let Some(mic) = &mut self.mic
            && let Err(e) = mic.set_default(self.make_default)
        {
            *self.app.audio_error.lock().unwrap() = Some(format!("Default microphone: {e}"));
        }
    }

    fn connection(&mut self, ui: &mut egui::Ui) {
        let level = self
            .app
            .level
            .lock()
            .unwrap()
            .filter(|(_, at)| at.elapsed() < Duration::from_millis(200))
            .map_or(0.0, |(l, _)| l);
        let muted = self.app.muted.load(Ordering::Relaxed);
        let status = self.host.status();
        let (state, color) = match (&status.request, &status.session) {
            (Some(_), _) => ("Phone is asking", ui::WARN),
            (_, Some(_)) if muted => ("Muted", ui::BAD),
            (_, Some(_)) => ("Live", ui::GOOD),
            _ => ("Waiting", ui::ACCENT),
        };
        ui::header(ui, "MobileMic", state, color);

        if let Some(request) = &status.request {
            ui::card(ui, |ui| {
                ui::title(ui, &format!("{} wants to be your microphone", request.name));
                ui::code(ui, &request.code);
                ui.horizontal(|ui| {
                    if ui::primary(ui, "Accept") {
                        request.answer(true);
                    }
                    if ui.button("Deny").clicked() {
                        request.answer(false);
                    }
                });
            });
        }

        if status.session.is_some() || status.request.is_none() {
            ui::card(ui, |ui| match &status.session {
                Some(session) => {
                    ui::title(ui, &session.name);
                    ui::hint(
                        ui,
                        format!(
                            "{}  ·  {}",
                            session.transport.label(),
                            ui::duration(session.since.elapsed().as_secs())
                        ),
                    );
                    ui::meter(ui, level);
                    ui.horizontal(|ui| {
                        if ui::primary(ui, if muted { "Unmute" } else { "Mute" }) {
                            session.control("mute", u8::from(!muted));
                        }
                        if ui::danger(ui, "Disconnect") {
                            session.disconnect();
                        }
                    });
                }
                None => {
                    ui::title(ui, "Waiting for your phone");
                    ui::hint(ui, "Open MobileMic on it and tap Connect.");
                    if let Some(address) = &self.address {
                        ui::hint(ui, format!("Over Wi-Fi this PC is {address}"));
                    }
                }
            });
        }

        if status.session.is_none() && status.request.is_none() {
            ui::phones(ui, &self.host);
        }

        let audio_error = self.app.audio_error.lock().unwrap().clone();
        for error in [&status.error, &audio_error].into_iter().flatten() {
            ui::error(ui, error);
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui::card(ui, |ui| {
            ui::title(ui, "Settings");
            let slider = egui::Slider::new(&mut self.volume, 0..=300)
                .suffix(" %")
                .text("Volume");
            if ui.add(slider).changed() {
                self.app.volume.store(self.volume, Ordering::Relaxed);
                self.prefs.set("volume", self.volume);
            }
            if cfg!(target_os = "linux")
                && ui
                    .checkbox(&mut self.make_default, "Use as the default microphone")
                    .changed()
            {
                self.prefs.set("default_mic", self.make_default);
                self.apply_default();
            }
            if ui
                .checkbox(&mut self.on_top, "Keep this window on top")
                .changed()
            {
                self.prefs.set("on_top", self.on_top);
                self.apply_on_top(ui.ctx());
            }
            ui::hint(ui, crate::mic::HINT);
        });
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui::page(ui, |ui| {
            self.connection(ui);
            self.settings(ui);
        });
        ui.ctx().request_repaint_after(Duration::from_millis(50));
        ui::screenshot_hook(ui.ctx());
    }

    /// Removes the microphone; the session thread only holds a write handle.
    fn on_exit(&mut self) {
        self.mic = None;
    }
}
