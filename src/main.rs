#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use deskdo::ui::icon::app_icon_data;
use deskdo::ui::DeskDoApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    deskdo::platform::init_high_dpi();
    let args: Vec<String> = std::env::args().collect();
    let start_minimized = args.iter().any(|a| a == "--minimized");
    let mut data_dir_override: Option<std::path::PathBuf> = None;
    let mut idx = 1;
    while idx < args.len() {
        if args[idx] == "--data-dir" {
            if let Some(next) = args.get(idx + 1) {
                data_dir_override = Some(std::path::PathBuf::from(next));
                idx += 2;
                continue;
            }
        } else if let Some(val) = args[idx].strip_prefix("--data-dir=") {
            if !val.trim().is_empty() {
                data_dir_override = Some(std::path::PathBuf::from(val.trim()));
            }
        }
        idx += 1;
    }

    let resolved_data_dir =
        deskdo::storage::LocalStore::resolve_data_dir(data_dir_override.as_deref());
    let log_path = deskdo::logging::init_logging(&resolved_data_dir);
    tracing::info!(
        "DeskDo v{} starting (start_minimized={}, data_dir={}, log={})",
        env!("CARGO_PKG_VERSION"),
        start_minimized,
        resolved_data_dir.display(),
        log_path.display()
    );

    if !deskdo::platform::acquire_single_instance_or_activate() {
        tracing::info!("Another DeskDo instance is already running; activated existing window and exiting.");
        return Ok(());
    }

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(deskdo::platform::MAIN_WINDOW_TITLE)
            .with_icon(app_icon_data())
            .with_decorations(false)
            .with_resizable(true)
            .with_inner_size([1140.0, 740.0])
            .with_min_inner_size([840.0, 540.0])
            .with_visible(!start_minimized)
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
        Box::new(move |cc| {
            Ok(Box::new(DeskDoApp::new(
                cc,
                start_minimized,
                data_dir_override,
            )))
        }),
    )
}
