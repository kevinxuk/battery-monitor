function waitForTauri(timeout = 5000) {
  return new Promise((resolve, reject) => {
    const start = Date.now();
    (function check() {
      if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.event) {
        resolve();
      } else if (Date.now() - start > timeout) {
        reject(new Error("Tauri API not available"));
      } else {
        setTimeout(check, 50);
      }
    })();
  });
}

const gridEl = document.getElementById("device-grid");

let alwaysOnTop = false;
let invokeFn = null;
let listenFn = null;
let lastDevices = [];
let hiddenDeviceIds = new Set();
let displayStyle = "table";
let deviceNameOverrides = {};
let batteryHistory = {}; // deviceId -> [{level, time}] 保留最近100条
let batteryStats = {};   // deviceId -> {avg_level, max_level, min_level, drain_rate_per_hour, health_score, ...}
let statsPanelVisible = false;
let lastStatsUpdate = 0;
let notificationGranted = false;
let initialRenderComplete = false;

// 通知配置
let notificationConfig = {
  low_battery_threshold: 20,
  critical_battery_threshold: 10,
  enable_sound: true,
  enable_notification: true,
};

// 缓存 AudioContext 避免重复创建
let _audioCtx = null;
function getAudioCtx() {
  if (!_audioCtx) {
    _audioCtx = new (window.AudioContext || window.webkitAudioContext)();
  }
  return _audioCtx;
}

function playNotificationSound() {
  try {
    const audioCtx = getAudioCtx();
    const oscillator = audioCtx.createOscillator();
    const gainNode = audioCtx.createGain();
    oscillator.connect(gainNode);
    gainNode.connect(audioCtx.destination);
    oscillator.frequency.value = 880;
    oscillator.type = "sine";
    gainNode.gain.setValueAtTime(0.15, audioCtx.currentTime);
    gainNode.gain.exponentialRampToValueAtTime(0.001, audioCtx.currentTime + 0.3);
    oscillator.start(audioCtx.currentTime);
    oscillator.stop(audioCtx.currentTime + 0.3);
    // 第二次提示音（更高频率）
    const osc2 = audioCtx.createOscillator();
    const gain2 = audioCtx.createGain();
    osc2.connect(gain2);
    gain2.connect(audioCtx.destination);
    osc2.frequency.value = 1100;
    osc2.type = "sine";
    gain2.gain.setValueAtTime(0.12, audioCtx.currentTime + 0.25);
    gain2.gain.exponentialRampToValueAtTime(0.001, audioCtx.currentTime + 0.55);
    osc2.start(audioCtx.currentTime + 0.25);
    osc2.stop(audioCtx.currentTime + 0.55);
  } catch (_) {
    // 音频不可用时静默忽略
  }
}


function deviceEmoji(d) {
  if (d.device_type === "wifi") return "\uD83D\uDCF6";
  if (d.device_type === "system") return "\uD83D\uDDBB\uFE0F";
  const n = d.name.toLowerCase();
  if (n.includes("mouse") || n.includes("鼠标")) return "\uD83D\uDDB1\uFE0F";
  if (n.includes("kb") || n.includes("keyboard") || n.includes("键盘")) return "\u2328\uFE0F";
  if (n.includes("airpod") || n.includes("headphone") || n.includes("earphone") || n.includes("ear") || n.includes("buds") || n.includes("耳机")) return "\uD83C\uDFA7";
  if (n.includes("speaker") || n.includes("音响") || n.includes("音箱")) return "\uD83D\uDD0A";
  if (n.includes("controller") || n.includes("gamepad") || n.includes("joystick") || n.includes("手柄")) return "\uD83C\uDFAE";
  if (n.includes("pen") || n.includes("pencil") || n.includes("stylus") || n.includes("笔")) return "\u270F\uFE0F";
  if (n.includes("watch") || n.includes("手表")) return "\u231A";
  if (n.includes("phone") || n.includes("手机") || n.includes("电话")) return "\uD83D\uDCF1";
  return "\uD83D\uDD0B";
}

function batteryClass(level) {
  if (level == null) return "offline";
  if (level <= 20) return "low";
  if (level <= 50) return "mid";
  return "ok";
}

