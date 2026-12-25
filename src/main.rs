#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use deskdo::ui::icon::app_icon_data;
use deskdo::ui::DeskDoApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("deskdo=info")),
        )
        .init();

    let start_minimized = std::env::args().any(|a| a == "--minimized");

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DeskDo — Google Calendar & Tasks")
            .with_icon(app_icon_data())
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([820.0, 520.0])
            .with_transparent(false),
        // Zero MSAA / depth / stencil buffers: egui already feather-antialiases in 2D,
        // slashing GPU/driver RAM across viewports.
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        ..Default::default()
    };

    eframe::run_native(
        "DeskDo",
        native_options,
        Box::new(move |cc| Ok(Box::new(DeskDoApp::new(cc, start_minimized)))),
    )
}
