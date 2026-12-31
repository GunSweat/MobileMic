use crate::state::{Shared, Status};
use eframe::egui;
use std::time::Duration;

pub struct Window {
    pub state: Shared,
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let (status, level) = {
            let state = self.state.lock().unwrap();
            let level = state
                .level
                .filter(|(_, at)| at.elapsed() < Duration::from_millis(200))
                .map_or(0.0, |(l, _)| l);
            (state.status.clone(), level)
        };
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("MobileMic");
            match status {
                Status::Waiting => ui.label("Waiting for your phone. Open MobileMic on it."),
                Status::Connected(name) => ui.label(format!("Connected: {name}")),
                Status::Error(message) => ui.colored_label(egui::Color32::RED, message),
            };
            ui.add_space(8.0);
            ui.add(egui::ProgressBar::new(level.sqrt()));
            ui.add_space(8.0);
            ui.small(crate::mic::HINT);
        });
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }
}
