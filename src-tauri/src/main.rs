#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod config;
mod helper;
mod logger;
mod prober;
mod resolver;
mod scheduler;
mod state;

use parking_lot::RwLock;
use state::{AppState, SharedState};
use std::sync::Arc;
use tauri::Manager;
use tauri_plugin_autostart::MacosLauncher;
use tokio::sync::Mutex;

fn apply_autostart_on_boot(app: &tauri::App, enabled: bool) {
    use tauri_plugin_autostart::ManagerExt;

    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        match manager.is_enabled() {
            Ok(true) => manager.disable(),
            _ => Ok(()),
        }
    };
    if let Err(error) = result {
        tracing::warn!("应用开机启动设置失败: {error}");
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = config::data_dir();
            let loaded = config::load(&data_dir);
            let log_guard = logger::init(&data_dir);
            for warning in loaded.warnings {
                tracing::warn!("{warning}");
            }
            apply_autostart_on_boot(app, loaded.config.ui.autostart);

            let shared = SharedState {
                config: Arc::new(RwLock::new(loaded.config)),
                last_report: Arc::new(RwLock::new(None)),
                cache: prober::Cache::default(),
                data_dir,
            };
            app.manage(AppState {
                shared,
                running: Arc::new(Mutex::new(None)),
                _log_guard: Some(log_guard),
            });

            if let Some(window) = app.get_webview_window("main") {
                window.show()?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_config,
            commands::start_update,
            commands::cancel_update,
            commands::preview_block,
            commands::probe_domains,
            commands::apply_schedule,
            commands::restore_backup,
            commands::list_backups,
            commands::open_path,
            commands::get_diagnostics,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start f2github");
}
