import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  activateProfile,
  appendNodesToProfile,
  checkAndRestoreSavedNetwork,
  closeMihomoConnection,
  connectMihomoLogs,
  connectMihomoMemory,
  connectMihomoTraffic,
  copyToClipboard,
  deleteProfile,
  deleteSavedNetwork,
  fetchMihomoConnections,
  fetchMihomoProviders,
  fetchMihomoProxies,
  fetchMihomoRules,
  forceRepairNetwork,
  forceResetNetwork,
  getAppState,
  importSubscription,
  inspectIpHealth,
  installTunHelper,
  isTauriEnv,
  removeNodeFromProfile,
  setTraySpeed,
  syncTrayMenu,
  probeSites,
  readProfileYaml,
  refreshSubscription,
  renameSavedNetwork,
  runFullIpAudit,
  saveCurrentNetwork,
  saveProfileYaml,
  saveSelectedProxy,
  selectMihomoProxy,
  selectSavedNetwork,
  setConfigLocked,
  setNetworkLock,
  showMainWindow,
  startCore,
  stopCore,
  testMihomoDelay,
  toggleDisabledProxy,
  toggleOverride,
  uninstallTunHelper,
  updateGeoDatabases,
  updateMihomoProvider,
  updateProfileMeta,
  updateSettings,
  checkAppUpdate,
} from "./api/backend";
import { AmbientBg } from "./components/AmbientBg";
import { OverlayScrollbar } from "./components/OverlayScrollbar";
import {
  EditProfileModal,
  ImportSubModal,
  SaveNetworkModal,
  TunHelperModal,
  YamlEditorModal,
} from "./components/Modals";
import { BottomNav, SideDock, TopCapsuleBar, TopStrip, visibleNavItems } from "./components/TopNav";
import {
  DEMO_GROUPS,
  DEMO_HOSTS,
  DEMO_NODES,
  DEMO_PROCS_HTTP,
  DEMO_PROCS_TUN,
  DEMO_RULES,
  DEMO_SITES,
  FALLBACK_SNAPSHOT,
} from "./mock";
import { Connections } from "./pages/Connections";
import { Dashboard } from "./pages/Dashboard";
import { IpCheck } from "./pages/IpCheck";
import { Logs } from "./pages/Logs";
import { Profiles } from "./pages/Profiles";
import { Proxies } from "./pages/Proxies";
import { Rules } from "./pages/Rules";
import { Settings } from "./pages/Settings";
import type {
  AppSettings,
  AppStateSnapshot,
  ConnectionItem,
  FullIpAuditReport,
  GuardStage,
  IpHealthReport,
  LogEntry,
  NetworkGuardResult,
  NetworkLockEvent,
  PageKey,
  ProfileItem,
  ProviderInfo,
  ProxyGroup,
  ProxyMode,
  ProxyNode,
  RuleItem,
  SiteLatency,
  UpdateInfo,
} from "./types";
import { findNode, formatBytes, modeName, resolveChain } from "./utils";

let logSeq = 1;
let connSeq = 1;

