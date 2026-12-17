import { invoke } from "@tauri-apps/api/core";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AppSettings,
  AppStateSnapshot,
  ConnectionItem,
  FullIpAuditReport,
  InstalledApp,
  IpHealthReport,
  NetworkGuardResult,
  ProfileNodeSummary,
  ProviderInfo,
  ProxyGroup,
  ProxyNode,
  RepairNetworkResult,
  RuleItem,
  SiteLatency,
  UpdateInfo,
} from "../types";
import { FALLBACK_SNAPSHOT } from "../mock";

export const isTauriEnv = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function showMainWindow(): Promise<void> {
  if (!isTauriEnv()) return;
  await invoke("show_main_window");
}

export async function getAppState(): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) return structuredClone(FALLBACK_SNAPSHOT);
  return invoke<AppStateSnapshot>("get_app_state");
}

export async function startCore(): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) {
    throw new Error("当前在浏览器预览模式，请通过 Tauri 启动桌面端");
  }
  return invoke<AppStateSnapshot>("start_core");
}

export async function stopCore(): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) return structuredClone(FALLBACK_SNAPSHOT);
  return invoke<AppStateSnapshot>("stop_core");
}

export async function forceRepairNetwork(): Promise<RepairNetworkResult> {
  if (!isTauriEnv()) {
    return {
      snapshot: structuredClone(FALLBACK_SNAPSHOT),
      coreRestarted: true,
      proxyPortListening: true,
      sysproxyVerified: true,
      configuredServices: ["Wi-Fi"],
      dnsFlushed: true,
      summary: "预览模式：已完成内核重启、系统代理重写与 DNS 刷新",
    };
  }
  return invoke<RepairNetworkResult>("force_repair_network");
}

export async function forceResetNetwork(): Promise<RepairNetworkResult> {
  if (!isTauriEnv()) {
    return {
      snapshot: structuredClone(FALLBACK_SNAPSHOT),
      coreRestarted: false,
      proxyPortListening: false,
      sysproxyVerified: true,
      configuredServices: ["Wi-Fi"],
      dnsFlushed: true,
      summary: "预览模式：已强制还原网络（清空代理并直连）",
    };
  }
  return invoke<RepairNetworkResult>("force_reset_network");
}

export async function saveCurrentNetwork(
  name?: string,
  overwriteId?: string
): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) {
    const snap = structuredClone(FALLBACK_SNAPSHOT);
    const id = overwriteId || `net-${Date.now()}`;
    const item = {
      id,
      name: name || "默认常用网络",
      savedAt: "刚刚",
      summary: "TUN(Mixed) · 本地分流 127.0.0.1:7890",
      mode: snap.settings.mode,
      mixedPort: snap.settings.mixedPort,
      sysproxy: snap.settings.sysproxy,
      bypass: snap.settings.bypass,
      tun: snap.settings.tun,
      dns: snap.settings.dns,
      chainedProxies: snap.settings.chainedProxies,
      browserRoutes: snap.settings.browserRoutes,
      selectedProxies: snap.settings.selectedProxies || {},
      osProxy: {
        httpEnabled: true,
        httpHost: "127.0.0.1",
        httpPort: 7890,
        httpsEnabled: true,
        httpsHost: "127.0.0.1",
        httpsPort: 7890,
        socksEnabled: true,
        socksHost: "127.0.0.1",
        socksPort: 7890,
      },
    };
    snap.savedNetwork = item;
    snap.savedNetworks = [item];
    return snap;
  }
  return invoke<AppStateSnapshot>("save_current_network", {
    name: name ?? null,
    overwriteId: overwriteId ?? null,
  });
}

export async function selectSavedNetwork(id: string): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) return structuredClone(FALLBACK_SNAPSHOT);
  return invoke<AppStateSnapshot>("select_saved_network", { id });
}