function escapeHtml(str) {
  return String(str).replace(
    /[&<>"']/g,
    (c) =>
      ({
        "&": "&amp;",
        "<": "&lt;",
        ">": "&gt;",
        '"': "&quot;",
        "'": "&#39;",
      }[c])
  );
}

function displayName(d) {
  return deviceNameOverrides[d.id] || d.name;
}

function render(devices) {
  lastDevices = devices || [];
  const isFirstRender = !initialRenderComplete;

  // 根据显示模式切换 body 类（控制滚动等样式）
  document.body.classList.toggle("table-mode", displayStyle === "table");

  // 检测是否有错误设备
  const errorDevices = lastDevices.filter((d) => d.error && !hiddenDeviceIds.has(d.id));

  let visible = lastDevices.filter(
    (d) => d.online === true && !hiddenDeviceIds.has(d.id)
  );

  if (visible.length === 0) {
    const msg = hiddenDeviceIds.size > 0 ? "全部已隐藏" : "暂无设备";
    gridEl.innerHTML = `<div class="loading" data-tauri-drag-region>${msg}</div>`;
    requestAnimationFrame(() => adjustWindowSize());
    return;
  }

  // 按名称排序
  visible.sort((a, b) => a.name.localeCompare(b.name));

  const rows = visible.map((d) => renderRow(d, isFirstRender));
  gridEl.innerHTML = rows.join("");

  // 最后更新时间 & 设备统计
  const now = new Date();
  const timeStr = now.toLocaleTimeString("zh-CN", { hour: "2-digit", minute: "2-digit" });
  const onlineCount = visible.length;
  const totalCount = lastDevices.filter((d) => d.online === true).length;
  let infoText = `更新: ${timeStr} | 在线: ${onlineCount}/${totalCount}`;
  if (errorDevices.length > 0) {
    infoText += ` ⚠${errorDevices.length}`;
  }
  // 更新状态栏（位于列表顶部）
  const statusBar = document.getElementById("status-bar");
  if (statusBar) {
    statusBar.textContent = infoText;
  }

  initialRenderComplete = true;

  // 每次渲染时更新统计面板（如果可见）
  if (statsPanelVisible) {
    renderStatsPanel();
  }

  requestAnimationFrame(() => adjustWindowSize());
}

function renderRow(d, isFirstRender) {
  const emoji = deviceEmoji(d);
  const level = d.battery_level;
  const pctText = level == null ? "--" : level + "%";
  const cls = batteryClass(level);
  const name = escapeHtml(displayName(d));
  const id = escapeHtml(d.id);
  const chargeIcon = d.is_charging ? "⚡" : "";
  const trend = trendArrow(d.id);
  const barPct = level != null ? level : 0;
  const barCls = level != null ? cls : "offline";
  const tip = buildTooltip(d);
  const extraClass = d.is_charging ? " charging" : (level != null && level <= 20 ? " low-battery" : "");
  const animClass = isFirstRender ? " animate-in" : "";
  const spark = sparklineSvg(d.id);
  return `
    <div class="device-row${extraClass}${animClass}" data-device-id="${id}" title="${tip}" data-tauri-drag-region>
      <span class="device-emoji">${emoji}${chargeIcon}</span>
      <span class="device-name" data-device-id="${id}">${name}</span>
      <span class="battery-pct ${cls}">${pctText}${trend}</span>
      <div class="battery-bar-wrap"><div class="battery-bar-fill ${barCls}" style="width:${barPct}%"></div></div>
      ${spark}
    </div>`;
}

// === 内联编辑设备名 ===

function startEditing(el, deviceId) {
  const current = el.textContent;
  const input = document.createElement("input");
  input.className = "name-editor";
  input.value = current;
  input.maxLength = 30;
  input.autofocus = true;

  function finish(save) {
    if (save && input.value.trim() && input.value.trim() !== current) {
      const newName = input.value.trim();
      deviceNameOverrides[deviceId] = newName;
      if (invokeFn) {
        invokeFn("save_device_name", { deviceId, name: newName }).catch(() => {});
      }
      render(lastDevices);
      return;
    }
    el.textContent = current;
    el.style.display = "";
  }

  el.innerHTML = "";
  el.style.display = "";
  el.appendChild(input);
  input.focus();
  input.select();

  input.addEventListener("blur", () => finish(true));
  input.addEventListener("keydown", (ev) => {
    if (ev.key === "Enter") { ev.preventDefault(); input.blur(); }
    if (ev.key === "Escape") { ev.preventDefault(); finish(false); }
  });
}

// === 隐藏 / 显示 ===

function showAllDevices() {
  hiddenDeviceIds.clear();
  render(lastDevices);
}

// === 阻止右键菜单 ===

function showError(msg) {
  // 在 app 内添加一个浮动错误提示（3 秒后消失）
  const existing = document.querySelector(".error-toast");
  if (existing) existing.remove();
  const errEl = document.createElement("div");
  errEl.className = "error-toast";
  errEl.textContent = msg;
  document.getElementById("app").appendChild(errEl);
  setTimeout(() => {
    errEl.classList.add("removing");
    setTimeout(() => errEl.remove(), 200);
  }, 3000);
}

// === 自适应窗口 ===

async function adjustWindowSize() {
  if (!invokeFn) return;

  const padding = 24;
  const maxWidth = Math.min(screen.availWidth - 40, 600);
  const naturalWidth = gridEl.scrollWidth;
  const targetWidth = Math.max(200, Math.min(naturalWidth + padding, maxWidth));

  const gridHeight = gridEl.scrollHeight;
  const statusBar = document.getElementById("status-bar");
  const infoPad = statusBar && statusBar.textContent ? statusBar.offsetHeight + 2 : 0;
  const targetHeight = Math.max(60, Math.min(gridHeight + 12 + infoPad, 600));

  try {
    await invokeFn("resize_window", { width: targetWidth, height: targetHeight });
  } catch (e) {
    console.error("resize_window failed", e);
  }
}

// === 从 config 应用显示设置 ===

async function applyDisplayConfig(display) {
  if (!display) return;

  // 切换显示风格
  if (display.display_style === "table" || display.display_style === "card") {
    displayStyle = display.display_style;
  }

  // 主题颜色 — 仅应用 CSS 变量，移除旧的 `--ds-*`
  if (display.theme) {
    const applyColor = (key, val) => {
      if (val != null) document.documentElement.style.setProperty(key, val);
    };
    applyColor("--bg", display.theme.bg_color);
    applyColor("--fg", display.theme.fg_color);
    applyColor("--accent", display.theme.accent_color);
    applyColor("--low", display.theme.low_battery_color);
    applyColor("--mid", display.theme.mid_battery_color);
    applyColor("--ok", display.theme.ok_battery_color);
  }

  if (invokeFn) {
    await invokeFn("resize_window", { width: 100, height: 200 }).catch(() => {});
  }
}

// === 电池统计面板 ===

async function loadBatteryStats() {
  if (!invokeFn) return;
  try {
    batteryStats = await invokeFn("get_battery_stats");
    lastStatsUpdate = Date.now();
    if (statsPanelVisible) renderStatsPanel();
  } catch (e) {
    console.error("loadBatteryStats failed", e);
  }
}

function renderStatsPanel() {
  const panel = document.getElementById("stats-panel");
  if (!panel) return;
  if (!statsPanelVisible || Object.keys(batteryStats).length === 0) {
    panel.classList.add("hidden");
    panel.innerHTML = "";
    return;
  }

  panel.classList.remove("hidden");
  const now = new Date();
  const age = Math.round((now - lastStatsUpdate) / 1000);

  let html = `<div class="stats-header">📊 电池统计 <span class="stats-age">${age}s前</span></div>`;
  html += `<div class="stats-body">`;
  for (const [id, s] of Object.entries(batteryStats)) {
    if (s.history_count < 2) continue;

    const healthColor = s.health_score != null
      ? (s.health_score >= 80 ? "var(--ok)" : s.health_score >= 60 ? "var(--mid)" : "var(--low)")
      : "var(--fg-dim)";
    const trendIcon = s.trend_direction === 1 ? "↑" : s.trend_direction === -1 ? "↓" : "→";
    const trendColor = s.trend_direction === 1 ? "var(--ok)" : s.trend_direction === -1 ? "var(--low)" : "var(--fg-dim)";
    const drainText = s.drain_rate_per_hour != null
      ? `${s.drain_rate_per_hour.toFixed(1)}%/h`
      : s.is_charging ? "⚡充电中" : "--";

    html += `<div class="stats-row">
      <div class="stats-device">${escapeHtml(id)}</div>
      <div class="stats-metrics">
        <span title="平均值">📊 ${s.avg_level != null ? s.avg_level.toFixed(0) : "--"}%</span>
        <span title="最高/最低">🔺${s.max_level ?? "--"} / 🔻${s.min_level ?? "--"}</span>
        <span title="趋势" style="color:${trendColor}">${trendIcon}</span>
        <span title="放电速率">💧${drainText}</span>
        <span title="健康度">❤️<span style="color:${healthColor}">${s.health_score ?? "--"}</span></span>
        <span title="记录数">📝${s.history_count}</span>
      </div>
    </div>`;
  }
  html += `</div>`;
  html += `<div class="stats-actions">`;
  html += `<button onclick="doExportCSV()" class="export-btn" title="导出CSV">📥 导出CSV</button>`;
  html += `<button onclick="doExportReport()" class="export-btn" title="生成健康报告">📋 健康报告</button>`;
  html += `</div>`;
  panel.innerHTML = html;
}

// CSV导出
async function doExportCSV() {
  try {
    const csv = await invokeFn("export_battery_csv");
    const blob = new Blob([csv], { type: "text/csv;charset=utf-8;" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    const now = new Date().toISOString().slice(0, 19).replace(/[:-]/g, "");
    a.download = `battery-history-${now}.csv`;
    a.href = url;
    a.click();
    URL.revokeObjectURL(url);
    showError("✅ CSV 已导出");
  } catch (e) {
    showError("❌ 导出失败: " + e);
  }
}

// 健康报告导出
async function doExportReport() {
  try {
    const report = await invokeFn("generate_health_report");
    const blob = new Blob([report], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    const now = new Date().toISOString().slice(0, 19).replace(/[:-]/g, "");
    a.download = `battery-health-report-${now}.txt`;
    a.href = url;
    a.click();
    URL.revokeObjectURL(url);
    showError("✅ 健康报告已导出");
  } catch (e) {
    showError("❌ 导出失败: " + e);
  }
}

// 定期刷新统计（每30秒）
let statsTimer = null;
function startStatsAutoRefresh() {
  clearInterval(statsTimer);
  statsTimer = setInterval(() => {
    if (statsPanelVisible) loadBatteryStats();
  }, 30000);
}

// 切换统计面板显示
function toggleStatsPanel() {
  statsPanelVisible = !statsPanelVisible;
  if (statsPanelVisible) {
    loadBatteryStats().then(() => startStatsAutoRefresh());
  } else {
    clearInterval(statsTimer);
    renderStatsPanel();
  }
  render(lastDevices);
}

// 防抖保存历史到配置文件
let saveHistoryTimer = null;
function scheduleSaveHistory() {
  clearTimeout(saveHistoryTimer);
  saveHistoryTimer = setTimeout(() => {
    if (!invokeFn) return;
    // 只保存每个设备最近100条
    const trimmed = {};
    for (const [id, hist] of Object.entries(batteryHistory)) {
      trimmed[id] = hist.length > 100 ? hist.slice(-100) : hist;
    }
    invokeFn("save_battery_history", { history: trimmed }).catch(() => {});
  }, 2000); // 2秒防抖
}

function updateHistory(devices) {
  const now = Date.now();
  for (const d of devices) {
    if (d.battery_level == null) continue;
    if (!batteryHistory[d.id]) batteryHistory[d.id] = [];
    const hist = batteryHistory[d.id];
    if (hist.length === 0 || hist[hist.length - 1].level !== d.battery_level) {
      hist.push({ level: d.battery_level, time: now });
      if (hist.length > 100) hist.shift();
    }
  }
  scheduleSaveHistory();
}

function trendArrow(deviceId) {
  const hist = batteryHistory[deviceId];
  if (!hist || hist.length < 2) return "";
  const prev = hist[hist.length - 2].level;
  const curr = hist[hist.length - 1].level;
  if (curr > prev) return " ↑";
  if (curr < prev) return " ↓";
  return "";
}

function sparklineSvg(deviceId) {
  const hist = batteryHistory[deviceId];
  if (!hist || hist.length < 3) return "";
  const levels = hist.map(h => h.level);
  const min = Math.min(...levels);
  const max = Math.max(...levels);
  const range = Math.max(max - min, 1);
  const w = 40, h = 14;
  const pad = 1;
  const innerW = w - pad * 2;
  const innerH = h - pad * 2;
  const points = levels.map((lvl, i) => {
    const x = pad + (i / (levels.length - 1)) * innerW;
    const y = pad + innerH - ((lvl - min) / range) * innerH;
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  }).join(" ");
  const color = levels[levels.length - 1] <= 20 ? "var(--low)" :
                levels[levels.length - 1] <= 50 ? "var(--mid)" : "var(--ok)";
  return `<svg class="sparkline" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">
    <polyline fill="none" stroke="${color}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" points="${points}"/>
  </svg>`;
}

function buildTooltip(d) {
  const lines = [];
  lines.push(`设备: ${displayName(d)}`);
  lines.push(`ID: ${d.id}`);
  if (d.battery_level != null) lines.push(`电量: ${d.battery_level}%`);
  if (d.is_charging) lines.push("充电中 ⚡");
  lines.push(d.online ? "在线" : "离线");
  if (d.device_type) lines.push(`类型: ${d.device_type}`);
  if (d.address) lines.push(`地址: ${d.address}`);
  if (d.error) lines.push(`错误: ${d.error}`);
  if (d.last_seen) lines.push(`更新: ${formatTime(d.last_seen)}`);
  return escapeHtml(lines.join(" | "));
}

function formatTime(ts) {
  if (!ts) return "";
  const d = new Date(ts);
  if (isNaN(d.getTime())) return String(ts);
  return d.toLocaleTimeString("zh-CN", { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

// === 启动 ===

let notifiedLowBattery = new Set(); // 已通知过低电量的设备ID
let notifiedChargingComplete = new Set(); // 已通知过充电完成的设备ID
let notifiedOffline = new Set(); // 已通知过离线的设备ID
let prevOnlineStates = {}; // deviceId -> {online, battery_level}

// 通知助手函数：发送系统通知+声音+UI提示
function sendNotification(title, msg, playSound = true) {
  // 系统通知
  if (notificationConfig.enable_notification && notificationGranted) {
    try {
      new Notification(title || "电量监控", { body: msg });
    } catch (_) {
      console.warn(msg);
    }
  }

  // 声音提醒
  if (playSound && notificationConfig.enable_sound) {
    playNotificationSound();
  }

  // UI提示
  showError(msg);
}

/**
 * 统一的电池和设备状态检查：
 * 1. 低电量告警（原来的逻辑）
 * 2. 充电完成提醒（≥80%满电时）
 * 3. 设备离线/重连告警
 */
function checkNotifications(devices) {
  if (!devices) return;
  const lowThreshold = notificationConfig.low_battery_threshold || 20;
  const chargingThreshold = notificationConfig.charging_complete_threshold ?? 80;

  for (const d of devices) {
    if (!d.online || d.battery_level == null) {
      // === 设备离线告警 ===
      if (prevOnlineStates[d.id]?.online === true) {
        if (!notifiedOffline.has(d.id)) {
          notifiedOffline.add(d.id);
          const name = displayName(d);
          sendNotification("电量监控", `🔌 ${name} 已离线`);
        }
      }
      // 设备离线时，清空充电告警标记（以便下次充电时重新提醒）
      if (prevOnlineStates[d.id]?.online === false || prevOnlineStates[d.id] === undefined) {
        // 保持离线标记
      }
      if (!d.online) {
        notifiedChargingComplete.delete(d.id);
      }
      continue;
    }

    // === 设备重连 ===
    if (prevOnlineStates[d.id]?.online === false) {
      const name = displayName(d);
      sendNotification("电量监控", `✅ ${name} 已重新连接（${d.battery_level}%）`);
      notifiedOffline.delete(d.id);
    }

    // === 低电量告警 ===
    if (d.battery_level <= lowThreshold && !notifiedLowBattery.has(d.id)) {
      notifiedLowBattery.add(d.id);
      const name = displayName(d);
      const isCritical = d.battery_level <= (notificationConfig.critical_battery_threshold || 10);
      const emoji = isCritical ? "🚨" : "⚠️";
      const msg = `${emoji} ${name} 电量低：${d.battery_level}%${isCritical ? "（严重低电）" : ""}`;
      sendNotification("电量监控", msg);
    } else if (d.battery_level > lowThreshold) {
      notifiedLowBattery.delete(d.id);
    }

    // === 充电完成提醒 ===
    if (d.is_charging && d.battery_level >= chargingThreshold && !notifiedChargingComplete.has(d.id)) {
      notifiedChargingComplete.add(d.id);
      const name = displayName(d);
      sendNotification("电量监控", `🔋 ${name} 充电完成（${d.battery_level}%）`);
    } else if (!d.is_charging) {
      notifiedChargingComplete.delete(d.id);
    }

    // 保存当前状态用于下次比较
    prevOnlineStates[d.id] = { online: d.online, battery_level: d.battery_level };
  }

  // 清理已不存在的设备的状态
  const currentIds = new Set(devices.map(d => d.id));
  for (const id of Object.keys(prevOnlineStates)) {
    if (!currentIds.has(id)) {
      delete prevOnlineStates[id];
      notifiedOffline.delete(id);
      notifiedChargingComplete.delete(id);
      notifiedLowBattery.delete(id);
    }
  }
}

(async () => {
  const style = document.createElement("style");
  style.textContent =
    "html, body, #app { overflow: hidden !important; } ::-webkit-scrollbar { display: none !important; }";
  document.head.appendChild(style);

  try {
    await waitForTauri();
  } catch (e) {
    showError("Tauri API 未加载");
    return;
  }

  invokeFn = window.__TAURI__.core.invoke;
  listenFn = window.__TAURI__.event.listen;

  // 请求系统通知权限
  if (typeof Notification !== "undefined" && Notification.permission !== "granted") {
    try {
      const perm = await Notification.requestPermission();
      notificationGranted = perm === "granted";
    } catch (_) {
      notificationGranted = false;
    }
  } else if (typeof Notification !== "undefined" && Notification.permission === "granted") {
    notificationGranted = true;
  }

  try {
    const cfg = await invokeFn("get_config");
    if (cfg) {
      if (cfg.device_name_overrides) deviceNameOverrides = cfg.device_name_overrides;
      if (cfg.display) await applyDisplayConfig(cfg.display);
      if (cfg.notification) {
        notificationConfig = {
          low_battery_threshold: cfg.notification.low_battery_threshold ?? 20,
          critical_battery_threshold: cfg.notification.critical_battery_threshold ?? 10,
          enable_sound: cfg.notification.enable_sound ?? true,
          enable_notification: cfg.notification.enable_notification ?? true,
          charging_complete_threshold: cfg.notification.charging_complete_threshold ?? 80,
        };
      }
      // 加载持久化的电池历史
      if (cfg.battery_history) {
        batteryHistory = cfg.battery_history;
      }
    }
  } catch (e) {
    console.error("get_config failed", e);
  }

  // 监听窗口位置和尺寸变化并保存
  try {
    const { getCurrentWindow } = window.__TAURI__.window;
    const appWindow = getCurrentWindow();
    let winTimer = null;
    const saveWinState = () => {
      clearTimeout(winTimer);
      winTimer = setTimeout(async () => {
        try {
          const pos = await appWindow.outerPosition();
          const size = await appWindow.outerSize();
          invokeFn("save_window_position", {
            x: Math.round(pos.x),
            y: Math.round(pos.y),
            width: size.width,
            height: size.height,
          }).catch(() => {});
        } catch (_) {}
      }, 500);
    };
    appWindow.onMoved(saveWinState);
    appWindow.onResized(saveWinState);
  } catch (_) {
    console.warn("window state tracking not available");
  }

  let renderTimer = null;
  try {
    await listenFn("battery-update", (event) => {
      updateHistory(event.payload);
      clearTimeout(renderTimer);
      renderTimer = setTimeout(() => {
        render(event.payload);
        checkNotifications(event.payload);
      }, 60); // 60ms 防抖，紧凑更新打包为一次渲染
    });
  } catch (e) {
    console.error("listen failed", e);
  }

  // 监听托盘菜单动作
  try {
    await listenFn("tray-action", (event) => {
      const action = event.payload;
      switch (action) {
        case "refresh":
          if (invokeFn) invokeFn("refresh_now").catch(console.error);
          break;
        case "show-all":
          showAllDevices();
          break;
        case "always-on-top":
          alwaysOnTop = !alwaysOnTop;
          if (invokeFn) {
            invokeFn("toggle_always_on_top", { onTop: alwaysOnTop }).catch(console.error);
          }
          break;
        case "opacity": {
          const levels = [1.0, 0.85, 0.7, 0.55];
          const current = parseFloat(document.documentElement.style.getPropertyValue("--app-opacity")) || 1.0;
          const idx = levels.indexOf(current);
          const next = levels[(idx + 1) % levels.length];
          document.documentElement.style.setProperty("--app-opacity", String(next));
          document.getElementById("app").style.opacity = next;
          break;
        }
      }
    });
  } catch (e) {
    console.error("tray-action listener failed", e);
  }

  // 点击状态栏切换统计面板
  const statusBar = document.getElementById("status-bar");
  if (statusBar) {
    statusBar.addEventListener("click", (e) => {
      e.stopPropagation();
      toggleStatsPanel();
    });
    statusBar.style.cursor = "pointer";
    statusBar.title = "点击切换统计面板";
  }

  try {
    const devices = await invokeFn("get_devices");
    if (devices && devices.length > 0) {
      render(devices);
    }
  } catch (e) {
    console.error("get_devices failed", e);
  }
})();
