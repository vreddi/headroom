// Prevents a console window from opening beside the app on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! The desktop shell. Adapts the application services to Tauri and holds no product logic.

mod commands;

use headroom_connectors::{GraphicsConnector, SystemConnector};
use headroom_runtime::{Monitor, SAMPLE_INTERVAL};
use headroom_storage::Store;
use tauri::{Emitter, Manager};

/// Emitted after each sample with an `Overview` payload.
const OVERVIEW_EVENT: &str = "overview";

fn set_drawing(window: &tauri::Window, is_drawing: bool) {
    for webview in window.webviews() {
        let result = if is_drawing {
            webview.show()
        } else {
            webview.hide()
        };
        if let Err(error) = result {
            tracing::warn!(%error, "could not pause or resume drawing");
        }
    }
}

fn main() {
    tracing_subscriber::fmt().with_target(false).init();

    let result = tauri::Builder::default()
        .setup(|app| {
            let directory = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&directory)?;
            let store = Store::open(&directory.join("history.sqlite3"));

            let handle = app.handle().clone();
            let monitor = Monitor::start(
                vec![
                    Box::new(SystemConnector::default()),
                    Box::new(GraphicsConnector::default()),
                ],
                store,
                SAMPLE_INTERVAL,
                move |overview| {
                    if let Err(error) = handle.emit(OVERVIEW_EVENT, overview) {
                        tracing::warn!(%error, "could not send an update to the window");
                    }
                },
            )?;
            app.manage(commands::MonitorState::new(monitor));
            Ok(())
        })
        .on_window_event(|window, event| {
            // The webview isn't told when its window is minimized, and would keep drawing.
            if matches!(event, tauri::WindowEvent::Resized(_)) {
                set_drawing(window, !window.is_minimized().unwrap_or(false));
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_overview,
            commands::get_history,
            commands::list_workload_profiles,
            commands::set_active_workloads,
        ])
        .build(tauri::generate_context!());

    match result {
        Ok(app) => app.run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                // Tauri exits the process without dropping managed state, so stop
                // explicitly to save the minute in progress.
                app.state::<commands::MonitorState>().stop();
            }
        }),
        Err(error) => {
            tracing::error!(%error, "Headroom could not start");
            std::process::exit(1);
        }
    }
}