export async function renameSavedNetwork(
  id: string,
  name: string
): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) return structuredClone(FALLBACK_SNAPSHOT);
  return invoke<AppStateSnapshot>("rename_saved_network", { id, name });
}

export async function deleteSavedNetwork(id: string): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) return structuredClone(FALLBACK_SNAPSHOT);
  return invoke<AppStateSnapshot>("delete_saved_network", { id });
}

export async function checkAndRestoreSavedNetwork(
  force = false,
  targetId?: string
): Promise<NetworkGuardResult> {
  if (!isTauriEnv()) {
    await new Promise((r) => setTimeout(r, 900));
    return {
      snapshot: structuredClone(FALLBACK_SNAPSHOT),
      networkWasHealthy: !force,
      restored: force,
      verified: true,
      steps: ["预览模式：已完成网络连通性检测与常用网络校验"],
      summary: force ? "预览模式：已清理并恢复为常用网络" : "预览模式：当前网络畅通",
    };
  }
  return invoke<NetworkGuardResult>("check_and_restore_saved_network", {
    force,
    targetId: targetId ?? null,
  });
}

export async function setNetworkLock(enabled: boolean): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) {
    const snap = structuredClone(FALLBACK_SNAPSHOT);
    snap.settings.networkLockEnabled = enabled;
    return snap;
  }
  return invoke<AppStateSnapshot>("set_network_lock", { enabled });
}

export async function setConfigLocked(locked: boolean): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) {
    const snap = structuredClone(FALLBACK_SNAPSHOT);
    snap.settings.configLocked = locked;
    return snap;
  }
  return invoke<AppStateSnapshot>("set_config_locked", { locked });
}

export async function updateProfileMeta(
  id: string,
  name: string,
  url: string,
  updateIntervalHours: number
): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) return structuredClone(FALLBACK_SNAPSHOT);
  return invoke<AppStateSnapshot>("update_profile_meta", {
    id,
    name,
    url,
    updateIntervalHours,
  });
}

export async function fetchMihomoProviders(
  baseUrl: string,
  secret: string
): Promise<ProviderInfo[]> {
  const out: ProviderInfo[] = [];
  const hdrs: HeadersInit = secret ? { Authorization: `Bearer ${secret}` } : {};
  try {
    const [pRes, rRes] = await Promise.all([
      fetch(`${baseUrl}/providers/proxies`, { headers: hdrs }).catch(() => null),
      fetch(`${baseUrl}/providers/rules`, { headers: hdrs }).catch(() => null),
    ]);
    if (pRes && pRes.ok) {
      const data = await pRes.json();
      for (const [name, item] of Object.entries<any>(data.providers || {})) {
        if (name === "default" || item.vehicleType === "Compatible") continue;
        out.push({
          name,
          kind: "proxy",
          vehicleType: String(item.vehicleType || "HTTP"),
          count: Array.isArray(item.proxies) ? item.proxies.length : 0,
          updatedAt: item.updatedAt ? String(item.updatedAt).slice(0, 16).replace("T", " ") : "-",
        });
      }
    }
    if (rRes && rRes.ok) {
      const data = await rRes.json();
      for (const [name, item] of Object.entries<any>(data.providers || {})) {
        out.push({
          name,
          kind: "rule",
          vehicleType: String(item.vehicleType || "HTTP"),
          count: Number(item.ruleCount) || 0,
          updatedAt: item.updatedAt ? String(item.updatedAt).slice(0, 16).replace("T", " ") : "-",
        });
      }
    }
  } catch {
    // ignore
  }
  return out;
}

export async function updateMihomoProvider(
  baseUrl: string,
  secret: string,
  kind: "proxy" | "rule",
  name: string
): Promise<boolean> {
  try {
    const path = kind === "proxy" ? "proxies" : "rules";
    const res = await fetch(
      `${baseUrl}/providers/${path}/${encodeURIComponent(name)}`,
      {
        method: "PUT",
        headers: secret ? { Authorization: `Bearer ${secret}` } : {},
      }
    );
    return res.ok;
  } catch {
    return false;
  }
}

