use super::traits::{DeviceAdapter, DeviceStatus, DeviceType};
use crate::config::WifiDeviceConfig;
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::Mutex;

pub struct WifiDeviceAdapter {
    config: WifiDeviceConfig,
    client: Arc<Mutex<Client>>,
    logged_in: Arc<Mutex<bool>>,
}

/// 替换模板变量 {password} 和 {base}
fn resolve_template(template: &str, config: &WifiDeviceConfig) -> String {
    let base = config.base_url.trim_end_matches('/');
    template
        .replace("{password}", &config.password)
        .replace("{base}", base)
}

/// 按点号分隔路径从 JSON Value 中取值, e.g. "context.battery_power"
fn json_value_at_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = value;
    for segment in path.split('.') {
        match current {
            Value::Object(map) => {
                current = map.get(segment)?;
            }
            _ => return None,
        }
    }
    Some(current)
}

impl WifiDeviceAdapter {
    pub fn new(config: WifiDeviceConfig) -> Self {
        let client = Client::builder()
            .cookie_store(true)
            .timeout(std::time::Duration::from_secs(config.timeout_secs))
            .build()
            .expect("failed to build reqwest client");

        Self {
            config,
            client: Arc::new(Mutex::new(client)),
            logged_in: Arc::new(Mutex::new(false)),
        }
    }

    /// 创建请求构建器，支持可配置的 HTTP 方法
    fn request_builder<'a>(
        client: &'a Client,
        method: &str,
        url: &str,
    ) -> reqwest::RequestBuilder {
        match method.to_uppercase().as_str() {
            "GET" => client.get(url),
            "POST" => client.post(url),
            "PUT" => client.put(url),
            "DELETE" => client.delete(url),
            "PATCH" => client.patch(url),
            _ => client.post(url),
        }
    }

    async fn ensure_logged_in(&self) -> Result<()> {
        if *self.logged_in.lock().await {
            return Ok(());
        }

        let base = self.config.base_url.trim_end_matches('/');
        let url = format!("{}{}", base, &self.config.login.url);
        let body = resolve_template(&self.config.login.body, &self.config);

        let login_method = self.config.login.method.clone();
        let content_type = self.config.login.content_type.clone();

        let client = self.client.lock().await;
        let resp = Self::request_builder(&client, &login_method, &url)
            .header("Content-Type", content_type)
            .body(body)
            .send()
            .await?;

        let status = resp.status();
        let text = resp.text().await?;

        if !(status.is_success() && text.contains(&self.config.login.success_check)) {
            return Err(anyhow!(
                "WiFi device login failed: status={}, body={}",
                status,
                text
            ));
        }

        *self.logged_in.lock().await = true;
        tracing::info!("WiFi device login succeeded");
        Ok(())
    }

    async fn fetch_battery(&self) -> Result<u8> {
        let base = self.config.base_url.trim_end_matches('/');
        let url = format!("{}{}", base, &self.config.data.url);
        let referer = resolve_template(&self.config.data.referer, &self.config);

        // clone config values before building request to avoid borrow issues
        let method = self.config.data.method.clone();
        let content_type = self.config.data.content_type.clone();
        let cookie = self.config.data.cookie.clone();
        let req_body = self.config.data.body.clone();

        let client = self.client.lock().await;
        let resp = Self::request_builder(&client, &method, &url)
            .header("Content-Type", content_type)
            .header("Cookie", cookie)
            .header("Referer", referer)
            .body(req_body)
            .send()
            .await?;

        let status = resp.status();
        let text = resp.text().await?;

        if !status.is_success() {
            return Err(anyhow!("data endpoint returned status {}", status));
        }

        if text.trim().is_empty() {
            return Err(anyhow!("empty response (session likely expired)"));
        }

        let value: Value = serde_json::from_str(&text)
            .map_err(|e| anyhow!("parse json failed: {} - body: {}", e, text))?;

        json_value_at_path(&value, &self.config.data.json_path)
            .and_then(|v| v.as_u64())
            .map(|v| v as u8)
            .ok_or_else(|| {
                anyhow!(
                    "field '{}' missing or not a number in response",
                    &self.config.data.json_path
                )
            })
    }
}

#[async_trait::async_trait]
impl DeviceAdapter for WifiDeviceAdapter {
    async fn get_connected_devices(&self) -> Result<Vec<DeviceStatus>> {
        if !self.config.enabled {
            return Ok(vec![]);
        }

        let id = format!("wifi-{}", self.config.display_name);

        if let Err(e) = self.ensure_logged_in().await {
            tracing::warn!("WiFi login failed: {}", e);
            return Ok(vec![DeviceStatus {
                id: id.clone(),
                name: self.config.display_name.clone(),
                battery_level: None,
                device_type: DeviceType::Wifi,
                online: false,
                error: None,
                is_charging: false,
            }]);
        }

        match self.fetch_battery().await {
            Ok(level) => Ok(vec![DeviceStatus {
                id: id.clone(),
                name: self.config.display_name.clone(),
                battery_level: Some(level),
                device_type: DeviceType::Wifi,
                online: true,
                error: None,
                is_charging: false,
            }]),
            Err(e) => {
                tracing::warn!(
                    "fetch WiFi battery failed: {}. Will re-login next round.",
                    e
                );
                *self.logged_in.lock().await = false;
                Ok(vec![DeviceStatus {
                    id: id.clone(),
                    name: self.config.display_name.clone(),
                    battery_level: None,
                    device_type: DeviceType::Wifi,
                    online: false,
                    error: Some(format!("WiFi 读取失败: {}", e)),
                    is_charging: false,
                }])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_resolve_template() {
        let cfg = {
            let mut c = WifiDeviceConfig::default();
            c.base_url = "http://10.0.0.1".to_string();
            c.password = "mypass".to_string();
            c
        };

        assert_eq!(
            resolve_template("username=admin&password={password}", &cfg),
            "username=admin&password=mypass"
        );
        assert_eq!(
            resolve_template("{base}/index.html", &cfg),
            "http://10.0.0.1/index.html"
        );
        assert_eq!(
            resolve_template("no variables here", &cfg),
            "no variables here"
        );
    }

    #[test]
    fn test_json_value_at_path() {
        let val = json!({
            "context": {
                "battery_power": 78,
                "temperature": 35
            },
            "result": 0
        });

        assert_eq!(
            json_value_at_path(&val, "context.battery_power")
                .and_then(|v| v.as_u64()),
            Some(78)
        );
        assert_eq!(
            json_value_at_path(&val, "result").and_then(|v| v.as_i64()),
            Some(0)
        );
        assert!(json_value_at_path(&val, "missing.path").is_none());
        assert!(json_value_at_path(&val, "context.missing").is_none());
    }

    #[test]
    fn test_json_value_at_path_shallow() {
        let val = json!({ "battery": 55 });
        assert_eq!(
            json_value_at_path(&val, "battery").and_then(|v| v.as_u64()),
            Some(55)
        );
    }

}
