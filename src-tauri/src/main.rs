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
use tauri::{
    menu::{Menu, MenuId, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, Manager,
};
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
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let data_dir = config::data_dir();
            let loaded = config::load(&data_dir);
            let log_guard = logger::init(&data_dir);
            for warning in loaded.warnings {
                tracing::warn!("{warning}");
            }
            apply_autostart_on_boot(app, loaded.config.ui.autostart);

            let start_minimized = loaded.config.ui.start_minimized;
            let shared = SharedState {
                config: Arc::new(RwLock::new(loaded.config)),
                last_report: Arc::new(RwLock::new(None)),
                cache: prober::Cache::default(),
                data_dir,
            };

            let show_id = MenuId::from("tray.show");
            let update_id = MenuId::from("tray.update");
            let quit_id = MenuId::from("tray.quit");
            let show_item = MenuItem::with_id(
                app,
                show_id.clone(),
                "显示 / 隐藏主窗口",
                true,
                None::<&str>,
            )?;
            let update_item =
                MenuItem::with_id(app, update_id.clone(), "立即更新", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, quit_id.clone(), "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &update_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .show_menu_on_left_click(false)
                .tooltip("f2github — 点击显示，右键菜单")
                .on_menu_event(move |app, event| match event.id() {
                    id if id == &show_id => {
                        if let Some(window) = app.get_webview_window("main") {
                            if window.is_visible().unwrap_or(false) {
                                let _ = window.hide();
                            } else {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                    id if id == &update_id => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                        let _ = app.emit("tray://update", ());
                    }
                    id if id == &quit_id => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                });
            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let tray = tray_builder.build(app)?;

            let config_for_window = shared.config.clone();
            app.manage(AppState {
                shared,
                running: Arc::new(Mutex::new(None)),
                cancel_requested: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                _log_guard: Some(log_guard),
                _tray: Some(tray),
            });

            if let Some(window) = app.get_webview_window("main") {
                let window_for_event = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        if config_for_window.read().ui.close_to_tray {
                            api.prevent_close();
                            let _ = window_for_event.hide();
                        }
                    }
                });

                if start_minimized {
                    window.hide()?;
                } else {
                    window.show()?;
                }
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