export async function saveSelectedProxy(
  group: string,
  node: string
): Promise<void> {
  if (!isTauriEnv()) return;
  await invoke("save_selected_proxy", { group, node });
}

export async function toggleDisabledProxy(
  name: string
): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) {
    const snap = structuredClone(FALLBACK_SNAPSHOT);
    const list = snap.settings.disabledProxies || [];
    snap.settings.disabledProxies = list.includes(name)
      ? list.filter((x) => x !== name)
      : [...list, name];
    return snap;
  }
  return invoke<AppStateSnapshot>("toggle_disabled_proxy", { name });
}

export async function updateSettings(
  settings: AppSettings
): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) {
    return { ...structuredClone(FALLBACK_SNAPSHOT), settings };
  }
  return invoke<AppStateSnapshot>("update_settings", { settings });
}

export async function installTunHelper(): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) {
    const snap = structuredClone(FALLBACK_SNAPSHOT);
    snap.core.tunHelperInstalled = true;
    return snap;
  }
  return invoke<AppStateSnapshot>("install_tun_helper");
}

export async function uninstallTunHelper(): Promise<AppStateSnapshot> {
  if (!isTauriEnv()) return structuredClone(FALLBACK_SNAPSHOT);
  return invoke<AppStateSnapshot>("uninstall_tun_helper");
}

export async function importSubscription(
  url: string,
  name?: string
): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("import_subscription", {
    url,
    name: name || null,
  });
}

export async function listProfileNodes(id: string): Promise<ProfileNodeSummary[]> {
  if (!isTauriEnv()) {
    return [
      { name: "演示节点 · 东京", protocol: "Shadowsocks", server: "jp.example.com", port: 8388 },
      { name: "演示节点 · 台湾", protocol: "Shadowsocks", server: "tw.example.com", port: 8388 },
    ];
  }
  return invoke<ProfileNodeSummary[]>("list_profile_nodes", { id });
}

export async function appendNodesToProfile(
  id: string,
  links: string
): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("append_nodes_to_profile", { id, links });
}

export async function removeNodeFromProfile(
  id: string,
  nodeName: string
): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("remove_node_from_profile", { id, nodeName });
}

export async function refreshSubscription(id: string): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("refresh_subscription", { id });
}

export async function activateProfile(id: string): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("activate_profile", { id });
}

export async function readProfileYaml(id: string): Promise<string> {
  if (!isTauriEnv()) {
    return "# 预览模式示例 YAML\nmixed-port: 7890\nmode: rule\nproxies: []\n";
  }
  return invoke<string>("read_profile_yaml", { id });
}

export async function saveProfileYaml(
  id: string,
  content: string
): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("save_profile_yaml", { id, content });
}

export async function deleteProfile(id: string): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("delete_profile", { id });
}

export async function toggleOverride(id: string): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("toggle_override", { id });
}

export async function updateGeoDatabases(): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("update_geo_databases");
}

export async function exportBackup(): Promise<string> {
  return invoke<string>("export_backup");
}

export async function importBackup(path?: string): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("import_backup", { path: path ?? null });
}

export async function webdavBackupPush(): Promise<string> {
  return invoke<string>("webdav_backup_push");
}

export async function webdavBackupPull(): Promise<AppStateSnapshot> {
  return invoke<AppStateSnapshot>("webdav_backup_pull");
}

export async function checkAppUpdate(): Promise<UpdateInfo> {
  return invoke<UpdateInfo>("check_app_update");
}

export async function installAppUpdate(): Promise<string> {
  return invoke<string>("install_app_update");
}

export async function inspectIpHealth(): Promise<IpHealthReport | null> {
  if (!isTauriEnv()) return null;
  return invoke<IpHealthReport>("inspect_ip_health");
}

export async function runFullIpAudit(): Promise<FullIpAuditReport | null> {
  if (!isTauriEnv()) return null;
  return invoke<FullIpAuditReport>("run_full_ip_audit");
}

