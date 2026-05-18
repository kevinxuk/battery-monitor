use crate::adapters::{
    ble::BleAdapter, system_battery::SystemBatteryAdapter, wifi_device::WifiDeviceAdapter,
    DeviceAdapter, DeviceStatus,
};
use crate::config::AppConfig;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::sync::RwLock;

pub struct Monitor {
    pub adapters: Vec<Arc<dyn DeviceAdapter>>,
    pub latest: Arc<RwLock<Vec<DeviceStatus>>>,
}

impl Monitor {
    pub fn new(config: &AppConfig) -> Self {
        let mut adapters: Vec<Arc<dyn DeviceAdapter>> = Vec::new();

        // 系统电池适配器（笔记本电脑电池）
        adapters.push(Arc::new(SystemBatteryAdapter::new()));

        // BLE 蓝牙适配器
        adapters.push(Arc::new(BleAdapter::new()));

        // WiFi 适配器按配置启用
        for wifi_cfg in &config.wifi_devices {
            if wifi_cfg.enabled {
                adapters.push(Arc::new(WifiDeviceAdapter::new(wifi_cfg.clone())));
            }
        }

        Self {
            adapters,
            latest: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// 启动轮询任务
    pub fn start(self: Arc<Self>, app_handle: AppHandle, config: Arc<RwLock<AppConfig>>) {
        tauri::async_runtime::spawn(async move {
            // 等待窗口就绪
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
            loop {
                let handle = app_handle.clone();
                let cfg = config.read().await;
                let interval = std::time::Duration::from_secs(cfg.poll_interval_secs);
                drop(cfg);
                self.refresh_once(&handle).await;
                tokio::time::sleep(interval).await;
            }
        });
    }

    /// 刷新一次，收集所有适配器的结果并广播
    pub async fn refresh_once(&self, app_handle: &AppHandle) {
        tracing::info!("refresh_once start, adapters={}", self.adapters.len());

        let mut handles = Vec::new();
        for (i, adapter) in self.adapters.iter().enumerate() {
            let ad = adapter.clone();
            handles.push(tauri::async_runtime::spawn(async move {
                tracing::info!("calling adapter #{}", i);
                let r = ad.get_connected_devices().await;
                (i, r)
            }));
        }

        let mut collected: Vec<DeviceStatus> = Vec::new();
        for h in handles {
            match h.await {
                Ok((i, Ok(devices))) => {
                    tracing::info!("adapter #{} returned {} devices", i, devices.len());
                    collected.extend(devices);
                }
                Ok((i, Err(e))) => {
                    tracing::warn!("adapter #{} failed: {}", i, e);
                }
                Err(e) => {
                    tracing::warn!("adapter join error: {}", e);
                }
            }
        }

        tracing::info!("total collected devices: {}", collected.len());
        for d in &collected {
            tracing::info!(
                "  device: name={} level={:?} online={}",
                d.name,
                d.battery_level,
                d.online
            );
        }

        {
            let mut guard = self.latest.write().await;
            *guard = collected.clone();
        }

        match app_handle.emit("battery-update", &collected) {
            Ok(_) => tracing::info!("emitted battery-update with {} devices", collected.len()),
            Err(e) => tracing::warn!("emit battery-update failed: {}", e),
        }

        // 更新系统托盘提示文字
        if let Some(tray) = app_handle.tray_by_id("main-tray") {
            let online: Vec<&DeviceStatus> = collected.iter().filter(|d| d.online && d.battery_level.is_some()).collect();
            if !online.is_empty() {
                let min_level = online.iter().map(|d| d.battery_level.unwrap()).min().unwrap_or(0);
                let total = online.len();
                let _ = tray.set_tooltip(Some(format!("🔋 {}% | {}台在线", min_level, total)));
            } else {
                let _ = tray.set_tooltip(Some("电量监控 - 暂无设备"));
            }
        }
    }
}
