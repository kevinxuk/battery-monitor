use super::traits::{DeviceAdapter, DeviceStatus, DeviceType};
use anyhow::Result;

/// 系统电池适配器：读取笔记本电脑自身的电池电量
#[cfg(windows)]
mod win {
    use windows::Win32::System::Power::GetSystemPowerStatus;

    /// 系统电源状态信息
    pub struct SystemBatteryInfo {
        pub battery_level: Option<u8>, // None = 无电池或未知
        pub is_charging: bool,
        pub ac_online: bool,
    }

    pub fn read_system_battery() -> SystemBatteryInfo {
        unsafe {
            // SYSTEM_POWER_STATUS 在 windows crate 中实现了 Default
            let mut status = std::mem::zeroed();
            if GetSystemPowerStatus(&mut status).is_ok() {
                let pct = status.BatteryLifePercent;
                let ac = status.ACLineStatus;
                let flag = status.BatteryFlag;

                SystemBatteryInfo {
                    battery_level: if pct <= 100 { Some(pct) } else { None },
                    is_charging: flag == 8,
                    ac_online: ac == 1,
                }
            } else {
                SystemBatteryInfo {
                    battery_level: None,
                    is_charging: false,
                    ac_online: false,
                }
            }
        }
    }
}

pub struct SystemBatteryAdapter;

impl SystemBatteryAdapter {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(windows)]
fn query_system_battery_sync() -> Result<Vec<DeviceStatus>> {
    let info = win::read_system_battery();
    tracing::info!(
        "System battery: level={:?} charging={} ac={}",
        info.battery_level,
        info.is_charging,
        info.ac_online,
    );

    let name = if info.is_charging {
        "🔌 系统电池".to_string()
    } else {
        "💻 系统电池".to_string()
    };

    Ok(vec![DeviceStatus {
        id: "system-battery".to_string(),
        name,
        battery_level: info.battery_level,
        device_type: DeviceType::System,
        online: true,
        is_charging: info.is_charging,
        error: None,
    }])
}

#[cfg(not(windows))]
fn query_system_battery_sync() -> Result<Vec<DeviceStatus>> {
    Err(anyhow::anyhow!("System battery only supported on Windows"))
}

#[async_trait::async_trait]
impl DeviceAdapter for SystemBatteryAdapter {
    async fn get_connected_devices(&self) -> Result<Vec<DeviceStatus>> {
        match tokio::task::spawn_blocking(query_system_battery_sync).await {
            Ok(Ok(devices)) => Ok(devices),
            Ok(Err(e)) => {
                tracing::warn!("System battery query error: {}", e);
                Ok(Vec::new())
            }
            Err(e) => {
                tracing::warn!("System battery task join error: {}", e);
                Ok(Vec::new())
            }
        }
    }
}