export async function listInstalledApps(): Promise<InstalledApp[]> {
  if (!isTauriEnv()) {
    return [
      { name: "微信", processName: "WeChat", bundlePath: "/Applications/WeChat.app" },
      { name: "企业微信", processName: "企业微信", bundlePath: "/Applications/企业微信.app" },
      { name: "钉钉", processName: "DingTalk", bundlePath: "/Applications/DingTalk.app" },
      { name: "电建通", processName: "电建通", bundlePath: "/Applications/电建通.app" },
      { name: "aTrust", processName: "aTrust", bundlePath: "/Applications/aTrust.app" },
      { name: "Google Chrome", processName: "Google Chrome", bundlePath: "/Applications/Google Chrome.app" },
      { name: "Visual Studio Code", processName: "Electron", bundlePath: "/Applications/Visual Studio Code.app" },
    ];
  }
  return invoke<InstalledApp[]>("list_installed_apps");
}

export async function openExternalUrl(url: string): Promise<void> {
  if (isTauriEnv()) {
    await openUrl(url);
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

export async function probeSites(): Promise<SiteLatency[]> {
  if (!isTauriEnv()) return [];
  return invoke<SiteLatency[]>("probe_sites");
}

export async function copyToClipboard(text: string): Promise<void> {
  if (isTauriEnv()) {
    await writeText(text);
  } else if (navigator.clipboard) {
    await navigator.clipboard.writeText(text);
  }
}

/* ---------- mihomo external-controller REST API ---------- */

function headers(secret: string): HeadersInit {
  return secret ? { Authorization: `Bearer ${secret}` } : {};
}

export async function fetchMihomoProxies(
  baseUrl: string,
  secret: string
): Promise<{ groups: ProxyGroup[]; nodes: ProxyNode[] } | null> {
  try {
    const res = await fetch(`${baseUrl}/proxies`, { headers: headers(secret) });
    if (!res.ok) return null;
    const data = await res.json();
    const map: Record<string, any> = data.proxies || {};
    const groups: ProxyGroup[] = [];
    const nodes: ProxyNode[] = [];
    const groupTypes = new Set([
      "Selector",
      "URLTest",
      "Fallback",
      "LoadBalance",
      "Relay",
    ]);

    for (const [name, item] of Object.entries(map)) {

      if (groupTypes.has(item.type) && Array.isArray(item.all)) {
        groups.push({
          name,
          type: item.type,
          now: item.now || item.all[0] || "DIRECT",
          all: item.all,
        });
      } else if (!["Direct", "Reject", "Compatible", "Pass"].includes(item.type)) {
        const hist = Array.isArray(item.history) ? item.history : [];
        const latest = hist.length ? hist[hist.length - 1].delay || 0 : 0;
        nodes.push({
          name,
          type: item.type,
          delay: latest,
          udp: Boolean(item.udp),
        });
      }
    }
    return { groups, nodes };
  } catch {
    return null;
  }
}

export async function selectMihomoProxy(
  baseUrl: string,
  secret: string,
  group: string,
  node: string
): Promise<boolean> {
  try {
    const res = await fetch(
      `${baseUrl}/proxies/${encodeURIComponent(group)}`,
      {
        method: "PUT",
        headers: { ...headers(secret), "Content-Type": "application/json" },
        body: JSON.stringify({ name: node }),
      }
    );
    return res.ok;
  } catch {
    return false;
  }
}

export async function testMihomoDelay(
  baseUrl: string,
  secret: string,
  node: string
): Promise<number> {
  try {
    const url = `${baseUrl}/proxies/${encodeURIComponent(
      node
    )}/delay?timeout=5000&url=${encodeURIComponent(
      "https://www.gstatic.com/generate_204"
    )}`;
    const res = await fetch(url, { headers: headers(secret) });
    if (!res.ok) return -1;
    const data = await res.json();
    return Number(data.delay) || -1;
  } catch {
    return -1;
  }
}

export async function fetchMihomoRules(
  baseUrl: string,
  secret: string
): Promise<RuleItem[] | null> {
  try {
    const res = await fetch(`${baseUrl}/rules`, { headers: headers(secret) });
    if (!res.ok) return null;
    const data = await res.json();
    return (data.rules || []).map((r: any) => ({
      type: r.type,
      payload: r.payload,
      proxy: r.proxy,
    }));
  } catch {
    return null;
  }
}

let counters = new Map<string, { down: number; up: number; time: number }>();

export async function fetchMihomoConnections(
  baseUrl: string,
  secret: string
): Promise<{
  connections: ConnectionItem[];
  downloadTotal: number;
  uploadTotal: number;
} | null> {
  try {
    const res = await fetch(`${baseUrl}/connections`, {
      headers: headers(secret),
    });
    if (!res.ok) return null;
    const data = await res.json();
    const list: any[] = data.connections || [];
    const now = Date.now();
    const nextCounters: typeof counters = new Map();
    const connections = list.map((c) => {
      const down = Number(c.download) || 0;
      const up = Number(c.upload) || 0;
      const prev = counters.get(c.id);
      const seconds = prev ? (now - prev.time) / 1000 : 0;
      nextCounters.set(c.id, { down, up, time: now });
      const m = c.metadata || {};
      const host = `${m.host || m.destinationIP || "unknown"}:${
        m.destinationPort || ""
      }`;
      const net: "TUN" | "HTTP" | "SOCKS" =
        m.type === "Inner" || String(m.type || "").toLowerCase().includes("tun")
          ? "TUN"
          : String(m.type || "").toLowerCase().includes("socks")
          ? "SOCKS"
          : "HTTP";
      const started = c.start ? new Date(c.start).getTime() : now;
      return {
        id: String(c.id),
        net,
        host,
        process: m.process || m.processPath || "-",
        rule: c.rulePayload ? `${c.rule}(${c.rulePayload})` : c.rule || "MATCH",
        chain: Array.isArray(c.chains) ? [...c.chains].reverse().join(" → ") : "-",
        downloadSpeed: prev && seconds > 0 ? Math.max(0, down - prev.down) / seconds : 0,
        uploadSpeed: prev && seconds > 0 ? Math.max(0, up - prev.up) / seconds : 0,
        downloadTotal: down,
        uploadTotal: up,
        elapsedSec: Math.max(0, Math.floor((now - started) / 1000)),
      };
    });
    counters = nextCounters;
    return {
      connections,
      downloadTotal: Number(data.downloadTotal) || 0,
      uploadTotal: Number(data.uploadTotal) || 0,
    };
  } catch {
    return null;
  }
}

export async function closeMihomoConnection(
  baseUrl: string,
  secret: string,
  id?: string
): Promise<void> {
  try {
    const url = id
      ? `${baseUrl}/connections/${encodeURIComponent(id)}`
      : `${baseUrl}/connections`;
    await fetch(url, { method: "DELETE", headers: headers(secret) });
  } catch {
    // ignore
  }
}

export async function patchMihomoConfig(
  baseUrl: string,
  secret: string,
  patch: Record<string, unknown>
): Promise<boolean> {
  try {
    const res = await fetch(`${baseUrl}/configs`, {
      method: "PATCH",
      headers: { ...headers(secret), "Content-Type": "application/json" },
      body: JSON.stringify(patch),
    });
    return res.ok;
  } catch {
    return false;
  }
}

export function connectMihomoTraffic(
  baseUrl: string,
  secret: string,
  onTick: (up: number, down: number) => void
): () => void {
  const wsBase = baseUrl.replace(/^http/, "ws");
  const url = `${wsBase}/traffic${secret ? `?token=${encodeURIComponent(secret)}` : ""}`;
  let ws: WebSocket | null = null;
  let closed = false;
  let retryTimer = 0;

  const open = () => {
    if (closed) return;
    try {
      ws = new WebSocket(url);
      ws.onmessage = (ev) => {
        try {
          const d = JSON.parse(ev.data);
          onTick(Number(d.up) || 0, Number(d.down) || 0);
        } catch {
          // ignore
        }
      };
      ws.onclose = () => {
        if (!closed) {
          retryTimer = window.setTimeout(open, 1500);
        }
      };
      ws.onerror = () => {
        ws?.close();
      };
    } catch {
      if (!closed) retryTimer = window.setTimeout(open, 1500);
    }
  };

  open();
  return () => {
    closed = true;
    if (retryTimer) window.clearTimeout(retryTimer);
    if (ws && ws.readyState <= WebSocket.OPEN) ws.close();
  };
}

export function connectMihomoLogs(
  baseUrl: string,
  secret: string,
  onLog: (level: "info" | "warn" | "error" | "debug", payload: string) => void
): () => void {
  const wsBase = baseUrl.replace(/^http/, "ws");
  const url = `${wsBase}/logs?level=info${secret ? `&token=${encodeURIComponent(secret)}` : ""}`;
  let ws: WebSocket | null = null;
  let closed = false;
  let retryTimer = 0;

  const open = () => {
    if (closed) return;
    try {
      ws = new WebSocket(url);
      ws.onmessage = (ev) => {
        try {
          const d = JSON.parse(ev.data);
          const raw = String(d.type || "info").toLowerCase();
          const lv: "info" | "warn" | "error" | "debug" =
            raw.startsWith("err")
              ? "error"
              : raw.startsWith("warn")
              ? "warn"
              : raw.startsWith("deb")
              ? "debug"
              : "info";
          onLog(lv, String(d.payload || ""));
        } catch {
          // ignore
        }
      };
      ws.onclose = () => {
        if (!closed) retryTimer = window.setTimeout(open, 2000);
      };
      ws.onerror = () => {
        ws?.close();
      };
    } catch {
      if (!closed) retryTimer = window.setTimeout(open, 2000);
    }
  };

  open();
  return () => {
    closed = true;
    if (retryTimer) window.clearTimeout(retryTimer);
    if (ws && ws.readyState <= WebSocket.OPEN) ws.close();
  };
}

export function connectMihomoMemory(
  baseUrl: string,
  secret: string,
  onTick: (inuseBytes: number) => void
): () => void {
  const wsBase = baseUrl.replace(/^http/, "ws");
  const url = `${wsBase}/memory${secret ? `?token=${encodeURIComponent(secret)}` : ""}`;
  let ws: WebSocket | null = null;
  let closed = false;
  let retryTimer = 0;

  const open = () => {
    if (closed) return;
    try {
      ws = new WebSocket(url);
      ws.onmessage = (ev) => {
        try {
          const d = JSON.parse(ev.data);
          onTick(Number(d.inuse) || 0);
        } catch {
          // ignore
        }
      };
      ws.onclose = () => {
        if (!closed) retryTimer = window.setTimeout(open, 2500);
      };
      ws.onerror = () => {
        ws?.close();
      };
    } catch {
      if (!closed) retryTimer = window.setTimeout(open, 2500);
    }
  };

  open();
  return () => {
    closed = true;
    if (retryTimer) window.clearTimeout(retryTimer);
    if (ws && ws.readyState <= WebSocket.OPEN) ws.close();
  };
}

export async function setTraySpeed(title: string) {
  if (isTauriEnv()) await invoke("set_tray_speed", { title });
}

export interface TrayMenuPayload {
  mode: string;
  sysproxy: boolean;
  tun: boolean;
  groupName?: string | null;
  currentNode?: string | null;
  nodes: string[];
}

export async function syncTrayMenu(state: TrayMenuPayload) {
  if (isTauriEnv()) await invoke("sync_tray_menu", { state });
}