export default function App() {
  const [page, setPage] = useState<PageKey>("dash");
  const [snap, setSnap] = useState<AppStateSnapshot>(FALLBACK_SNAPSHOT);
  const [demoRunning, setDemoRunning] = useState(true);
  const [groups, setGroups] = useState<ProxyGroup[]>(DEMO_GROUPS);
  const [nodes, setNodes] = useState<ProxyNode[]>(DEMO_NODES);
  const [rules, setRules] = useState<RuleItem[]>(DEMO_RULES);
  const [connections, setConnections] = useState<ConnectionItem[]>([]);
  const [closedConnections, setClosedConnections] = useState<ConnectionItem[]>([]);
  const [coreMemoryBytes, setCoreMemoryBytes] = useState(0);
  const prevConnsRef = useRef<ConnectionItem[]>([]);
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [sites, setSites] = useState<SiteLatency[]>(DEMO_SITES);
  const [ipHealth, setIpHealth] = useState<IpHealthReport | null>(null);
  const [fullAudit, setFullAudit] = useState<FullIpAuditReport | null>(null);
  const [auditingIp, setAuditingIp] = useState(false);
  const [probingSites, setProbingSites] = useState(false);

  const [upSpeed, setUpSpeed] = useState(0);
  const [dnSpeed, setDnSpeed] = useState(0);
  const [totalUp, setTotalUp] = useState(0);
  const [totalDn, setTotalDn] = useState(0);
  const [history, setHistory] = useState<[number, number][]>(() =>
    Array.from({ length: 60 }, () => [0, 0])
  );

  const [testingMap, setTestingMap] = useState<Record<string, boolean>>({});
  const [importOpen, setImportOpen] = useState(false);
  const [importMode, setImportMode] = useState<"new" | "append">("new");
  const [importTargetId, setImportTargetId] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);
  const [refreshingId, setRefreshingId] = useState<string | null>(null);
  const [tunModalOpen, setTunModalOpen] = useState(false);
  const [authorizingTun, setAuthorizingTun] = useState(false);
  const [editorProfile, setEditorProfile] = useState<{
    id: string;
    name: string;
    content: string;
  } | null>(null);
  const [savingYaml, setSavingYaml] = useState(false);
  const [yamlError, setYamlError] = useState<string | null>(null);
  const [updatingGeo, setUpdatingGeo] = useState(false);
  const [coreTransition, setCoreTransition] = useState<"idle" | "starting" | "stopping">("idle");
  const [busySwitches, setBusySwitches] = useState<Record<string, boolean>>({});
  const [repairing, setRepairing] = useState(false);
  const [resetting, setResetting] = useState(false);
  const [savingNetwork, setSavingNetwork] = useState(false);
  const [savedJustNow, setSavedJustNow] = useState(false);
  const [guardBusy, setGuardBusy] = useState(false);
  const [guardStage, setGuardStage] = useState<GuardStage>("idle");
  const [guardResult, setGuardResult] = useState<NetworkGuardResult | null>(null);
  const [lockingNetwork, setLockingNetwork] = useState(false);
  const [lastLockEvent, setLastLockEvent] = useState<NetworkLockEvent | null>(null);
  const [saveNetModalOpen, setSaveNetModalOpen] = useState(false);
  const [editingMetaProfile, setEditingMetaProfile] = useState<ProfileItem | null>(null);
  const [savingProfileMeta, setSavingProfileMeta] = useState(false);
  const [providers, setProviders] = useState<ProviderInfo[]>([]);
  const [refreshingProvider, setRefreshingProvider] = useState<string | null>(null);
  const [detectedUpdate, setDetectedUpdate] = useState<UpdateInfo | null>(null);
  const [toastMsg, setToastMsg] = useState<string | null>(null);
  const toastTimer = useRef<number | null>(null);
  const mainScrollRef = useRef<HTMLElement | null>(null);

  const isDemo = snap.settings.demoMode || !snap.core.binaryFound;
  const running = isDemo ? demoRunning : snap.core.running;

  const toast = useCallback((msg: string, durationMs = 2400) => {
    setToastMsg(msg);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToastMsg(null), durationMs);
  }, []);

  const pushLog = useCallback(
    (level: LogEntry["level"], message: string) => {
      const time = new Date().toTimeString().slice(0, 8);
      setLogs((prev) => [
        ...prev.slice(-240),
        { id: logSeq++, time, level, message },
      ]);
    },
    []
  );

  useEffect(() => {
    if (snap.core.platform !== "macos") return;
    const title = snap.settings.showSpeedInTray && snap.core.running && !isDemo
      ? "↓ " + formatBytes(dnSpeed) + "/s ↑ " + formatBytes(upSpeed) + "/s" : "";
    void setTraySpeed(title).catch(() => {});
  }, [dnSpeed, upSpeed, snap.core.running, snap.core.platform, snap.settings.showSpeedInTray, isDemo]);

  const updateActiveConnections = useCallback((nextList: ConnectionItem[]) => {
    const prev = prevConnsRef.current;
    if (prev.length > 0) {
      const nextIds = new Set(nextList.map((c) => c.id));
      const newlyClosed = prev.filter((c) => !nextIds.has(c.id));
      if (newlyClosed.length > 0) {
        const closedAt = new Date().toTimeString().slice(0, 8);
        setClosedConnections((old) => [
          ...newlyClosed.map((c) => ({ ...c, closedAt })),
          ...old,
        ].slice(0, 200));
      }
    }
    prevConnsRef.current = nextList;
    setConnections(nextList);
  }, []);

  const syncFromCore = useCallback(async (s: AppStateSnapshot) => {
    if (!s.core.running) return;
    const [p, r, c] = await Promise.all([
      fetchMihomoProxies(s.core.controllerUrl, s.core.controllerSecret),
      fetchMihomoRules(s.core.controllerUrl, s.core.controllerSecret),
      fetchMihomoConnections(s.core.controllerUrl, s.core.controllerSecret),
    ]);
    if (p && p.groups.length > 0) {
      // Preserve exact YAML group order from activeGroups (mihomo JSON map sorts keys alphabetically!)
      const order = new Map(
        (s.activeGroups || []).map((g, idx) => [g.name, idx])
      );
      const sortedGroups = [...p.groups].sort((a, b) => {
        const ia = order.has(a.name) ? order.get(a.name)! : 999;
        const ib = order.has(b.name) ? order.get(b.name)! : 999;
        if (ia !== ib) return ia - ib;
        if (a.type === "Selector" && b.type !== "Selector") return -1;
        if (b.type === "Selector" && a.type !== "Selector") return 1;
        return a.name.localeCompare(b.name);
      });
      const global = sortedGroups.find(g => g.name === "GLOBAL");
      const ordinary = sortedGroups.filter(g => g.name !== "GLOBAL");
      setGroups(s.settings.mode === "global" && global ? [global, ...ordinary] : ordinary);
      setNodes(p.nodes);
    }
    if (r && r.length > 0) setRules(r);
    if (c) {
      updateActiveConnections(c.connections);
      setTotalDn(c.downloadTotal);
      setTotalUp(c.uploadTotal);
    }
    void fetchMihomoProviders(s.core.controllerUrl, s.core.controllerSecret).then(
      (list) => setProviders(list)
    );
  }, [updateActiveConnections]);

  // Block default WebView context menu (Reload / Inspect Element) outside editable text fields
  useEffect(() => {
    const onContextMenu = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.isContentEditable)
      ) {
        return;
      }
      e.preventDefault();
    };
    window.addEventListener("contextmenu", onContextMenu);
    return () => window.removeEventListener("contextmenu", onContextMenu);
  }, []);

  // Smoothly dismiss the native HTML boot splash once mounted (never block window reveal on rAF)
  useEffect(() => {
    void showMainWindow().catch(() => {});
    let raf2 = 0;
    let rmTimer = 0;
    const dismissSplash = () => {
      const splash = document.getElementById("boot-splash");
      if (splash && !splash.classList.contains("hide")) {
        splash.classList.add("hide");
        rmTimer = window.setTimeout(() => splash.remove(), 260);
      }
    };
    const raf1 = requestAnimationFrame(() => {
      raf2 = requestAnimationFrame(dismissSplash);
    });
    const fallbackTimer = window.setTimeout(dismissSplash, 220);
    return () => {
      cancelAnimationFrame(raf1);
      if (raf2) cancelAnimationFrame(raf2);
      window.clearTimeout(fallbackTimer);
      if (rmTimer) window.clearTimeout(rmTimer);
    };
  }, []);

  const showIpCheckTab = snap.settings.showIpCheckTab !== false;

  // If user disables the IP Check tab while viewing it, return smoothly to Overview
  useEffect(() => {
    if (!showIpCheckTab && page === "ipcheck") {
      setPage("dash");
    }
  }, [page, showIpCheckTab]);

  // Keyboard shortcuts: Cmd/Ctrl + 1..8 switch tabs, Esc closes modals
  useEffect(() => {
    const pages: PageKey[] = visibleNavItems(showIpCheckTab).map((x) => x.key);
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setImportOpen(false);
        setTunModalOpen(false);
        setEditorProfile(null);
        setSaveNetModalOpen(false);
        setEditingMetaProfile(null);
        return;
      }
      if ((e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey) {
        const idx = Number(e.key) - 1;
        if (idx >= 0 && idx < pages.length) {
          e.preventDefault();
          setPage(pages[idx]);
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [showIpCheckTab]);

  const applySnapshot = useCallback((s: AppStateSnapshot) => {
    setSnap(s);
    if (!s.core.running) {
      prevConnsRef.current = [];
      setConnections([]);
      setCoreMemoryBytes(0);
      setIpHealth(null);
    }
    const demo = s.settings.demoMode || !s.core.binaryFound;
    if (demo) {
      setGroups(DEMO_GROUPS);
      setNodes(DEMO_NODES);
      setRules(DEMO_RULES);
      setSites(DEMO_SITES);
    } else {
      setGroups(s.activeGroups || []);
      setNodes(s.activeNodes || []);
      setRules(s.activeRules || []);
      setSites((prev) =>
        prev.some((x) => x.delayMs !== null && prev === DEMO_SITES)
          ? DEMO_SITES.map((x) => ({ ...x, delayMs: null }))
          : prev
      );
    }
  }, []);

  // Load initial state from Tauri backend
  useEffect(() => {
    getAppState()
      .then((s) => {
        applySnapshot(s);
        if (s.core.running && !s.settings.demoMode) void syncFromCore(s);
        if (s.core.tunHelperNeedsUpdate) {
          toast("检测到内核已更新，请到「设置」点击更新特权服务以确保 TUN 正常", 5200);
        }
      })
      .catch((err) => toast(String(err)));
  }, [applySnapshot, syncFromCore, toast]);

  // Track OS color scheme for "system" theme mode
  const [osLight, setOsLight] = useState(
    () => window.matchMedia("(prefers-color-scheme: light)").matches
  );
  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: light)");
    const onChange = (e: MediaQueryListEvent) => setOsLight(e.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  // Sync theme, icon & language to localStorage so the frame-0 boot splash matches next launch
  useEffect(() => {
    try {
      localStorage.setItem("weclash-theme", snap.settings.theme);
      localStorage.setItem("weclash-icon", snap.settings.appIcon || "auto");
      localStorage.setItem("weclash-lang", snap.settings.language || "en");
    } catch {
      // ignore
    }
  }, [snap.settings.theme, snap.settings.appIcon, snap.settings.language]);

  const currentProfiles = useRef(snap.profiles);
  currentProfiles.current = snap.profiles;

  // Subscription auto-refresh runs in the Rust backend (due-based, works
  // from the tray); here we only react to its completion event.
  useEffect(() => {
    if (!isTauriEnv()) return;
    let unlisten: (() => void) | undefined;
    listen<number>("profiles-auto-updated", (ev) => {
      pushLog("info", `订阅已自动更新（${ev.payload} 个）`);
      void getAppState()
        .then(async (s) => {
          applySnapshot(s);
          if (s.core.running && !s.settings.demoMode) await syncFromCore(s);
        })
        .catch(() => {});
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [applySnapshot, pushLog, syncFromCore]);

  // Check GitHub Releases (MikoYeah/WeClash) on startup and every 4 hours while running.
  useEffect(() => {
    if (!isTauriEnv() || snap.settings.autoCheckUpdate === false) return;
    let notifiedVersion = "";
    const runCheck = () => {
      checkAppUpdate()
        .then((info) => {
          setDetectedUpdate(info);
          if (info.hasUpdate && info.latest !== notifiedVersion) {
            notifiedVersion = info.latest;
            toast(`发现新版本 v${info.latest}，到「设置」一键更新`, 5200);
          }
        })
        .catch(() => {});
    };
    const bootTimer = window.setTimeout(runCheck, 4000);
    const intervalId = window.setInterval(runCheck, 4 * 60 * 60 * 1000);
    return () => {
      window.clearTimeout(bootTimer);
      window.clearInterval(intervalId);
    };
  }, [snap.settings.autoCheckUpdate, toast]);

  // Apply theme class
  const resolvedTheme =
    snap.settings.theme === "system"
      ? osLight
        ? "light"
        : "dark"
      : snap.settings.theme;

  const applySettings = useCallback(
    async (next: AppSettings) => {

      try {
        const updated = await updateSettings(next);
        applySnapshot(updated);
        if (updated.core.running && !updated.settings.demoMode) await syncFromCore(updated);
        return true;
      } catch (e: any) {
        toast(String(e));
        const current = await getAppState();
        applySnapshot(current);
        if (current.core.running) await syncFromCore(current);
        return false;
      }
    },
    [applySnapshot, syncFromCore, toast]
  );

  const guardConfigLocked = useCallback(() => {
    if (snap.settings.configLocked) {
      toast("当前已开启「防误触锁」，请先在概览页左上角解锁后再变更", 2800);
      return true;
    }
    return false;
  }, [snap.settings.configLocked, toast]);

  const withBusySwitch = useCallback(async (key: string, fn: () => Promise<void>) => {
    setBusySwitches((prev) => ({ ...prev, [key]: true }));
    try {
      await fn();
    } finally {
      setBusySwitches((prev) => {
        const next = { ...prev };
        delete next[key];
        return next;
      });
    }
  }, []);

  const handleToggleRunning = useCallback(async () => {
    if (coreTransition !== "idle") return;
    if (running && guardConfigLocked()) return;
    setCoreTransition(running ? "stopping" : "starting");
    try {
      if (isDemo) {
        await new Promise((r) => setTimeout(r, 380));
        setDemoRunning((v) => {
          const next = !v;
          toast(next ? "演示代理已开启" : "演示代理已关闭");
          return next;
        });
        return;
      }
      const updated = snap.core.running ? await stopCore() : await startCore();
      applySnapshot(updated);
      toast(updated.core.running ? "mihomo 内核已启动" : "mihomo 内核已停止");
      if (updated.core.running) {
        // Replay persisted proxy selections to mihomo immediately after boot
        const saved = updated.settings.selectedProxies || {};
        for (const [grp, node] of Object.entries(saved)) {
          await selectMihomoProxy(
            updated.core.controllerUrl,
            updated.core.controllerSecret,
            grp,
            node
          );
        }
        await syncFromCore(updated);
        setTimeout(() => void syncFromCore(updated), 800);
        setTimeout(() => {
          if (isTauriEnv()) {
            void probeSites().then((res) => {
              if (res.length) setSites(res);
            });
          }
        }, 1200);
      }
    } catch (e: any) {
      toast(String(e));
    } finally {
      setCoreTransition("idle");
    }
  }, [applySnapshot, coreTransition, guardConfigLocked, isDemo, running, snap.core.running, syncFromCore, toast]);

  const handleToggleDemoMode = useCallback(async () => {
    if (!snap.core.binaryFound) {
      toast("未检测到 mihomo 内核，安装内核后即可关闭演示模式");
      return;
    }
    const nextDemo = !snap.settings.demoMode;
    setConnections([]);
    setLogs([]);
    setUpSpeed(0);
    setDnSpeed(0);
    setHistory(Array.from({ length: 60 }, () => [0, 0]));
    if (nextDemo) {
      setGroups(DEMO_GROUPS);
      setNodes(DEMO_NODES);
      setRules(DEMO_RULES);
      setDemoRunning(true);
    }
    const updated = await updateSettings({ ...snap.settings, demoMode: nextDemo, sysproxy: false, tun: {...snap.settings.tun, enable: false} }).catch((err) => {toast(String(err)); return null;});
    if (!updated) return;
    applySnapshot(updated);
    toast(
      nextDemo
        ? "已进入演示模式（已自动停止真实内核与系统代理）"
        : "已退出演示模式，点击概览页电源按钮启动真实内核"
    );
  }, [applySnapshot, snap.core.binaryFound, snap.settings, toast]);

  const handleToggleConfigLock = useCallback(async () => {
    const next = !snap.settings.configLocked;
    try {
      const updated = await setConfigLocked(next);
      applySnapshot(updated);
      toast(
        next
          ? "已开启防误触锁：电源关闭、模式、节点、开关、订阅与规则均已锁定"
          : "已解除防误触锁，可自由修改配置",
        3000
      );
    } catch (e: any) {
      toast(String(e));
    }
  }, [applySnapshot, snap.settings.configLocked, toast]);

  const handleModeChange = useCallback(async (m: ProxyMode) => {
    if (guardConfigLocked() || busySwitches.mode) return;
    await withBusySwitch(`mode:${m}`, async () => {
      if (await applySettings({ ...snap.settings, mode: m })) toast("切换为" + modeName(m) + "模式");
    });
  }, [applySettings, busySwitches.mode, guardConfigLocked, snap.settings, toast, withBusySwitch]);

  const handleToggleSysproxy = useCallback(async () => {
    if (guardConfigLocked() || busySwitches.sysproxy) return;
    const next = !snap.settings.sysproxy;
    await withBusySwitch("sysproxy", async () => {
      if (await applySettings({ ...snap.settings, sysproxy: next })) toast(next ? "系统代理已开启" : "系统代理已关闭");
    });
  }, [applySettings, busySwitches.sysproxy, guardConfigLocked, snap.settings, toast, withBusySwitch]);

  const handleToggleTun = useCallback(async () => {
    if (guardConfigLocked() || busySwitches.tun) return;
    const next = !snap.settings.tun.enable;
    if (next && !snap.core.tunHelperInstalled) {
      setTunModalOpen(true);
      return;
    }
    await withBusySwitch("tun", async () => {
      if (await applySettings({ ...snap.settings, tun: { ...snap.settings.tun, enable: next } })) {
        toast(next ? "TUN 已开启" : "TUN 已关闭");
      }
    });
  }, [applySettings, busySwitches.tun, guardConfigLocked, snap.core.tunHelperInstalled, snap.settings, toast, withBusySwitch]);

  const handleAuthorizeTun = useCallback(
    async (enableAfter: boolean) => {
      setAuthorizingTun(true);
      try {
        if (isDemo) {
          setSnap((prev) => ({
            ...prev,
            core: { ...prev.core, tunHelperInstalled: true },
            settings: enableAfter
              ? { ...prev.settings, tun: { ...prev.settings.tun, enable: true } }
              : prev.settings,
          }));
          setTunModalOpen(false);
          toast(
            enableAfter
              ? `演示模式：TUN (${snap.settings.tun.device}) 已开启`
              : "演示模式：特权服务已标记安装"
          );
          return;
        }
        const updated = await installTunHelper();
        setSnap(updated);
        setTunModalOpen(false);
        if (enableAfter) {
          const nextSettings: AppSettings = {
            ...updated.settings,
            tun: { ...updated.settings.tun, enable: true },
          };
          if (await applySettings(nextSettings)) toast("TUN 已开启");
        } else {
          toast("已启用 TUN 设置，启动时按需授权");
        }
      } catch (e: any) {
        toast(String(e));
      } finally {
        setAuthorizingTun(false);
      }
    },
    [isDemo, applySettings, snap.settings.tun.device, toast]
  );

  const handleUninstallHelper = useCallback(async () => {
    try {
      const updated = await uninstallTunHelper();
      applySnapshot(updated);
      await syncFromCore(updated);
      toast("已关闭 TUN 并移除授权设置");
    } catch (e: any) {
      toast(String(e));
    }
  }, [applySnapshot, syncFromCore, toast]);

  const handleCopyTerminal = useCallback(async () => {
    const p = snap.settings.mixedPort;
    const cmd = `export https_proxy=http://127.0.0.1:${p} http_proxy=http://127.0.0.1:${p} all_proxy=socks5://127.0.0.1:${p}`;
    await copyToClipboard(cmd);
    toast(`已复制终端代理命令 (端口 ${p})`);
  }, [snap.settings.mixedPort, toast]);

  const handleForceRepair = useCallback(async () => {
    if (repairing) return;
    if (isDemo) {
      toast("当前处于演示模式，请先关闭演示模式后再执行强制修复", 3200);
      return;
    }
    setRepairing(true);
    try {
      const res = await forceRepairNetwork();
      applySnapshot(res.snapshot);
      if (res.snapshot.core.running) {
        const saved = res.snapshot.settings.selectedProxies || {};
        for (const [grp, node] of Object.entries(saved)) {
          await selectMihomoProxy(
            res.snapshot.core.controllerUrl,
            res.snapshot.core.controllerSecret,
            grp,
            node
          );
        }
        await syncFromCore(res.snapshot);
        setTimeout(() => void syncFromCore(res.snapshot), 700);
      }
      pushLog("info", `[Repair] ${res.summary}`);
      toast(res.summary, 4200);
    } catch (e: any) {
      const msg = String(e);
      pushLog("error", `[Repair] ${msg}`);
      toast(`修复失败：${msg}`, 4200);
    } finally {
      setRepairing(false);
    }
  }, [applySnapshot, isDemo, pushLog, repairing, syncFromCore, toast]);

  const handleForceReset = useCallback(async () => {
    if (resetting) return;
    setResetting(true);
    try {
      const res = await forceResetNetwork();
      applySnapshot(res.snapshot);
      setConnections([]);
      setUpSpeed(0);
      setDnSpeed(0);
      pushLog("info", `[Reset] ${res.summary}`);
      toast(res.summary, 4200);
    } catch (e: any) {
      const msg = String(e);
      pushLog("error", `[Reset] ${msg}`);
      toast(`还原失败：${msg}`, 4200);
    } finally {
      setResetting(false);
    }
  }, [applySnapshot, pushLog, resetting, toast]);

  const handleSaveCurrentNetwork = useCallback(
    async (name?: string, overwriteId?: string) => {
      if (savingNetwork) return;
      setSavingNetwork(true);
      try {
        const updated = await saveCurrentNetwork(name, overwriteId);
        applySnapshot(updated);
        setSaveNetModalOpen(false);
        setSavedJustNow(true);
        window.setTimeout(() => setSavedJustNow(false), 1800);
        toast(
          overwriteId
            ? `已覆写更新常用网络：${updated.savedNetwork?.name || ""}`
            : `已保存常用网络「${updated.savedNetwork?.name || ""}」`,
          3400
        );
      } catch (e: any) {
        toast(`保存常用网络失败：${String(e)}`, 3600);
      } finally {
        setSavingNetwork(false);
      }
    },
    [applySnapshot, savingNetwork, toast]
  );

  const handleSelectSavedNetwork = useCallback(
    async (id: string) => {
      try {
        const updated = await selectSavedNetwork(id);
        applySnapshot(updated);
        toast(`已将「${updated.savedNetwork?.name || ""}」设为当前守护目标`);
      } catch (e: any) {
        toast(String(e));
      }
    },
    [applySnapshot, toast]
  );

  const handleRenameSavedNetwork = useCallback(
    async (id: string, name: string) => {
      const trimmed = name.trim();
      if (!trimmed) {
        toast("名称不能为空");
        return;
      }
      try {
        const updated = await renameSavedNetwork(id, trimmed);
        applySnapshot(updated);
        toast(`已重命名为「${trimmed}」`);
      } catch (e: any) {
        toast(String(e));
      }
    },
    [applySnapshot, toast]
  );

  const handleDeleteSavedNetwork = useCallback(
    async (id: string) => {
      try {
        const updated = await deleteSavedNetwork(id);
        applySnapshot(updated);
        toast("已删除该常用网络快照");
      } catch (e: any) {
        toast(String(e));
      }
    },
    [applySnapshot, toast]
  );

  const runNetworkGuardCheck = useCallback(
    async (force = false, targetId?: string) => {
      if (guardBusy) return;
      if (!targetId && !snap.savedNetwork) {
        toast("请先点击「保存当前网络」存一份常用网络", 3200);
        return;
      }
      setGuardBusy(true);
      setGuardStage("checking");
      try {
        const res = await checkAndRestoreSavedNetwork(force, targetId);
        setGuardResult(res);
        applySnapshot(res.snapshot);
        if (res.restored && res.snapshot.core.running) {
          const saved = res.snapshot.settings.selectedProxies || {};
          for (const [grp, node] of Object.entries(saved)) {
            await selectMihomoProxy(
              res.snapshot.core.controllerUrl,
              res.snapshot.core.controllerSecret,
              grp,
              node
            );
          }
          await syncFromCore(res.snapshot);
          setTimeout(() => void syncFromCore(res.snapshot), 700);
        }
        pushLog("info", `[Guard] ${res.summary}`);
        toast(res.summary, 4200);
      } catch (e: any) {
        const msg = String(e);
        pushLog("error", `[Guard] ${msg}`);
        toast(`常用网络恢复失败：${msg}`, 4200);
      } finally {
        setGuardStage("done");
        setGuardBusy(false);
      }
    },
    [applySnapshot, guardBusy, pushLog, snap.savedNetwork, syncFromCore, toast]
  );

  const handleToggleNetworkGuard = useCallback(async () => {
    if (guardBusy) return;
    const next = !snap.settings.networkGuardEnabled;
    if (next && !snap.savedNetwork) {
      toast("请先点击「保存当前网络」存一份常用网络", 3200);
      return;
    }
    setSnap((prev) => ({
      ...prev,
      settings: { ...prev.settings, networkGuardEnabled: next },
    }));
    if (next) {
      void updateSettings({ ...snap.settings, networkGuardEnabled: true }).catch(() => {});
      await runNetworkGuardCheck(false);
    } else {
      void applySettings({ ...snap.settings, networkGuardEnabled: false });
      toast("已关闭常用网络守护");
    }
  }, [applySettings, guardBusy, runNetworkGuardCheck, snap.savedNetwork, snap.settings, toast]);

  const handleToggleNetworkLock = useCallback(async () => {
    if (lockingNetwork) return;
    const next = !snap.settings.networkLockEnabled;
    if (next && !snap.savedNetwork) {
      toast("请先点击「保存当前网络」存一份常用网络再锁定", 3200);
      return;
    }
    setLockingNetwork(true);
    try {
      const updated = await setNetworkLock(next);
      applySnapshot(updated);
      toast(
        next
          ? "已锁定常用网络：后台每 4 秒防篡改守护中"
          : "已解除网络锁定",
        3200
      );
    } catch (e: any) {
      toast(String(e), 3600);
    } finally {
      setLockingNetwork(false);
    }
  }, [applySnapshot, lockingNetwork, snap.savedNetwork, snap.settings.networkLockEnabled, toast]);

  // Listen to real-time backend stage progress for the animated Network Guard loader & Lock Watcher
  useEffect(() => {
    if (!isTauriEnv()) return;
    let unlistenStage: (() => void) | undefined;
    let unlistenLock: (() => void) | undefined;
    listen<string>("network-guard-stage", (ev) => {
      setGuardStage(ev.payload as GuardStage);
    }).then((fn) => {
      unlistenStage = fn;
    });
    listen<NetworkLockEvent>("network-lock-healed", (ev) => {
      setLastLockEvent(ev.payload);
      setSnap((prev) => ({ ...prev, lockHealCount: ev.payload.healCount }));
      pushLog("warn", `[Lock] ${ev.payload.healedAt} ${ev.payload.reason}`);
      void getAppState().then((s) => applySnapshot(s)).catch(() => {});
    }).then((fn) => {
      unlistenLock = fn;
    });
    return () => {
      if (unlistenStage) unlistenStage();
      if (unlistenLock) unlistenLock();
    };
  }, [applySnapshot, pushLog]);

  const handleSelectProxyRef = useRef<(groupName: string, nodeName: string) => Promise<void>>(
    async () => {}
  );

  // Listen to native macOS/Win/Linux tray actions
  useEffect(() => {
    if (!isTauriEnv()) return;
    let unlisten: (() => void) | undefined;
    listen<string>("tray-action", (ev) => {
      const act = ev.payload;
      if (act.startsWith("select_proxy\x1f")) {
        const [, grp, node] = act.split("\x1f");
        if (grp && node) void handleSelectProxyRef.current(grp, node);
      } else if (act === "mode:rule") handleModeChange("rule");
      else if (act === "mode:global") handleModeChange("global");
      else if (act === "mode:direct") handleModeChange("direct");
      else if (act === "toggle_sysproxy") handleToggleSysproxy();
      else if (act === "toggle_tun") handleToggleTun();
      else if (act === "repair_network") void handleForceRepair();
      else if (act === "reset_network") void handleForceReset();
      else if (act === "copy_env") void handleCopyTerminal();
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [
    handleCopyTerminal,
    handleForceRepair,
    handleForceReset,
    handleModeChange,
    handleToggleSysproxy,
    handleToggleTun,
  ]);

  // Real mihomo WebSocket streams for live traffic, memory & logs when core is running
  useEffect(() => {
    if (!snap.core.running) {
      setCoreMemoryBytes(0);
      return;
    }
    const stopTraffic = connectMihomoTraffic(
      snap.core.controllerUrl,
      snap.core.controllerSecret,
      (up, down) => {
        setUpSpeed(up);
        setDnSpeed(down);

        setHistory((h) => [...h.slice(1), [up, down]]);
      }
    );
    const stopMemory = connectMihomoMemory(
      snap.core.controllerUrl,
      snap.core.controllerSecret,
      (inuse) => setCoreMemoryBytes(inuse)
    );
    const stopLogs = connectMihomoLogs(
      snap.core.controllerUrl,
      snap.core.controllerSecret,
      (lv, msg) => pushLog(lv, msg)
    );
    return () => {
      stopTraffic();
      stopMemory();
      stopLogs();
    };
  }, [
    pushLog,
    snap.core.controllerSecret,
    snap.core.controllerUrl,
    snap.core.running,
  ]);

  // Live polling (mihomo WS/REST when core is running, or smooth demo simulation)
  useEffect(() => {
    const timer = window.setInterval(async () => {
      if (!running) {
        setUpSpeed(0);
        setDnSpeed(0);
        setHistory((h) => [...h.slice(1), [0, 0]]);
        return;
      }

      if (snap.core.running) {
        const c = await fetchMihomoConnections(
          snap.core.controllerUrl,
          snap.core.controllerSecret
        );
        if (c) {
          updateActiveConnections(c.connections);
          setTotalDn(c.downloadTotal);
          setTotalUp(c.uploadTotal);
        } else {
          const current = await getAppState().catch((e) => { toast(String(e)); return null; });
          if (current && !current.core.running) {
            applySnapshot(current);
            toast("内核已退出，请检查日志");
          }
        }
        return;
      }

      // Demo simulation tick
      const burst = Math.random() < 0.14 ? 5 : 1;
      const dn = Math.random() * 750e3 * burst + 40e3;
      const up = Math.random() * 110e3 + 8e3;
      setUpSpeed(up);
      setDnSpeed(dn);
      setTotalUp((v) => v + up);
      setTotalDn((v) => v + dn);
      setHistory((h) => [...h.slice(1), [up, dn]]);

      setCoreMemoryBytes(34 * 1024 * 1024 + Math.round(Math.random() * 6 * 1024 * 1024));
      const prevDemo = prevConnsRef.current;
      let next = prevDemo.map((c) => {
        const dSpd = Math.random() * 180e3;
        const uSpd = Math.random() * 22e3;
        return {
          ...c,
          elapsedSec: c.elapsedSec + 1,
          downloadSpeed: dSpd,
          uploadSpeed: uSpd,
          downloadTotal: (c.downloadTotal || 0) + dSpd,
          uploadTotal: (c.uploadTotal || 0) + uSpd,
        };
      });
      if (next.length < 12 && Math.random() < 0.55) {
        const host =
          DEMO_HOSTS[Math.floor(Math.random() * DEMO_HOSTS.length)];
        const rule =
          rules.find((r) => r.payload && host.includes(r.payload)) ||
          rules[rules.length - 1];
        const grp = groups.find((g) => g.name === rule?.proxy);
        const chain = grp
          ? resolveChain(grp, groups).join(" → ")
          : rule?.proxy || "DIRECT";
        const isTun = snap.settings.tun.enable && Math.random() < 0.65;
        const procList = isTun ? DEMO_PROCS_TUN : DEMO_PROCS_HTTP;
        const dSpd = Math.random() * 150e3;
        const uSpd = Math.random() * 20e3;
        next.push({
          id: String(connSeq++),
          net: isTun ? "TUN" : "HTTP",
          host,
          process: procList[Math.floor(Math.random() * procList.length)],
          rule:
            rule && rule.payload
              ? `${rule.type}(${rule.payload})`
              : rule?.type || "MATCH",
          chain,
          downloadSpeed: dSpd,
          uploadSpeed: uSpd,
          downloadTotal: dSpd,
          uploadTotal: uSpd,
          elapsedSec: 0,
        });
        pushLog(
          "info",
          `[${isTun ? "TUN" : "TCP"}] ${
            isTun ? "198.18.0.1" : "127.0.0.1"
          }:${50000 + Math.floor(Math.random() * 9000)} --> ${host} using ${chain}`
        );
      }
      if (next.length > 0 && Math.random() < 0.2) {
        next.splice(Math.floor(Math.random() * next.length), 1);
      }
      updateActiveConnections(next);
    }, 1000);

    return () => window.clearInterval(timer);
  }, [
    groups,
    pushLog,
    rules,
    running,
    snap.core.controllerSecret,
    snap.core.controllerUrl,
    snap.core.running,
    snap.settings.tun.enable,
    updateActiveConnections,
  ]);

  const handleSelectProxy = async (groupName: string, nodeName: string) => {
    if (guardConfigLocked()) return;
    if (!isDemo) {
      if (snap.core.running && !await selectMihomoProxy(snap.core.controllerUrl, snap.core.controllerSecret, groupName, nodeName)) {
        toast("切换失败，请检查策略组与节点");
        await syncFromCore(snap);
        return;
      }
      try { await saveSelectedProxy(groupName, nodeName); }
      catch (error) { toast(String(error)); await syncFromCore(snap); return; }
    }
    setGroups((prev) =>
      prev.map((g) => (g.name === groupName ? { ...g, now: nodeName } : g))
    );
    setSnap((prev) => ({
      ...prev,
      settings: {
        ...prev.settings,
        selectedProxies: {
          ...(prev.settings.selectedProxies || {}),
          [groupName]: nodeName,
        },
      },
    }));
    toast(`${groupName} → ${nodeName}`);
  };
  handleSelectProxyRef.current = handleSelectProxy;

  const handleToggleDisableNode = useCallback(
    async (nodeName: string) => {
      if (guardConfigLocked()) return;
      try {
        const wasDisabled = (snap.settings.disabledProxies || []).includes(nodeName);
        if (isTauriEnv() && !isDemo) {
          const updated = await toggleDisabledProxy(nodeName);
          applySnapshot(updated);
          if (updated.core.running) {
            setTimeout(() => void syncFromCore(updated), 450);
          }
        } else {
          setSnap((prev) => {
            const cur = prev.settings.disabledProxies || [];
            const next = cur.includes(nodeName)
              ? cur.filter((x) => x !== nodeName)
              : [...cur, nodeName];
            return {
              ...prev,
              settings: { ...prev.settings, disabledProxies: next },
            };
          });
        }
        toast(
          wasDisabled
            ? `已重新启用节点：${nodeName}`
            : `已禁用节点：${nodeName}（自动选择与故障转移均不再选中）`,
          3200
        );
      } catch (e: any) {
        toast(`操作失败：${String(e)}`, 3600);
      }
    },
    [applySnapshot, isDemo, snap.settings.disabledProxies, syncFromCore, toast]
  );

  const handleTestGroup = async (group: ProxyGroup) => {
    if (!isDemo && !snap.core.running) {
      toast("请先点击电源按钮启动内核后再测速");
      return;
    }
    const targets = group.all.filter((name) => Boolean(findNode(name, nodes)));
    if (targets.length === 0) return;
    const nextMap: Record<string, boolean> = {};
    targets.forEach((n) => (nextMap[n] = true));
    setTestingMap((prev) => ({ ...prev, ...nextMap }));

    await Promise.all(
      targets.map(async (name, idx) => {
        let delay = -1;
        if (!isDemo && snap.core.running) {
          delay = await testMihomoDelay(
            snap.core.controllerUrl,
            snap.core.controllerSecret,
            name
          );
        } else {
          await new Promise((r) => setTimeout(r, 260 + idx * 90));
          delay =
            Math.random() < 0.06 ? -1 : Math.round(42 + Math.random() * 240);
        }
        setNodes((prev) =>
          prev.map((n) => (n.name === name ? { ...n, delay } : n))
        );
        setTestingMap((prev) => {
          const copy = { ...prev };
          delete copy[name];
          return copy;
        });
      })
    );
  };

  const handleRunFullIpAudit = useCallback(async (): Promise<FullIpAuditReport | null> => {
    if (auditingIp) return null;
    setAuditingIp(true);
    try {
      if (isTauriEnv() && !isDemo) {
        const res = await runFullIpAudit();
        if (res) {
          setFullAudit(res);
          toast(`全面体检完成 · AI 信任分 ${res.trustScore} (${res.trustLabel})`);
        }
        return res;
      }
      await new Promise((r) => setTimeout(r, 650));
      const demoRes: FullIpAuditReport = {
        checkedAt: new Date().toLocaleString("sv-SE"),
        domestic: {
          ip: "198.51.100.18",
          country: "中国",
          countryCode: "CN",
          region: "上海",
          city: "上海",
          isp: "中国电信",
          ok: true,
          note: "直连检测",
        },
        cloudflare: {
          ip: "203.0.113.42",
          country: "Japan",
          countryCode: "JP",
          region: "Tokyo",
          city: "Tokyo",
          isp: "NTT Communications",
          ok: true,
          note: "Cloudflare Trace",
        },
        claude: {
          ip: "203.0.113.42",
          country: "Japan",
          countryCode: "JP",
          region: "Tokyo",
          city: "Tokyo",
          isp: "NTT Communications",
          ok: true,
          note: "Claude Trace 实测",
        },
        trustScore: 98,
        trustLabel: "极度纯净",
        trustDesc: "该 IP 信誉极好，住宅/原生属性优异，高度适配 Claude / ChatGPT / Gemini",
        claudeSupported: true,
        openaiSupported: true,
        geminiSupported: true,
        ipTypeLabel: "家庭住宅 IP (ISP)",
        ipTypeTag: "residential",
        asn: "AS4713",
        isp: "NTT Communications",
        org: "OCN Residential Fiber",
        timezone: "Asia/Tokyo",
        security: {
          vpn: false,
          proxy: false,
          tor: false,
          crawler: false,
          abuser: false,
          datacenter: false,
          riskScore: 0,
        },
        services: [
          { name: "claude.ai", host: "claude.ai", delayMs: 84, status: "fast", note: "可达 (JP)" },
          { name: "anthropic.com", host: "api.anthropic.com", delayMs: 142, status: "fast", note: "HTTP 200" },
          { name: "chatgpt.com", host: "chatgpt.com", delayMs: 96, status: "fast", note: "可达 (JP)" },
          { name: "gemini.google.com", host: "gemini.google.com", delayMs: 88, status: "fast", note: "HTTP 200" },
          { name: "github.com", host: "github.com", delayMs: 112, status: "fast", note: "HTTP 200" },
          { name: "netflix.com", host: "netflix.com", delayMs: 158, status: "good", note: "HTTP 200" },
        ],
        officialStatuses: [
          { name: "Claude 官方服务", ok: true, label: "全部服务正常" },
          { name: "OpenAI 官方服务", ok: true, label: "全部服务正常" },
        ],
        dnsLeak: {
          status: "safe",
          label: "无国内泄露",
          dnsIp: "203.0.113.53",
          dnsGeo: "Japan - NTT Communications",
          dnsCountryCode: "JP",
          dnsIsp: "NTT Communications",
          note: "DNS 解析经由安全海外出口，未回落国内运营商 DNS",
        },
      };
      setFullAudit(demoRes);
      toast("演示体检完成");
      return demoRes;
    } catch (e: any) {
      toast(`体检失败：${String(e)}`);
      return null;
    } finally {
      setAuditingIp(false);
    }
  }, [auditingIp, isDemo, toast]);

  const handleProbeSites = async () => {
    setProbingSites(true);
    try {
      if (isTauriEnv() && !isDemo) {
        const report = await inspectIpHealth();
        if (report) {
          setIpHealth(report);
          if (report.services.length) setSites(report.services);
        } else {
          const res = await probeSites();
          if (res.length) setSites(res);
        }
      } else {
        await new Promise((r) => setTimeout(r, 450));
        setIpHealth({
          proxyIp: "43.251.184.7",
          country: "日本",
          countryCode: "JP",
          city: "东京",
          isp: "Residential Fiber",
          asn: "AS139341",
          isHosting: false,
          isProxy: false,
          ipTypeLabel: "原生住宅 IP",
          claudeScore: 96,
          claudeVerdict: "演示数据，仅展示连通性",
          directIp: "116.231.•••.18",
          directLocation: "中国 上海 电信",
          services: [
            { name: "Claude", url: "", delayMs: 142, status: "ok", note: "探测可达 (JP)" },
            { name: "ChatGPT", url: "", delayMs: 128, status: "ok", note: "探测可达 (JP)" },
            { name: "Gemini", url: "", delayMs: 116, status: "ok", note: "HTTP 200" },
            { name: "GitHub", url: "", delayMs: 98, status: "ok", note: "HTTP 200" },
            { name: "Netflix", url: "", delayMs: 165, status: "ok", note: "HTTP 200" },
            { name: "百度", url: "", delayMs: 14, status: "ok", note: "HTTP 200" },
          ],
        });
      }
      toast("网络连通性检测完成");
    } catch (e: any) {
      toast(String(e));
    } finally {
      setProbingSites(false);
    }
  };

  const handleImportSub = async (url: string, name: string) => {
    setImporting(true);
    try {
      if (isTauriEnv()) {
        const updated = await importSubscription(url, name);
        applySnapshot(updated);
        if (updated.core.running) setTimeout(() => void syncFromCore(updated), 500);
        toast("订阅导入成功");
      } else {
        setSnap((prev) => ({
          ...prev,
          profiles: [
            ...prev.profiles.map((p) => ({ ...p, active: false })),
            {
              id: `sub-${Date.now()}`,
              name: name || "新订阅",
              url,
              filePath: "",
              local: false,
              usedGb: 0,
              totalGb: 200,
              expire: "2027-12-08",
              updatedAt: "刚刚",
              nodesCount: DEMO_NODES.length,
              active: true,
            },
          ],
        }));
        toast("订阅已添加（预览模式）");
      }
      setImportOpen(false);
    } catch (e: any) {
      toast(String(e), 4800);
    } finally {
      setImporting(false);
    }
  };

  const handleAppendNodes = async (
    targetId: string,
    links: string,
    closeModal = false
  ): Promise<boolean> => {
    setImporting(true);
    try {
      if (isTauriEnv()) {
        const updated = await appendNodesToProfile(targetId, links);
        applySnapshot(updated);
        const refreshedTarget = updated.profiles.find((p) => p.id === targetId);
        if (refreshedTarget && editingMetaProfile?.id === targetId) {
          setEditingMetaProfile(refreshedTarget);
        }
        if (updated.core.running) setTimeout(() => void syncFromCore(updated), 500);
        toast(`节点已追加到「${refreshedTarget?.name || "目标配置"}」`);
      } else {
        setSnap((prev) => ({
          ...prev,
          profiles: prev.profiles.map((p) =>
            p.id === targetId ? { ...p, nodesCount: p.nodesCount + 1, updatedAt: "刚刚" } : p
          ),
        }));
        toast("节点已追加（预览模式）");
      }
      if (closeModal) setImportOpen(false);
      return true;
    } catch (e: any) {
      toast(String(e), 4800);
      return false;
    } finally {
      setImporting(false);
    }
  };

  const handleRemoveProfileNode = async (
    targetId: string,
    nodeName: string
  ): Promise<boolean> => {
    try {
      if (isTauriEnv()) {
        const updated = await removeNodeFromProfile(targetId, nodeName);
        applySnapshot(updated);
        const refreshedTarget = updated.profiles.find((p) => p.id === targetId);
        if (refreshedTarget && editingMetaProfile?.id === targetId) {
          setEditingMetaProfile(refreshedTarget);
        }
        if (updated.core.running) setTimeout(() => void syncFromCore(updated), 500);
        toast(`已移除节点「${nodeName}」`);
      } else {
        toast(`已移除节点「${nodeName}」（预览模式）`);
      }
      return true;
    } catch (e: any) {
      toast(String(e), 4800);
      return false;
    }
  };

  const firstGroup = groups.find((g) => g.type === "Selector") || groups[0];
  const activeChain = firstGroup ? resolveChain(firstGroup, groups) : ["DIRECT"];
  const activeNodeName = activeChain[activeChain.length - 1];
  const activeNode = findNode(activeNodeName, nodes);

  // Keep native tray menu in sync with active mode, switches, and primary Selector group nodes
  const trayNodesKey = firstGroup ? firstGroup.all.slice(0, 32).join("\x1f") : "";
  useEffect(() => {
    if (!isTauriEnv()) return;
    void syncTrayMenu({
      mode: snap.settings.mode,
      sysproxy: snap.settings.sysproxy,
      tun: snap.settings.tun.enable,
      groupName: firstGroup?.name ?? null,
      currentNode: firstGroup?.now ?? null,
      nodes: firstGroup ? firstGroup.all.slice(0, 32) : [],
    }).catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    snap.settings.mode,
    snap.settings.sysproxy,
    snap.settings.tun.enable,
    firstGroup?.name,
    firstGroup?.now,
    trayNodesKey,
  ]);

  const accentTheme = snap.settings.accentTheme || "aurora";
  const bgEffect = snap.settings.bgEffect || "snow";

  return (
    <div
      data-palette={accentTheme}
      className={`app-shell ${
        resolvedTheme === "light" ? "theme-light" : "theme-dark"
      } ${bgEffect !== "none" ? "has-ambient" : ""}`}
    >
      <AmbientBg effect={bgEffect} isLight={resolvedTheme === "light"} />
      {(snap.settings.navLayout || "dock") === "top" ? (
        <TopCapsuleBar
          page={page}
          lang={snap.settings.language || "en"}
          connectionsCount={connections.length}
          showIpCheckTab={showIpCheckTab}
          hasUpdate={Boolean(detectedUpdate?.hasUpdate)}
          onNavigate={setPage}
          running={running}
          tunActive={snap.settings.tun.enable}
          activeNodeName={activeNodeName}
          activeNodeDelay={activeNode?.delay}
          downloadSpeed={dnSpeed}
          isMacDesktop={isTauriEnv() && snap.core.platform === "macos"}
        />
      ) : (
        <TopStrip
          lang={snap.settings.language || "en"}
          onNavigate={setPage}
          running={running}
          tunActive={snap.settings.tun.enable}
          activeNodeName={activeNodeName}
          activeNodeDelay={activeNode?.delay}
          downloadSpeed={dnSpeed}
          isMacDesktop={isTauriEnv() && snap.core.platform === "macos"}
        />
      )}

      <div className="workspace-body">
        {(snap.settings.navLayout || "dock") !== "top" && (
          <SideDock
            page={page}
            lang={snap.settings.language || "en"}
            connectionsCount={connections.length}
            showIpCheckTab={showIpCheckTab}
            hasUpdate={Boolean(detectedUpdate?.hasUpdate)}
            onNavigate={setPage}
          />
        )}

        <main
          ref={mainScrollRef}
          className={`flex-1 min-w-0 min-h-0 overflow-auto main-scroll page-pad ${
            (snap.settings.navLayout || "dock") === "top" ? "!pt-4 !pl-5" : ""
          }`}
        >
        <div key={page} className="page-enter">
        {page === "dash" && (
          <Dashboard
            running={running}
            coreTransition={coreTransition}
            busySwitches={busySwitches}
            isDemo={isDemo}
            core={snap.core}
            settings={snap.settings}
            upSpeed={upSpeed}
            dnSpeed={dnSpeed}
            totalUp={totalUp}
            totalDn={totalDn}
            history={history}
            connectionsCount={connections.length}
            groups={groups}
            nodes={nodes}
            sites={sites}
            ipHealth={ipHealth}
            probingSites={probingSites}
            testingNodes={Object.keys(testingMap).length > 0}
            repairing={repairing}
            resetting={resetting}
            savedNetwork={snap.savedNetwork ?? null}
            savedNetworks={snap.savedNetworks ?? (snap.savedNetwork ? [snap.savedNetwork] : [])}
            savingNetwork={savingNetwork}
            savedJustNow={savedJustNow}
            guardBusy={guardBusy}
            guardStage={guardStage}
            guardResult={guardResult}
            lockingNetwork={lockingNetwork}
            lockHealCount={snap.lockHealCount || 0}
            lastLockEvent={lastLockEvent}
            onToggleRunning={handleToggleRunning}
            onModeChange={handleModeChange}
            onToggleSysproxy={handleToggleSysproxy}
            onToggleTun={handleToggleTun}
            onForceRepair={() => void handleForceRepair()}
            onForceReset={() => void handleForceReset()}
            onToggleConfigLock={() => void handleToggleConfigLock()}
            onOpenSaveNetwork={() => setSaveNetModalOpen(true)}
            onSelectSavedNetwork={(id) => void handleSelectSavedNetwork(id)}
            onApplySavedNetwork={(id) => void runNetworkGuardCheck(true, id)}
            onRenameSavedNetwork={(id, name) => void handleRenameSavedNetwork(id, name)}
            onOverwriteSavedNetwork={(id) => void handleSaveCurrentNetwork("", id)}
            onDeleteSavedNetwork={(id) => void handleDeleteSavedNetwork(id)}
            onToggleNetworkGuard={() => void handleToggleNetworkGuard()}
            onForceRestoreSaved={() => void runNetworkGuardCheck(true)}
            onToggleNetworkLock={() => void handleToggleNetworkLock()}
            onToggleLan={() => {
              if (guardConfigLocked() || busySwitches.lan) return;
              void withBusySwitch("lan", async () => {
                await applySettings({
                  ...snap.settings,
                  allowLan: !snap.settings.allowLan,
                });
              });
            }}
            onProbeSites={handleProbeSites}
            onTestMainGroup={() => {
              if (groups[0]) void handleTestGroup(groups[0]);
            }}
            onCopyTerminal={handleCopyTerminal}
            onSelectProxy={handleSelectProxy}
            onUpdateBrowserRoute={async (id, patch) => {
              if (guardConfigLocked()) return;
              await withBusySwitch(`browser:${id}`, async () => {
                const next = (snap.settings.browserRoutes || []).map((b) =>
                  b.id === id ? { ...b, ...patch } : b
                );
                if (await applySettings({ ...snap.settings, browserRoutes: next })) toast("浏览器代理设置已更新");
              });
            }}
            onGoProxies={() => setPage("proxy")}
            onGoRules={() => setPage("rules")}
            onGoSettings={() => setPage("settings")}
          />
        )}

        {page === "proxy" && (
          <Proxies
            key={snap.settings.mode}
            lang={snap.settings.language || "en"}
            groups={groups}
            nodes={nodes}
            allProfileNodes={snap.activeNodes || nodes}
            disabledProxies={snap.settings.disabledProxies || []}
            configLocked={Boolean(snap.settings.configLocked)}
            testingMap={testingMap}
            onSelect={handleSelectProxy}
            onTestGroup={handleTestGroup}
            onToggleDisableNode={(name) => void handleToggleDisableNode(name)}
          />
        )}

        {page === "profile" && (
          <Profiles
            lang={snap.settings.language || "en"}
            profiles={snap.profiles}
            overrides={snap.overrides}
            providers={providers}
            refreshingId={refreshingId}
            refreshingProvider={refreshingProvider}
            onOpenImport={() => {
              setImportMode("new");
              setImportTargetId(null);
              setImportOpen(true);
            }}
            onOpenAddNode={(profile) => {
              setImportMode("append");
              setImportTargetId(profile.id);
              setImportOpen(true);
            }}
            onEditMeta={(profile) => setEditingMetaProfile(profile)}
            onEditYaml={async (profile) => {
              try {
                const content = await readProfileYaml(profile.id);
                setYamlError(null);
                setEditorProfile({ id: profile.id, name: profile.name, content });
              } catch (e: any) {
                toast(String(e));
              }
            }}
            onCopyUrl={(url) => {
              void copyToClipboard(url);
              toast("已复制订阅链接");
            }}
            onActivate={async (id) => {
              if (guardConfigLocked()) return;
              try {
              if (isTauriEnv()) {
                const updated = await activateProfile(id);
                applySnapshot(updated);
                if (updated.core.running) setTimeout(() => void syncFromCore(updated), 500);
              } else {
                setSnap((prev) => ({
                  ...prev,
                  profiles: prev.profiles.map((p) => ({
                    ...p,
                    active: p.id === id,
                  })),
                }));
              }
              toast("已切换配置文件");
              } catch (error) { toast(String(error)); }
            }}
            onRefresh={async (id) => {
              setRefreshingId(id);
              try {
                if (isTauriEnv()) {
                  const updated = await refreshSubscription(id);
                  applySnapshot(updated);
                  if (updated.core.running) setTimeout(() => void syncFromCore(updated), 500);
                }
                toast("订阅已更新");
              } catch (e: any) {
                toast(String(e));
              } finally {
                setRefreshingId(null);
              }
            }}
            onRefreshAll={async () => {
              let failed = 0;
              for (const p of snap.profiles) {
                if (!p.local && isTauriEnv()) {
                  setRefreshingId(p.id);
                  try {
                    const updated = await refreshSubscription(p.id);
                    applySnapshot(updated);
                    await syncFromCore(updated);
                  } catch {
                    failed++
                  }
                }
              }
              setRefreshingId(null);
              toast(failed ? failed + " 个订阅更新失败" : "全部订阅已更新");
            }}
            onDelete={async (id) => {
              if (guardConfigLocked()) return;
              try {
                if (isTauriEnv()) {
                  const updated = await deleteProfile(id);
                  applySnapshot(updated);
                  await syncFromCore(updated);
                } else {
                  setSnap((prev) => ({
                    ...prev,
                    profiles: prev.profiles.filter((p) => p.id !== id),
                  }));
                }
                toast("已删除配置");
              } catch (e: any) {
                toast(String(e));
              }
            }}
            onEditMerge={async () => {
              try { setYamlError(null); setEditorProfile({id:"ov-merge",name:"merge.yaml",content:await readProfileYaml("ov-merge")}); }
              catch(error) { toast(String(error)); }
            }}
            onEditScript={async () => {
              try { setYamlError(null); setEditorProfile({id:"ov-script",name:"script.js",content:await readProfileYaml("ov-script")}); }
              catch(error) { toast(String(error)); }
            }}
            onToggleOverride={async (id) => {
              if (guardConfigLocked()) return;
              if (isTauriEnv()) {
                try {
                  const updated = await toggleOverride(id);
                  applySnapshot(updated);
                  await syncFromCore(updated);
                } catch(error) { toast(String(error)); }
              } else {
                setSnap((prev) => ({
                  ...prev,
                  overrides: prev.overrides.map((o) =>
                    o.id === id ? { ...o, enabled: !o.enabled } : o
                  ),
                }));
              }
            }}
            onRefreshProvider={async (p) => {
              const key = `${p.kind}:${p.name}`;
              setRefreshingProvider(key);
              try {
                const ok = await updateMihomoProvider(
                  snap.core.controllerUrl,
                  snap.core.controllerSecret,
                  p.kind,
                  p.name
                );
                const list = await fetchMihomoProviders(
                  snap.core.controllerUrl,
                  snap.core.controllerSecret
                );
                setProviders(list);
                toast(ok ? `已更新 ${p.name}` : `更新 ${p.name} 失败`);
              } finally {
                setRefreshingProvider(null);
              }
            }}
            onReloadProviders={async () => {
              if (!snap.core.running) {
                toast("内核未运行，启动内核后可加载 Providers");
                return;
              }
              const list = await fetchMihomoProviders(
                snap.core.controllerUrl,
                snap.core.controllerSecret
              );
              setProviders(list);
              toast(`已刷新，共 ${list.length} 个 Provider`);
            }}
          />
        )}

        {page === "conn" && (
          <Connections
            lang={snap.settings.language || "en"}
            connections={connections}
            closedConnections={closedConnections}
            coreMemoryBytes={coreMemoryBytes}
            onCloseOne={async (id) => {
              if (snap.core.running) {
                await closeMihomoConnection(
                  snap.core.controllerUrl,
                  snap.core.controllerSecret,
                  id
                );
              }
              updateActiveConnections(connections.filter((c) => c.id !== id));
            }}
            onCloseAll={async () => {
              if (snap.core.running) {
                await closeMihomoConnection(
                  snap.core.controllerUrl,
                  snap.core.controllerSecret
                );
              }
              updateActiveConnections([]);
              toast("已断开全部连接");
            }}
            onClearClosed={() => {
              setClosedConnections([]);
              toast("已清空历史连接记录");
            }}
          />
        )}

        {page === "rules" && (
          <Rules
            rules={rules}
            settings={snap.settings}
            groups={groups}
            nodes={nodes}
            onPatchSettings={async (next) => {
              if (guardConfigLocked()) return;
              if (await applySettings(next)) toast("分流配置已保存并应用");
            }}
          />
        )}

        {page === "ipcheck" && showIpCheckTab && (
          <IpCheck
            report={fullAudit}
            loading={auditingIp}
            activeNodeName={activeNodeName}
            running={running}
            isDemo={isDemo}
            onRunAudit={handleRunFullIpAudit}
            onCopy={(text, msg) => {
              void copyToClipboard(text);
              toast(msg || "已复制到剪贴板");
            }}
          />
        )}

        {page === "logs" && (
          <Logs
            lang={snap.settings.language || "en"}
            logs={logs}
            onClear={() => setLogs([])}
            onExport={() => {
              const text = logs
                .map((l) => `${l.time} [${l.level.toUpperCase()}] ${l.message}`)
                .join("\n");
              void copyToClipboard(text);
              toast("日志已复制到剪贴板");
            }}
          />
        )}

        {page === "settings" && (
          <Settings
            settings={snap.settings}
            core={snap.core}
            isDemo={isDemo}
            updatingGeo={updatingGeo}
            repairing={repairing}
            resetting={resetting}
            onPatch={async (next) => {
              const cur = snap.settings;
              const networkChanged =
                cur.mode !== next.mode ||
                cur.mixedPort !== next.mixedPort ||
                cur.controllerPort !== next.controllerPort ||
                cur.allowLan !== next.allowLan ||
                cur.ipv6 !== next.ipv6 ||
                cur.sysproxy !== next.sysproxy ||
                cur.bypass !== next.bypass ||
                cur.cnDirectFirst !== next.cnDirectFirst ||
                JSON.stringify(cur.tun) !== JSON.stringify(next.tun) ||
                JSON.stringify(cur.dns) !== JSON.stringify(next.dns);
              if (networkChanged && guardConfigLocked()) return;
              await applySettings(next);
            }}
            onToggleTun={handleToggleTun}
            onForceRepair={() => void handleForceRepair()}
            onForceReset={() => void handleForceReset()}
            onToggleDemoMode={() => void handleToggleDemoMode()}
            onUpdateGeo={async () => {
              setUpdatingGeo(true);
              try {
                if (isTauriEnv()) {
                  const updated = await updateGeoDatabases();
                  applySnapshot(updated);
                }
                toast("GeoIP 数据库 (Country.mmdb) 已更新");
              } catch (e: any) {
                toast(String(e));
              } finally {
                setUpdatingGeo(false);
              }
            }}
            onInstallHelper={() => void handleAuthorizeTun(false)}
            onUninstallHelper={handleUninstallHelper}
            onSnapshot={applySnapshot}
            onToast={toast}
            detectedUpdate={detectedUpdate}
            onUpdateDetected={setDetectedUpdate}
          />
        )}
        </div>
        </main>
        <OverlayScrollbar scrollRef={mainScrollRef} watchKey={page} />
      </div>

      <BottomNav
        page={page}
        lang={snap.settings.language || "en"}
        showIpCheckTab={showIpCheckTab}
        onNavigate={setPage}
      />

      <ImportSubModal
        open={importOpen}
        loading={importing}
        profiles={snap.profiles}
        defaultMode={importMode}
        defaultTargetId={importTargetId}
        onClose={() => setImportOpen(false)}
        onImport={handleImportSub}
        onAppendNodes={(targetId, links) => void handleAppendNodes(targetId, links, true)}
      />

      <TunHelperModal
        open={tunModalOpen}
        loading={authorizingTun}
        onClose={() => setTunModalOpen(false)}
        onAuthorize={() => void handleAuthorizeTun(true)}
      />

      <SaveNetworkModal
        open={saveNetModalOpen}
        saving={savingNetwork}
        existing={snap.savedNetworks ?? (snap.savedNetwork ? [snap.savedNetwork] : [])}
        activeId={snap.savedNetwork?.id ?? null}
        onClose={() => setSaveNetModalOpen(false)}
        onSave={(name, overwriteId) => void handleSaveCurrentNetwork(name, overwriteId)}
      />

      <EditProfileModal
        profile={editingMetaProfile}
        saving={savingProfileMeta}
        onClose={() => setEditingMetaProfile(null)}
        onAppendNodes={(id, links) => handleAppendNodes(id, links, false)}
        onRemoveNode={(id, nodeName) => handleRemoveProfileNode(id, nodeName)}
        onCopyUrl={(url) => {
          void copyToClipboard(url);
          toast("已复制订阅链接");
        }}
        onOpenYaml={async (profile) => {
          try {
            const content = await readProfileYaml(profile.id);
            setYamlError(null);
            setEditorProfile({ id: profile.id, name: profile.name, content });
          } catch (e: any) {
            toast(String(e));
          }
        }}
        onSave={async (id, name, url, interval) => {
          setSavingProfileMeta(true);
          try {
            if (isTauriEnv()) {
              const updated = await updateProfileMeta(id, name, url, interval);
              applySnapshot(updated);
            } else {
              setSnap((prev) => ({
                ...prev,
                profiles: prev.profiles.map((p) =>
                  p.id === id ? { ...p, name, url, updateIntervalHours: interval } : p
                ),
              }));
            }
            setEditingMetaProfile(null);
            toast("订阅配置已更新");
          } catch (e: any) {
            toast(String(e));
          } finally {
            setSavingProfileMeta(false);
          }
        }}
      />

      <YamlEditorModal
        open={Boolean(editorProfile)}
        title={editorProfile ? `编辑配置 · ${editorProfile.name}` : ""}
        initialContent={editorProfile?.content || ""}
        saving={savingYaml}
        error={yamlError}
        onClose={() => setEditorProfile(null)}
        onCopy={(text) => {
          void copyToClipboard(text);
          toast("YAML 已复制到剪贴板");
        }}
        onSave={async (content) => {
          if (!editorProfile) return;
          setSavingYaml(true);
          setYamlError(null);
          try {
            if (isTauriEnv()) {
              const updated = await saveProfileYaml(editorProfile.id, content);
              applySnapshot(updated);
              if (updated.core.running && !updated.settings.demoMode) {
                setTimeout(() => void syncFromCore(updated), 500);
              }
            }
            setEditorProfile(null);
            toast("YAML 已保存并应用");
          } catch (e: any) {
            setYamlError(String(e));
          } finally {
            setSavingYaml(false);
          }
        }}
      />

      {toastMsg && (
        <div
          key={toastMsg}
          className="toast-pop fixed bottom-16 left-1/2 z-50 px-4 py-2.5 rounded-2xl text-white bg-black/84 backdrop-blur-md text-xs max-w-[min(560px,90vw)] max-h-[160px] overflow-auto leading-relaxed break-words shadow-xl border border-white/10"
        >
          {toastMsg}
        </div>
      )}
    </div>
  );
}
