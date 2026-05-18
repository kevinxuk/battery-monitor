mod adapters;
mod commands;
mod config;
mod monitor;

use std::sync::Arc;
use tauri::{
    Emitter, LogicalPosition, Manager,
    menu::{MenuBuilder, MenuItemBuilder},
    tray::TrayIconBuilder,
};
use tokio::sync::RwLock;

use crate::config::AppConfig;
use crate::monitor::Monitor;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 初始化日志 - 输出到文件
    let log_file = std::env::temp_dir().join("battery-monitor.log");
    if let Ok(f) = std::fs::File::create(&log_file) {
        let _ = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .with_writer(std::sync::Mutex::new(f))
            .with_ansi(false)
            .try_init();
    }
    tracing::info!("battery-monitor starting, log at {:?}", log_file);

    // 从文件加载配置，不存在则自动创建默认配置
    let config = AppConfig::load();
    let config_arc = Arc::new(RwLock::new(config.clone()));

    tracing::info!("config loaded, poll_interval={}s, wifi_devices={}",
        config.poll_interval_secs, config.wifi_devices.len());

    let monitor = Arc::new(Monitor::new(&config));

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(monitor.clone())
        .manage(config_arc.clone())
        .setup(move |app| {
            let handle = app.handle().clone();

            // 创建系统托盘菜单 — 精简版
            let refresh = MenuItemBuilder::with_id("refresh", "🔄 刷新数据").build(app)?;
            let show_all = MenuItemBuilder::with_id("show-all", "📌 全部显示").build(app)?;

            let always_on_top = MenuItemBuilder::with_id("always-on-top", "🔝 置顶").build(app)?;
            let opacity = MenuItemBuilder::with_id("opacity", "🎨 透明度切换").build(app)?;

            let start_minimized_item = Arc::new(MenuItemBuilder::with_id("start-minimized", "🔇 启动最小化").build(app)?);
            let smi_menu = start_minimized_item.clone();
            let smi_startup = start_minimized_item.clone();
            let show_hide = Arc::new(MenuItemBuilder::with_id("toggle", "🪟 隐藏窗口").build(app)?);
            let quit = MenuItemBuilder::with_id("quit", "🚪 退出").build(app)?;

            let menu = MenuBuilder::new(app)
                .item(&refresh)
                .item(&show_all)
                .separator()
                .item(&always_on_top)
                .item(&opacity)
                .separator()
                .item(start_minimized_item.as_ref())
                .separator()
                .item(show_hide.as_ref())
                .item(&quit)
                .build()?;

            let sh_menu = show_hide.clone();
            let sh_tray = show_hide.clone();
            let sh_close_close = show_hide.clone(); // 给 on_window_event 闭包用
            let sh_close_startup = show_hide.clone(); // 给启动时最小化用

            // 监听窗口事件，自动更新菜单文字
            if let Some(window) = app.get_webview_window("main") {
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = &event {
                        let _ = sh_close_close.set_text("🪟 显示窗口");
                        // 隐藏而不是关闭，保持后台运行
                        api.prevent_close();
                    }
                });
            }

            let _tray = TrayIconBuilder::with_id("main-tray")
                .tooltip("电量监控")
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .on_menu_event(move |app, event| {
                    match event.id.as_ref() {
                        // 这些操作发送事件到前端处理
                        "refresh" | "show-all" | "always-on-top" | "opacity" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.emit("tray-action", event.id.as_ref());
                            }
                        }
                        // 启动最小化切换 - Rust 侧直接处理
                        "start-minimized" => {
                            if let Some(cfg_arc) = app.try_state::<Arc<RwLock<AppConfig>>>() {
                                let mut cfg = cfg_arc.blocking_write();
                                cfg.start_minimized = !cfg.start_minimized;
                                let label = if cfg.start_minimized { "🔇 启动最小化 ✓" } else { "🔇 启动最小化" };
                                let _ = smi_menu.set_text(label);
                                let _ = cfg.save();
                            }
                        }
                        // 窗口显隐 - Rust 侧直接处理
                        "toggle" => {
                            if let Some(window) = app.get_webview_window("main") {
                                if window.is_visible().unwrap_or(false) {
                                    let _ = window.hide();
                                    let _ = sh_menu.set_text("🪟 显示窗口");
                                } else {
                                    let _ = window.show();
                                    let _ = window.set_focus();
                                    let _ = sh_menu.set_text("🪟 隐藏窗口");
                                }
                            }
                        }
                        // 退出
                        "quit" => {
                            app.exit(0);
                        }
                        _ => {}
                    }
                })
                .on_tray_icon_event(move |tray, event| {
                    if let tauri::tray::TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        button_state: tauri::tray::MouseButtonState::Up,
                        ..
                    } = event {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            if window.is_visible().unwrap_or(false) {
                                let _ = window.hide();
                                let _ = sh_tray.set_text("🪟 显示窗口");
                            } else {
                                let _ = window.show();
                                let _ = window.set_focus();
                                let _ = sh_tray.set_text("🪟 隐藏窗口");
                            }
                        }
                    }
                })
                .build(app)?;

            // 启动监控（需在托盘之后，以便托盘可被引用）
            monitor.clone().start(handle, config_arc.clone());

            // 恢复窗口位置和尺寸
            if let Some(window) = app.get_webview_window("main") {
                if let (Some(x), Some(y)) = (config.window_x, config.window_y) {
                    let _ = window.set_position(LogicalPosition { x: x as f64, y: y as f64 });
                }
                if let (Some(w), Some(h)) = (config.window_width, config.window_height) {
                    let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize {
                        width: w.max(100.0),
                        height: h.max(30.0),
                    }));
                }
            }

            // 启动时自动最小化到托盘
            if config.start_minimized {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                    let _ = sh_close_startup.set_text("🪟 显示窗口");
                    let _ = smi_startup.set_text("🔇 启动最小化 ✓");
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_devices,
            commands::refresh_now,
            commands::toggle_always_on_top,
            commands::resize_window,
            commands::quit_app,
            commands::get_config,
            commands::save_config,
            commands::save_device_name,
            commands::save_battery_history,
            commands::save_window_position,
            commands::get_battery_stats,
            commands::export_battery_csv,
            commands::generate_health_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}