use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// 设备统计信息（由后端计算，不下沉到配置文件）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceStats {
    /// 最近N次电量的平均值
    pub avg_level: Option<f64>,
    /// 最大电量
    pub max_level: Option<u32>,
    /// 最小电量
    pub min_level: Option<u32>,
    /// 最近10次的变化趋势: 1=上升, -1=下降, 0=平稳
    pub trend_direction: i8,
    /// 放电速率（百分比/小时）, 正数=放电, 负数=充电
    pub drain_rate_per_hour: Option<f64>,
    /// 健康度 0-100（基于充放电次数估算）
    pub health_score: Option<u32>,
    /// 历史数据条数
    pub history_count: usize,
    /// 是否正在充电
    pub is_charging: bool,
}

impl Default for DeviceStats {
    fn default() -> Self {
        Self {
            avg_level: None,
            max_level: None,
            min_level: None,
            trend_direction: 0,
            drain_rate_per_hour: None,
            health_score: None,
            history_count: 0,
            is_charging: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub poll_interval_secs: u64,
    pub wifi_devices: Vec<WifiDeviceConfig>,
    #[serde(default)]
    pub display: DisplayConfig,
    #[serde(default)]
    pub notification: NotificationConfig,
    #[serde(default)]
    pub device_name_overrides: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_x: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_y: Option<i32>,
    /// 上次关闭时的窗口宽度
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_width: Option<f64>,
    /// 上次关闭时的窗口高度
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_height: Option<f64>,
    /// 每台设备的电池历史记录，最多保留 100 条/设备
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub battery_history: HashMap<String, Vec<BatteryHistoryEntry>>,
    /// 启动时自动最小化到托盘
    #[serde(default)]
    pub start_minimized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayConfig {
    pub display_style: String,
    pub card_mode_width: u32,
    pub card_mode_height: u32,
    pub table_mode_width: u32,
    pub table_mode_height: u32,
    pub emoji_size: u32,
    pub name_size: u32,
    pub percentage_size: u32,
    pub card_gap: u32,
    pub card_padding_x: u32,
    pub card_padding_y: u32,
    pub card_radius: u32,
    pub grid_gap_row: u32,
    pub grid_gap_col: u32,
    pub loading_size: u32,
    pub theme: ThemeConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeConfig {
    pub bg_color: String,
    pub fg_color: String,
    pub accent_color: String,
    pub low_battery_color: String,
    pub mid_battery_color: String,
    pub ok_battery_color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationConfig {
    pub low_battery_threshold: u32,
    pub critical_battery_threshold: u32,
    pub enable_sound: bool,
    pub enable_notification: bool,
    /// 充电完成提醒阈值（达到此百分比时通知）
    #[serde(default = "default_charging_complete_threshold")]
    pub charging_complete_threshold: u32,
}

fn default_charging_complete_threshold() -> u32 { 80 }

/// 电池历史记录中的单条数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryHistoryEntry {
    pub level: u32,
    pub time: u64, // unix epoch ms
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiDeviceConfig {
    pub enabled: bool,
    pub display_name: String,
    pub base_url: String,
    pub password: String,
    pub timeout_secs: u64,
    pub login: WifiLoginConfig,
    pub data: WifiDataConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiLoginConfig {
    pub url: String,
    pub method: String,
    pub content_type: String,
    pub body: String,
    pub success_check: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiDataConfig {
    pub url: String,
    pub method: String,
    pub content_type: String,
    pub body: String,
    pub cookie: String,
    pub referer: String,
    pub json_path: String,
}

impl Default for WifiLoginConfig {
    fn default() -> Self {
        Self {
            url: "/php/login.php".to_string(),
            method: "POST".to_string(),
            content_type: "application/x-www-form-urlencoded;charset=utf-8".to_string(),
            body: "username=admin&password={password}".to_string(),
            success_check: "loginSUCCESS".to_string(),
        }
    }
}

impl Default for WifiDataConfig {
    fn default() -> Self {
        Self {
            url: "/php/indexdata.php".to_string(),
            method: "POST".to_string(),
            content_type: "application/x-www-form-urlencoded;charset=utf-8".to_string(),
            body: "obtaindata=sysinfo".to_string(),
            cookie: "hasLogged=admin".to_string(),
            referer: "{base}/index.html".to_string(),
            json_path: "context.battery_power".to_string(),
        }
    }
}

impl Default for NotificationConfig {
    fn default() -> Self {
        Self {
            low_battery_threshold: 20,
            critical_battery_threshold: 10,
            enable_sound: true,
            enable_notification: true,
            charging_complete_threshold: 80,
        }
    }
}

impl Default for WifiDeviceConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            display_name: "移动WiFi".to_string(),
            base_url: "http://192.168.1.1".to_string(),
            password: String::new(),
            timeout_secs: 5,
            login: WifiLoginConfig::default(),
            data: WifiDataConfig::default(),
        }
    }
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            display_style: "card".to_string(),
            card_mode_width: 200,
            card_mode_height: 50,
            table_mode_width: 50,
            table_mode_height: 200,
            emoji_size: 22,
            name_size: 10,
            percentage_size: 11,
            card_gap: 2,
            card_padding_x: 6,
            card_padding_y: 4,
            card_radius: 8,
            grid_gap_row: 4,
            grid_gap_col: 10,
            loading_size: 12,
            theme: ThemeConfig::default(),
        }
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            bg_color: "#1e2028".to_string(),
            fg_color: "#eaeaea".to_string(),
            accent_color: "#64b5f6".to_string(),
            low_battery_color: "#ff5252".to_string(),
            mid_battery_color: "#ffb74d".to_string(),
            ok_battery_color: "#66bb6a".to_string(),
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            poll_interval_secs: 30,
            wifi_devices: vec![WifiDeviceConfig::default()],
            display: DisplayConfig::default(),
            notification: NotificationConfig::default(),
            device_name_overrides: HashMap::new(),
            battery_history: HashMap::new(),
            start_minimized: false,
            window_x: None,
            window_y: None,
            window_width: None,
            window_height: None,
        }
    }
}

impl AppConfig {
    /// 配置文件路径（exe 同级目录）
    pub fn config_path() -> PathBuf {
        let mut path = std::env::current_exe()
            .unwrap_or_else(|_| PathBuf::from("."))
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .to_path_buf();
        path.push("config.json");
        path
    }

