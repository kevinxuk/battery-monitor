# Battery Monitor

Windows 桌面电量监控小工具，常驻屏幕顶部，实时显示笔记本电池、蓝牙设备、WiFi 路由器的电量。

## 功能

- 笔记本电池 (Windows `GetSystemPowerStatus`)
- 蓝牙设备电量 (通过 Windows SetupAPI 读取 `DEVPKEY_Bluetooth_Battery`)
- 5G MiFi 路由器电量 (HTTP 请求)
- 自动缩放卡片适配窗口
- 右键菜单：隐藏设备 / 全部显示 / 手动刷新 / 排序 / 置顶 / 透明度 / 退出
- 右键菜单：设备类型筛选 (system / bluetooth / wifi)
- 右键菜单：全选 / 取消全选
- 充电状态显示 ⚡
- 电量百分比进度条（卡片和表格模式下均支持）
- 低电量桌面通知告警 (≤20%)，仅通知一次避免重复
- 电量变化趋势箭头 (↑↓)，基于最近 10 次记录
- 可用/总数显示 & 最后更新时间
- 按电量/名称排序
- 自定义主题颜色（背景、前景、强调色、各段电量颜色）
- 卡片/表格双模式切换（双击空白处切换）
- 设备类型过滤（右键菜单选择显示哪些类型）
- 设备隐藏（右键隐藏单个设备，右键菜单恢复全部）
- 设备悬浮提示（悬停显示设备 ID、电量、类型、最后更新时刻）
- 内联编辑设备名（双击设备名编辑，回车保存，右键菜单重置覆盖名）
- 窗口位置记忆（拖动后自动保存到配置，下次启动恢复位置）
- 窗口透明度循环切换（1.0 → 0.85 → 0.7 → 0.55）
- 错误提示浮窗（浮动 toast，3 秒自动消失，不覆盖设备列表）
- 渲染防抖（60ms 防抖，批量更新时避免频繁重复渲染）
- 所有显示尺寸可通过 `config.json` 自定义

## 使用方法

1. 下载 release 中的 `battery-monitor.exe`
2. 双击运行，自动在 exe 同目录生成 `config.json`
3. 编辑 `config.json` 配置 WiFi 设备等参数

## 配置 (config.json)

```json
{
  "poll_interval_secs": 30,
  "wifi_devices": [
    {
      "enabled": true,
      "display_name": "移动WiFi",
      "base_url": "http://192.168.1.1",
      "password": "",
      "timeout_secs": 5,
      "login": {
        "url": "/php/login.php",
        "method": "POST",
        "content_type": "application/x-www-form-urlencoded;charset=utf-8",
        "body": "username=admin&password={password}",
        "success_check": "loginSUCCESS"
      },
      "data": {
        "url": "/php/indexdata.php",
        "method": "POST",
        "content_type": "application/x-www-form-urlencoded;charset=utf-8",
        "body": "obtaindata=sysinfo",
        "cookie": "hasLogged=admin",
        "referer": "{base}/index.html",
        "json_path": "context.battery_power"
      }
    }
  ],
  "display": {
    "display_style": "card",
    "card_mode_width": 200,
    "card_mode_height": 50,
    "table_mode_width": 50,
    "table_mode_height": 200,
    "emoji_size": 22,
    "name_size": 10,
    "percentage_size": 11,
    "card_gap": 2,
    "card_padding_x": 6,
    "card_padding_y": 4,
    "card_radius": 8,
    "grid_gap_row": 4,
    "grid_gap_col": 10,
    "loading_size": 12,
    "theme": {
      "bg_color": "#1e2028",
      "fg_color": "#eaeaea",
      "accent_color": "#64b5f6",
      "low_battery_color": "#ff5252",
      "mid_battery_color": "#ffb74d",
      "ok_battery_color": "#66bb6a"
    }
  }
}
```

### 配置字段说明

| 字段 | 默认值 | 说明 |
|------|--------|------|
| `poll_interval_secs` | 30 | 轮询间隔（秒） |
| `display_style` | `"card"` | 展示风格：`"card"` 横排卡片 / `"table"` 表格 |
| `card_mode_width` | 200 | 卡片模式窗口默认宽度 (px) |
| `card_mode_height` | 50 | 卡片模式窗口默认高度 (px) |
| `table_mode_width` | 50 | 表格模式窗口默认宽度 (px) |
| `table_mode_height` | 200 | 表格模式窗口默认高度 (px) |
| `emoji_size` | 22 | 设备图标的字体大小 (px) |
| `name_size` | 10 | 设备名称的字体大小 (px) |
| `percentage_size` | 11 | 电量百分比的字体大小 (px) |
| `card_gap` | 2 | 卡片内部 emoji/名称/百分比的间距 (px) |
| `card_padding_x` | 6 | 卡片左右内边距 (px) |
| `card_padding_y` | 4 | 卡片上下内边距 (px) |
| `card_radius` | 8 | 卡片圆角大小 (px) |
| `grid_gap_row` | 4 | 卡片行间距 (px) |
| `grid_gap_col` | 10 | 卡片水平间距 (px) |
| `loading_size` | 12 | 占位文字的字体大小 (px) |
| `sort_by` | `"level"` | 排序方式：`"level"` 按电量 / `"name"` 按名称 |
| `always_on_top` | `true` | 窗口是否置顶 |
| `window_position` | (空) | 上次关闭时的窗口位置 `{ "x": number, "y": number }` |

### 主题颜色配置

| 字段 | 默认值 | 说明 |
|------|--------|------|
| `bg_color` | `#1e2028` | 背景色 |
| `fg_color` | `#eaeaea` | 前景色（文字） |
| `accent_color` | `#64b5f6` | 强调色（编辑框边框等） |
| `low_battery_color` | `#ff5252` | 低电量颜色（≤20%） |
| `mid_battery_color` | `#ffb74d` | 中等电量颜色（21-50%） |
| `ok_battery_color` | `#66bb6a` | 高电量颜色（>50%） |

### 展示风格

**横排卡片 (card)** — 默认风格，emoji + 名称 + 电量纵向排列，设备水平排开，窗口固定在顶部。每张卡片包含电量进度条和趋势箭头。

**表格 (table)** — 三列：emoji 图标 / 设备名称 / 电量百分比，每设备一行，窗口自动展开。

在窗口空白处**双击鼠标左键**可在两种风格之间切换。

### WiFi 配置模板变量

- `{password}` — 替换为 `password` 字段的值
- `{base}` — 替换为 `base_url` 的值（去掉末尾 `/`）

### WiFi 配置响应字段

`json_path` 使用点号分隔，例如 `context.battery_power` 对应：

```json
{ "result": 0, "context": { "battery_power": 78 } }
```

## 开发

```bash
# 安装依赖
npm install

# 开发模式
npm run tauri dev

# 构建发布版
npm run tauri build
```

### 技术栈

- 前端: Vanilla JS + CSS
- 后端: Rust + Tauri 2
- 蓝牙: Windows SetupAPI
- 网络: reqwest

## 系统要求

- Windows 10/11
- WebView2 Runtime (系统自带)
- 蓝牙设备需支持电量上报 (部分设备不支持)
