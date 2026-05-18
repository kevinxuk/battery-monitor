use std::collections::HashMap;

use crate::adapters::DeviceStatus;
use crate::adapters::DeviceType;
use crate::config::{AppConfig, BatteryHistoryEntry, DeviceStats};
use crate::monitor::Monitor;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tokio::sync::RwLock;

/// 获取当前缓存的设备状态
#[tauri::command]
pub async fn get_devices(monitor: State<'_, Arc<Monitor>>) -> Result<Vec<DeviceStatus>, String> {
    let guard = monitor.latest.read().await;
    Ok(guard.clone())
}

/// 立即刷新
#[tauri::command]
pub async fn refresh_now(
    app_handle: AppHandle,
    monitor: State<'_, Arc<Monitor>>,
) -> Result<(), String> {
    monitor.refresh_once(&app_handle).await;
    Ok(())
}

/// 切换窗口置顶
#[tauri::command]
pub async fn toggle_always_on_top(
    app_handle: AppHandle,
    on_top: bool,
) -> Result<(), String> {
    if let Some(window) = app_handle.get_webview_window("main") {
        window
            .set_always_on_top(on_top)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// 退出应用
#[tauri::command]
pub fn quit_app(app_handle: AppHandle) {
    app_handle.exit(0);
}

/// 保存窗口位置和尺寸
#[tauri::command]
pub async fn save_window_position(
    x: i32,
    y: i32,
    width: f64,
    height: f64,
    config: State<'_, Arc<RwLock<AppConfig>>>,
) -> Result<(), String> {
    let mut guard = config.write().await;
    guard.window_x = Some(x);
    guard.window_y = Some(y);
    guard.window_width = Some(width);
    guard.window_height = Some(height);
    guard.save()?;
    Ok(())
}

/// 调整窗口大小（不改变位置）
/// width/height 使用逻辑像素（CSS 像素），Tauri 自动处理 DPI 缩放
/// 最小尺寸 100×30 防止窗口消失
#[tauri::command]
pub async fn resize_window(app_handle: AppHandle, width: f64, height: f64) -> Result<(), String> {
    let w = width.max(100.0);
    let h = height.max(30.0);
    if let Some(window) = app_handle.get_webview_window("main") {
        window
            .set_size(tauri::Size::Logical(tauri::LogicalSize { width: w, height: h }))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// 获取当前配置
#[tauri::command]
pub async fn get_config(
    config: State<'_, Arc<RwLock<AppConfig>>>,
) -> Result<AppConfig, String> {
    let guard = config.read().await;
    Ok(guard.clone())
}

/// 保存新配置
#[tauri::command]
pub async fn save_config(
    new_config: AppConfig,
    config: State<'_, Arc<RwLock<AppConfig>>>,
) -> Result<(), String> {
    new_config.save()?;
    {
        let mut guard = config.write().await;
        *guard = new_config;
    }
    tracing::info!("config saved and reloaded");
    Ok(())
}

/// 保存单个设备名称别名
#[tauri::command]
pub async fn save_device_name(
    device_id: String,
    name: String,
    config: State<'_, Arc<RwLock<AppConfig>>>,
) -> Result<(), String> {
    let mut guard = config.write().await;
    if name.trim().is_empty() {
        guard.device_name_overrides.remove(&device_id);
    } else {
        guard.device_name_overrides.insert(device_id, name.trim().to_string());
    }
    guard.save()?;
    tracing::info!("device name saved");
    Ok(())
}

/// 保存电池历史记录
#[tauri::command]
pub async fn save_battery_history(
    history: HashMap<String, Vec<BatteryHistoryEntry>>,
    config: State<'_, Arc<RwLock<AppConfig>>>,
) -> Result<(), String> {
    let mut guard = config.write().await;
    guard.battery_history = history;
    guard.save()?;
    tracing::info!("battery history saved ({} devices)", guard.battery_history.len());
    Ok(())
}

}

/// 获取所有设备的电池统计数据
#[tauri::command]
pub async fn get_battery_stats(
    config: State<'_, Arc<RwLock<AppConfig>>>,
    monitor: State<'_, Arc<Monitor>>,
) -> Result<HashMap<String, DeviceStats>, String> {
    let cfg = config.read().await;
    let devices = monitor.latest.read().await;

    let mut stats: HashMap<String, DeviceStats> = HashMap::new();

    for device in devices.iter() {
        let history = cfg.battery_history.get(&device.id).cloned().unwrap_or_default();
        let count = history.len();

        let s = if count >= 2 {
            let levels: Vec<u32> = history.iter().map(|h| h.level).collect();
            let avg = levels.iter().map(|&v| v as f64).sum::<f64>() / count as f64;
            let max = *levels.iter().max().unwrap_or(&0);
            let min = *levels.iter().min().unwrap_or(&0);

            // 趋势：比较最近5次和之前的5次
            let recent = if count >= 10 { &levels[count - 5..] } else { &levels[..] };
            let older = if count >= 10 { &levels[count - 10..count - 5] } else { &[] };
            let trend = if recent.is_empty() || older.is_empty() {
                0
            } else {
                let r_avg = recent.iter().map(|&v| v as f64).sum::<f64>() / recent.len() as f64;
                let o_avg = older.iter().map(|&v| v as f64).sum::<f64>() / older.len() as f64;
                if r_avg - o_avg > 1.0 { 1 } else if o_avg - r_avg > 1.0 { -1 } else { 0 }
            };

            // 放电速率：取最近两次有变化的记录
            let drain = if history.len() >= 2 && !device.is_charging {
                let newest = &history[count - 1];
                let oldest = &history[0];
                let dt_hours = (newest.time.saturating_sub(oldest.time)) as f64 / 3600000.0;
                if dt_hours > 0.01 {
                    let level_diff = oldest.level as f64 - newest.level as f64;
                    Some((level_diff / dt_hours * 100.0).round() / 100.0)
                } else {
                    None
                }
            } else {
                None
            };

            // 健康度估算：基于充放电次数（每次完整循环约损耗0.02%）
            let health = if count > 0 {
                let cycles = count as u32 / 2;
                let estimated = 100u32.saturating_sub(cycles);
                Some(estimated.min(100))
            } else {
                None
            };

            DeviceStats {
                avg_level: Some((avg * 100.0).round() / 100.0),
                max_level: Some(max),
                min_level: Some(min),
                trend_direction: trend,
                drain_rate_per_hour: drain,
                health_score: health,
                history_count: count,
                is_charging: device.is_charging,
            }
        } else {
            DeviceStats {
                history_count: count,
                is_charging: device.is_charging,
                ..Default::default()
            }
        };

        stats.insert(device.id.clone(), s);
    }

    Ok(stats)
}

/// 导出电池历史数据为CSV格式
#[tauri::command]
pub async fn export_battery_csv(
    config: State<'_, Arc<RwLock<AppConfig>>>,
) -> Result<String, String> {
    let cfg = config.read().await;
    let mut csv = String::from("设备ID,时间戳,电量(%)\n");

    let mut entries: Vec<(String, u64, u32)> = Vec::new();
    for (device_id, history) in &cfg.battery_history {
        for entry in history {
            entries.push((device_id.clone(), entry.time, entry.level));
        }
    }

    // 按时间戳排序
    entries.sort_by(|a, b| a.1.cmp(&b.1));

    for (device_id, time, level) in &entries {
        csv.push_str(&format!("{},{},{}\n", device_id, time, level));
    }

    tracing::info!("exported {} CSV rows", entries.len());
    Ok(csv)
}

/// 格式化设备类型为中文显示
fn format_device_type(dt: &DeviceType) -> &'static str {
    match dt {
        DeviceType::Bluetooth => "蓝牙",
        DeviceType::Wifi => "WiFi",
        DeviceType::System => "系统电池",
    }
}

/// 生成电池健康报告（JSON格式字符串）
#[tauri::command]
pub async fn generate_health_report(
    config: State<'_, Arc<RwLock<AppConfig>>>,
    monitor: State<'_, Arc<Monitor>>,
) -> Result<String, String> {
    let cfg = config.read().await;
    let devices = monitor.latest.read().await;
    let mut report = String::from("=== 电池健康报告 ===\n\n");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // 秒数转本地时间
    let secs = now % 86400;
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    let secs = secs % 60;
    // 粗略日期（从1970算起的天数）
    let days = now / 86400;
    let year = 1970 + (days as f64 / 365.25) as u64;
    let report_time = format!("{}-??-?? {:02}:{:02}:{:02}", year, hours, mins, secs);
    report.push_str(&format!("生成时间: {} (UTC)\n\n", report_time));

    for device in devices.iter() {
        let history = cfg.battery_history.get(&device.id).cloned().unwrap_or_default();
        let count = history.len();
        report.push_str(&format!("设备: {} ({})\n", device.name, device.id));
        report.push_str(&format!("  类型: {}\n", format_device_type(&device.device_type)));
        report.push_str(&format!("  当前电量: {:?}%\n", device.battery_level));
        report.push_str(&format!("  状态: {}\n", if device.is_charging { "充电中" } else { "放电中/闲置" }));
        report.push_str(&format!("  在线: {}\n", device.online));
        report.push_str(&format!("  历史记录数: {}\n", count));

        if count >= 2 {
            let levels: Vec<u32> = history.iter().map(|h| h.level).collect();
            let avg = levels.iter().map(|&v| v as f64).sum::<f64>() / count as f64;
            let max = *levels.iter().max().unwrap_or(&0);
            let min = *levels.iter().min().unwrap_or(&0);
            let cycles = count as u32 / 2;
            let health = 100u32.saturating_sub(cycles).min(100);

            report.push_str(&format!("  平均电量: {:.1}%\n", avg));
            report.push_str(&format!("  最高电量: {}%\n", max));
            report.push_str(&format!("  最低电量: {}%\n", min));
            report.push_str(&format!("  估算健康度: {}%\n", health));
            report.push_str(&format!("  估算充放电循环: ~{}\n", cycles));
        }
        report.push('\n');
    }

    Ok(report)
}