    /// 从文件加载，不存在则创建默认并保存
    pub fn load() -> Self {
        let path = Self::config_path();
        if path.exists() {
            match std::fs::read_to_string(&path) {
                Ok(content) => match serde_json::from_str(&content) {
                    Ok(config) => return config,
                    Err(e) => tracing::warn!("Failed to parse config.json: {}. Using defaults.", e),
                },
                Err(e) => tracing::warn!("Failed to read config.json: {}. Using defaults.", e),
            }
        }
        let config = Self::default();
        let _ = config.save();
        config
    }

    /// 保存到文件
    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        let content = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, content).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_is_valid_json() {
        let config = AppConfig::default();
        let json = serde_json::to_string_pretty(&config).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.poll_interval_secs, 30);
        assert_eq!(parsed.wifi_devices.len(), 1);
        assert!(parsed.wifi_devices[0].enabled);
        assert_eq!(parsed.wifi_devices[0].login.url, "/php/login.php");
        assert_eq!(parsed.wifi_devices[0].data.json_path, "context.battery_power");
    }

    #[test]
    fn test_config_roundtrip() {
        let mut config = AppConfig::default();
        config.poll_interval_secs = 60;
        config.wifi_devices[0].base_url = "http://10.0.0.1".to_string();
        config.wifi_devices[0].password = "test123".to_string();
        config.wifi_devices[0].data.json_path = "battery".to_string();

        let json = serde_json::to_string_pretty(&config).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(parsed.poll_interval_secs, 60);
        assert_eq!(parsed.wifi_devices[0].base_url, "http://10.0.0.1");
        assert_eq!(parsed.wifi_devices[0].password, "test123");
        assert_eq!(parsed.wifi_devices[0].data.json_path, "battery");
    }

    #[test]
    fn test_display_config_defaults() {
        let config = AppConfig::default();
        assert_eq!(config.display.display_style, "card");
        assert_eq!(config.display.card_mode_width, 200);
        assert_eq!(config.display.card_mode_height, 50);
        assert_eq!(config.display.table_mode_width, 50);
        assert_eq!(config.display.table_mode_height, 200);
        assert_eq!(config.display.emoji_size, 22);
        assert_eq!(config.display.name_size, 10);
        assert_eq!(config.display.percentage_size, 11);
        assert_eq!(config.display.card_gap, 2);
    }

    #[test]
    fn test_display_config_roundtrip() {
        let mut config = AppConfig::default();
        config.display.emoji_size = 30;
        config.display.name_size = 14;
        config.display.percentage_size = 16;
        let json = serde_json::to_string_pretty(&config).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.display.emoji_size, 30);
        assert_eq!(parsed.display.name_size, 14);
        assert_eq!(parsed.display.percentage_size, 16);
    }

    #[test]
    fn test_display_config_missing_in_json_uses_default() {
        // old config without display field should deserialize with defaults
        let json = r#"{"poll_interval_secs": 30, "wifi_devices": []}"#;
        let config: AppConfig = serde_json::from_str(json).unwrap();
        assert_eq!(config.display.emoji_size, 22);
        assert_eq!(config.display.name_size, 10);
    }

    #[test]
    fn test_multiple_wifi_devices() {
        let mut config = AppConfig::default();
        let second = WifiDeviceConfig {
            enabled: true,
            display_name: " upstairs ".to_string(),
            base_url: "http://192.168.2.1".to_string(),
            password: "pass2".to_string(),
            ..WifiDeviceConfig::default()
        };
        config.wifi_devices.push(second);

        let json = serde_json::to_string_pretty(&config).unwrap();
        let parsed: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.wifi_devices.len(), 2);
    }
}
