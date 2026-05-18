use super::traits::{DeviceAdapter, DeviceStatus, DeviceType};
use anyhow::Result;
use std::time::Duration;

#[cfg(windows)]
mod win {
    use anyhow::{anyhow, Result};
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
        SetupDiGetDevicePropertyW, DIGCF_PRESENT, HDEVINFO, SP_DEVINFO_DATA,
    };
    use windows::Win32::Devices::Properties::{
        DEVPKEY_Device_FriendlyName, DEVPROPKEY, DEVPROPTYPE, DEVPROP_TYPE_BYTE,
        DEVPROP_TYPE_STRING,
    };

    // 蓝牙类 GUID: {e0cbf06c-cd8b-4647-bb8a-263b43f0f974}
    const BLUETOOTH_CLASS_GUID: GUID = GUID {
        data1: 0xe0cbf06c,
        data2: 0xcd8b,
        data3: 0x4647,
        data4: [0xbb, 0x8a, 0x26, 0x3b, 0x43, 0xf0, 0xf9, 0x74],
    };

    // DEVPKEY_Bluetooth_Battery: {104EA319-6EE2-4701-BD47-8DDBF425BBE5} pid=2
    const DEVPKEY_BLUETOOTH_BATTERY: DEVPROPKEY = DEVPROPKEY {
        fmtid: GUID {
            data1: 0x104ea319,
            data2: 0x6ee2,
            data3: 0x4701,
            data4: [0xbd, 0x47, 0x8d, 0xdb, 0xf4, 0x25, 0xbb, 0xe5],
        },
        pid: 2,
    };

    pub struct BtDeviceInfo {
        pub name: String,
        pub battery: Option<u8>,
    }

    unsafe fn read_device_name(
        hdev: HDEVINFO,
        dev_info_data: &SP_DEVINFO_DATA,
        _index: u32,
    ) -> Option<String> {
        let mut name_buf = vec![0u16; 256];
        let name_bytes = std::slice::from_raw_parts_mut(
            name_buf.as_mut_ptr() as *mut u8,
            name_buf.len() * 2,
        );
        let mut name_prop_type = DEVPROPTYPE::default();
        let mut name_size: u32 = 0;
        if SetupDiGetDevicePropertyW(
            hdev,
            dev_info_data,
            &DEVPKEY_Device_FriendlyName,
            &mut name_prop_type,
            Some(name_bytes),
            Some(&mut name_size),
            0,
        )
        .is_ok()
            && name_prop_type == DEVPROP_TYPE_STRING
        {
            let char_count = (name_size as usize) / 2;
            let end = name_buf[..char_count]
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(char_count);
            if end > 0 {
                return Some(String::from_utf16_lossy(&name_buf[..end]));
            }
        }
        None
    }

    unsafe fn read_device_battery(
        hdev: HDEVINFO,
        dev_info_data: &SP_DEVINFO_DATA,
    ) -> Option<u8> {
        let mut prop_type = DEVPROPTYPE::default();
        let mut battery_buf = [0u8; 1];
        let mut required_size: u32 = 0;
        let r = SetupDiGetDevicePropertyW(
            hdev,
            dev_info_data,
            &DEVPKEY_BLUETOOTH_BATTERY,
            &mut prop_type,
            Some(&mut battery_buf),
            Some(&mut required_size),
            0,
        );
        if r.is_ok() && prop_type == DEVPROP_TYPE_BYTE {
            let val = battery_buf[0];
            if val > 0 && val <= 100 {
                return Some(val);
            }
        }
        None
    }

    pub fn enumerate_bluetooth_devices() -> Result<Vec<BtDeviceInfo>> {
        unsafe {
            let hdev: HDEVINFO = SetupDiGetClassDevsW(
                Some(&BLUETOOTH_CLASS_GUID),
                PCWSTR::null(),
                None,
                DIGCF_PRESENT,
            )
            .map_err(|e| anyhow!("SetupDiGetClassDevsW failed: {:?}", e))?;

            if hdev.is_invalid() {
                return Err(anyhow!("invalid HDEVINFO"));
            }

            let mut results = Vec::new();
            let mut index: u32 = 0;
            loop {
                let mut dev_info_data = SP_DEVINFO_DATA {
                    cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                    ..Default::default()
                };
                if SetupDiEnumDeviceInfo(hdev, index, &mut dev_info_data).is_err() {
                    break;
                }
                index += 1;

                let name = read_device_name(hdev, &dev_info_data, index)
                    .unwrap_or_else(|| format!("Bluetooth Device #{}", index));

                let battery = read_device_battery(hdev, &dev_info_data);

                results.push(BtDeviceInfo { name, battery });
            }

            let _ = SetupDiDestroyDeviceInfoList(hdev);
            Ok(results)
        }
    }
}

pub struct BleAdapter;

impl BleAdapter {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(windows)]
fn query_devices_sync() -> Result<Vec<DeviceStatus>> {
    let devs = win::enumerate_bluetooth_devices()?;
    tracing::info!("BLE native query returned {} devices", devs.len());

    let mut results: Vec<DeviceStatus> = devs
        .into_iter()
        // 只保留有电量的设备（有电量数据说明设备真实在线）
        // 已配对但不在线的蓝牙设备不会上报电量，通过此过滤
        .filter(|d| d.battery.is_some())
        .map(|d| DeviceStatus {
            id: format!("ble-{}", d.name),
            name: d.name.clone(),
            battery_level: d.battery,
            device_type: DeviceType::Bluetooth,
            online: true,
            is_charging: false,
            error: None,
        })
        .collect();

    results.sort_by(|a, b| a.name.cmp(&b.name));
    tracing::info!("BLE filtered result: {} devices with battery", results.len());
    Ok(results)
}

#[cfg(not(windows))]
fn query_devices_sync() -> Result<Vec<DeviceStatus>> {
    Err(anyhow::anyhow!("BLE adapter only implemented on Windows"))
}

#[async_trait::async_trait]
impl DeviceAdapter for BleAdapter {
    async fn get_connected_devices(&self) -> Result<Vec<DeviceStatus>> {
        let task = tokio::task::spawn_blocking(query_devices_sync);
        match tokio::time::timeout(Duration::from_secs(5), task).await {
            Ok(Ok(Ok(devices))) => Ok(devices),
            Ok(Ok(Err(e))) => {
                tracing::warn!("BLE query error: {}", e);
                Ok(vec![DeviceStatus {
                    id: "ble-error".into(),
                    name: "蓝牙".into(),
                    battery_level: None,
                    device_type: DeviceType::Bluetooth,
                    online: false,
                    is_charging: false,
                    error: Some(format!("BLE 查询失败: {}", e)),
                }])
            }
            Ok(Err(e)) => {
                tracing::warn!("BLE task join error: {}", e);
                Ok(vec![DeviceStatus {
                    id: "ble-error".into(),
                    name: "蓝牙".into(),
                    battery_level: None,
                    device_type: DeviceType::Bluetooth,
                    online: false,
                    is_charging: false,
                    error: Some(format!("BLE 任务错误: {}", e)),
                }])
            }
            Err(_) => {
                tracing::warn!("BLE query timed out (>5s)");
                Ok(vec![DeviceStatus {
                    id: "ble-error".into(),
                    name: "蓝牙".into(),
                    battery_level: None,
                    device_type: DeviceType::Bluetooth,
                    online: false,
                    is_charging: false,
                    error: Some("BLE 查询超时".into()),
                }])
            }
        }
    }
}
