use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceType {
    Bluetooth,
    Wifi,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceStatus {
    pub id: String,
    pub name: String,
    pub battery_level: Option<u8>, // None = 未读取到
    pub device_type: DeviceType,
    pub online: bool,
    #[serde(default)]
    pub is_charging: bool, // 是否正在充电（仅系统电池有效）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>, // 读取失败时的错误信息
}

#[async_trait::async_trait]
pub trait DeviceAdapter: Send + Sync {
    /// 获取已连接设备及其电量
    async fn get_connected_devices(&self) -> anyhow::Result<Vec<DeviceStatus>>;
}
