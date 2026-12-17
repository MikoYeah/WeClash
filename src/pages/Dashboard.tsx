import { useEffect, useState } from "react";
import { ArrowDown, ArrowUp, BookmarkPlus, Check, ChevronRight, Compass, Copy, Loader2, Lock, LockOpen, Pencil, Play, Power, RefreshCw, RotateCcw, ShieldCheck, Sparkles, Trash2, Wrench, X, Zap } from "lucide-react";
import { Select } from "../components/Select";
import { createT } from "../i18n";
import type {
  AppSettings,
  BrowserRoute,
  CoreStatus,
  GuardStage,
  IpHealthReport,
  NetworkGuardResult,
  NetworkLockEvent,
  ProxyGroup,
  ProxyMode,
  ProxyNode,
  SavedNetworkProfile,
  SiteLatency,
} from "../types";
import {
  delayColor,
  delayText,
  findNode,
  formatBytes,
  modeName,
  resolveChain,
} from "../utils";

interface DashboardProps {
  running: boolean;
  coreTransition: "idle" | "starting" | "stopping";
  busySwitches: Record<string, boolean>;
  isDemo: boolean;
  core: CoreStatus;
  settings: AppSettings;
  upSpeed: number;
  dnSpeed: number;
  totalUp: number;
  totalDn: number;
  history: [number, number][];
  connectionsCount: number;
  groups: ProxyGroup[];
  nodes: ProxyNode[];
  sites: SiteLatency[];
  ipHealth: IpHealthReport | null;
  probingSites: boolean;
  testingNodes: boolean;
  repairing: boolean;
  resetting: boolean;
  savedNetwork: SavedNetworkProfile | null;
  savedNetworks: SavedNetworkProfile[];
  savingNetwork: boolean;
  savedJustNow: boolean;
  guardBusy: boolean;
  guardStage: GuardStage;
  guardResult: NetworkGuardResult | null;
  lockingNetwork: boolean;
  lockHealCount: number;
  lastLockEvent: NetworkLockEvent | null;
  onToggleRunning: () => void;
  onModeChange: (m: ProxyMode) => void;
  onToggleSysproxy: () => void;
  onToggleTun: () => void;
  onForceRepair: () => void;
  onForceReset: () => void;
  onToggleConfigLock: () => void;
  onOpenSaveNetwork: () => void;
  onSelectSavedNetwork: (id: string) => void;
  onApplySavedNetwork: (id: string) => void;
  onRenameSavedNetwork: (id: string, name: string) => void;
  onOverwriteSavedNetwork: (id: string) => void;
  onDeleteSavedNetwork: (id: string) => void;
  onToggleNetworkGuard: () => void;
  onForceRestoreSaved: () => void;
  onToggleNetworkLock: () => void;
  onToggleLan: () => void;
  onProbeSites: () => void;
  onTestMainGroup: () => void;
  onCopyTerminal: () => void;
  onSelectProxy: (groupName: string, nodeName: string) => void;
  onUpdateBrowserRoute: (id: string, patch: Partial<BrowserRoute>) => void;
  onGoProxies: () => void;
  onGoRules: () => void;
  onGoSettings: () => void;
}

export function Dashboard({
  running,
  coreTransition,
  busySwitches,
  isDemo,
  core,
  settings,
  upSpeed,
  dnSpeed,
  totalUp,
  totalDn,
  history,
  connectionsCount,
  groups,
  nodes,
  sites,
  ipHealth,
  probingSites,
  testingNodes,
  repairing,
  resetting,
  savedNetwork,
  savedNetworks,
  savingNetwork,
  savedJustNow,
  guardBusy,
  guardStage,
  guardResult,
  lockingNetwork,
  lockHealCount,
  lastLockEvent,
  onToggleRunning,
  onModeChange,
  onToggleSysproxy,
  onToggleTun,
  onForceRepair,
  onForceReset,
  onToggleConfigLock,
  onOpenSaveNetwork,
  onSelectSavedNetwork,
  onApplySavedNetwork,
  onRenameSavedNetwork,
  onOverwriteSavedNetwork,
  onDeleteSavedNetwork,
  onToggleNetworkGuard,
  onForceRestoreSaved,
  onToggleNetworkLock,
  onToggleLan,
  onProbeSites,
  onTestMainGroup,
  onCopyTerminal,
  onSelectProxy,
  onUpdateBrowserRoute,
  onGoProxies,
  onGoRules,
  onGoSettings,
}: DashboardProps) {
  const t = createT(settings.language);
  const [editingPresetId, setEditingPresetId] = useState<string | null>(null);
  const [editingPresetName, setEditingPresetName] = useState("");
  const [confirmAction, setConfirmAction] = useState<{
    id: string;
    kind: "delete" | "overwrite";
  } | null>(null);

  useEffect(() => {
    if (!confirmAction) return;
    const timer = window.setTimeout(() => setConfirmAction(null), 3500);
    return () => window.clearTimeout(timer);
  }, [confirmAction]);

  const firstGroup = groups.find((g) => g.type === "Selector") || groups[0];
  const chain = firstGroup ? resolveChain(firstGroup, groups) : ["DIRECT"];
  const lastName = chain[chain.length - 1];
  const lastNode = findNode(lastName, nodes);

  const browserRoutes = settings.browserRoutes || [];
  const chainedProxies = settings.chainedProxies || [];
  const targetOptions = Array.from(
    new Set([
      ...chainedProxies.filter((c) => c.enabled).map((c) => c.name),
      ...groups.map((g) => g.name),
      ...nodes.map((n) => n.name),
      "DIRECT",
      "REJECT",
    ])
  );
  const activeBrowserCount = browserRoutes.filter((b) => b.enabled).length;

  const maxSpeed = Math.max(
    200e3,
    ...history.map(([u, d]) => Math.max(u, d))
  ) * 1.15;

  const makeSmoothPath = (idx: 0 | 1) => {
    const pts = history.map((h, i) => [
      (i / Math.max(1, history.length - 1)) * 600,
      168 - (h[idx] / maxSpeed) * 154,
    ]);
    if (pts.length < 2) return "";
    let d = `M${pts[0][0].toFixed(1)},${pts[0][1].toFixed(1)}`;
    for (let i = 1; i < pts.length; i++) {
      const [x0, y0] = pts[i - 1];
      const [x1, y1] = pts[i];
      const cx = ((x0 + x1) / 2).toFixed(1);
      d += ` C${cx},${y0.toFixed(1)} ${cx},${y1.toFixed(1)} ${x1.toFixed(1)},${y1.toFixed(1)}`;
    }
    return d;
  };

  const hasTraffic = history.some(([u, d]) => u > 0 || d > 0);
  const dnPath = makeSmoothPath(1);
  const upPath = makeSmoothPath(0);

  const shortCoreVersion = (() => {
    const m = core.version.match(/v\d+\.\d+\.\d+/);
    return m ? `mihomo ${m[0]}` : core.version;
  })();

  return (
    <div>
      <div className="g-dash">
        {/* Power card */}
        <div className="card p-5 flex flex-col items-center justify-center relative">
          <button
            type="button"
            onClick={onToggleConfigLock}
            className="tag absolute top-3.5 left-3.5 cursor-pointer inline-flex items-center gap-1 transition-all"
            title={
              settings.configLocked
                ? "已开启防误触锁（锁定电源关闭/模式/节点/开关/订阅/规则），点击解锁"
                : "开启防误触锁，防止手滑修改当前正常工作的网络配置"
            }
            style={
              settings.configLocked
                ? {
                    color: "var(--warn)",
                    borderColor: "color-mix(in srgb, var(--warn) 50%, transparent)",
                    background: "color-mix(in srgb, var(--warn) 12%, var(--card2))",
                  }
                : undefined
            }
          >
            {settings.configLocked ? <Lock size={11} /> : <LockOpen size={11} className="mut" />}
            <span>{settings.configLocked ? "已防误触" : "防误触锁"}</span>
          </button>
          {isDemo && (
            <button
              type="button"
              onClick={onGoSettings}
              className="tag absolute top-3.5 right-3.5 cursor-pointer hover:brightness-115"
              title="当前为演示模式，点击前往设置切换"
              style={{
                color: "var(--warn)",
                borderColor: "color-mix(in srgb, var(--warn) 45%, transparent)",
              }}
            >
              演示模式
            </button>
          )}
          <div className="power-btn-wrap">
            {coreTransition !== "idle" && (
              <>
                <span className={`power-ripple ${coreTransition === "stopping" ? "stopping" : ""}`} />
                <span className={`power-orbit ${coreTransition === "stopping" ? "stopping" : ""}`} />
              </>
            )}
            <button
              type="button"
              disabled={coreTransition !== "idle"}
              onClick={onToggleRunning}
              className={`power-btn ${running && coreTransition === "idle" ? "is-on" : ""} ${
                coreTransition !== "idle" ? "is-busy" : ""
              }`}
              style={{
                background:
                  coreTransition === "starting"
                    ? "radial-gradient(circle at 35% 30%, color-mix(in srgb, var(--acc) 90%, #fff), var(--acc))"
                    : coreTransition === "stopping"
                    ? "radial-gradient(circle at 35% 30%, #ffb340, #d97706)"
                    : running
                    ? "radial-gradient(circle at 35% 30%, #4cd964, #20963d)"
                    : "var(--card2)",
                boxShadow:
                  coreTransition !== "idle"
                    ? "0 8px 26px color-mix(in srgb, var(--acc) 28%, transparent), inset 0 1px 1px rgba(255,255,255,.32)"
                    : running
                    ? undefined
                    : "inset 0 1px 2px rgba(0,0,0,.06), 0 1px 2px rgba(0,0,0,.04)",
                border:
                  running || coreTransition !== "idle"
                    ? "1px solid rgba(255,255,255,.22)"
                    : "1px solid var(--bd)",
              }}
            >
              {coreTransition !== "idle" ? (
                <Loader2 size={34} strokeWidth={2.1} color="#fff" className="animate-spin" />
              ) : (
                <Power
                  size={38}
                  strokeWidth={2.1}
                  color={running ? "#fff" : "var(--mut)"}
                  className="transition-transform duration-300"
                />
              )}
            </button>
          </div>
          <div className="mt-3.5 font-semibold text-[15.5px] flex items-center gap-1.5">
            {running && coreTransition === "idle" && (
              <span
                className="w-2 h-2 rounded-full ring-live flex-none"
                style={{ background: "var(--ok)" }}
              />
            )}
            <span>
              {coreTransition === "starting"
                ? "正在启动内核…"
                : coreTransition === "stopping"
                ? "正在停止内核…"
                : running
                ? t("running")
                : t("disconnected")}
            </span>
          </div>
          <div className="seg mt-3">
            {(
              [
                ["rule", t("modeRule")],
                ["global", t("modeGlobal")],
                ["direct", t("modeDirect")],
              ] as [ProxyMode, string][]
            ).map(([k, label]) => {
              const modeBusy = Boolean(busySwitches[`mode:${k}`]);
              return (
                <button
                  key={k}
                  className={`inline-flex items-center gap-1 ${settings.mode === k || modeBusy ? "on" : ""}`}
                  onClick={() => onModeChange(k)}
                >
                  {modeBusy && <Loader2 size={11} className="animate-spin" />}
                  <span>{label}</span>
                </button>
              );
            })}
          </div>
        </div>

        {/* Traffic chart */}
        <div className="card p-5 sp2 min-w-0">
          <div className="flex flex-wrap justify-between items-center gap-2 mb-2">
            <div className="font-semibold">{t("realtimeTraffic")}</div>
            <div className="flex gap-4 text-xs tabular-nums">
              <span className="flex items-center gap-1">
                <ArrowUp size={13} color="#6e8bff" />
                {t("upload")} <b className="font-mono">{formatBytes(upSpeed)}/s</b>
              </span>
              <span className="flex items-center gap-1">
                <ArrowDown size={13} color="#34c759" />
                {t("download")} <b className="font-mono">{formatBytes(dnSpeed)}/s</b>
              </span>
            </div>
          </div>
          <svg
            viewBox="0 0 600 170"
            className="w-full h-[150px]"
            preserveAspectRatio="none"
          >
            <defs>
              <linearGradient id="g-dn" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0" stopColor="#34c759" stopOpacity="0.35" />
                <stop offset="1" stopColor="#34c759" stopOpacity="0" />
              </linearGradient>
              <linearGradient id="g-up" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0" stopColor="#6e8bff" stopOpacity="0.35" />
                <stop offset="1" stopColor="#6e8bff" stopOpacity="0" />
              </linearGradient>
            </defs>
            {[0, 1, 2, 3].map((i) => (
              <line
                key={i}
                x1="0"
                x2="600"
                y1={10 + i * 53}
                y2={10 + i * 53}
                stroke="var(--bd)"
                strokeDasharray="3 4"
                vectorEffect="non-scaling-stroke"
              />
            ))}
            {hasTraffic ? (
              <>
                <path d={`${dnPath}L600,170L0,170Z`} fill="url(#g-dn)" />
                <path
                  d={dnPath}
                  fill="none"
                  stroke="#34c759"
                  strokeWidth="2"
                  vectorEffect="non-scaling-stroke"
                />
                <path d={`${upPath}L600,170L0,170Z`} fill="url(#g-up)" />
                <path
                  d={upPath}
                  fill="none"
                  stroke="#6e8bff"
                  strokeWidth="2"
                  vectorEffect="non-scaling-stroke"
                />
              </>
            ) : (
              <line
                x1="0"
                x2="600"
                y1="168"
                y2="168"
                stroke="var(--bd-strong)"
                strokeWidth="1.2"
                strokeOpacity="0.6"
                vectorEffect="non-scaling-stroke"
              />
            )}
          </svg>
          <div className="grid grid-cols-3 gap-3 mt-3 text-[12px] tabular-nums">
            <div>
              <div className="mut">{t("totalUp")}</div>
              <div className="font-mono font-semibold text-[15px] mt-0.5">{formatBytes(totalUp)}</div>
            </div>
            <div>
              <div className="mut">{t("totalDown")}</div>
              <div className="font-mono font-semibold text-[15px] mt-0.5">{formatBytes(totalDn)}</div>
            </div>
            <div>
              <div className="mut">{t("activeConns")}</div>
              <div className="font-mono font-semibold text-[15px] mt-0.5">{connectionsCount}</div>
            </div>
          </div>
        </div>

        {/* Active proxy selector + live exit readout + quick speed test */}
        <div className="card p-4 flex flex-col justify-between">
          <div className="flex items-center justify-between text-[12px] mut mb-2.5">
            <span className="font-medium text-[var(--fg)]">{t("activeProxy")}</span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={onTestMainGroup}
                disabled={testingNodes}
                className="flex items-center gap-1 hover:text-[var(--fg)] cursor-pointer transition-colors"
              >
                {testingNodes ? (
                  <Loader2 size={12} className="animate-spin" />
                ) : (
                  <Zap size={12} style={{ color: "var(--acc)" }} />
                )}
                <span>{testingNodes ? t("testing") : t("speedTest")}</span>
              </button>
              <span className="opacity-30">|</span>
              <button
                type="button"
                onClick={onGoProxies}
                className="flex items-center gap-0.5 hover:text-[var(--fg)] cursor-pointer transition-colors"
              >
                <span>{t("allNodes")}</span>
                <ChevronRight size={13} />
              </button>
            </div>
          </div>

          {firstGroup && firstGroup.all.length > 0 ? (
            <Select
              className="w-full mb-2.5"
              value={firstGroup.now}
              onChange={(val) => onSelectProxy(firstGroup.name, val)}
              options={firstGroup.all.map((opt) => {
                const n = findNode(opt, nodes);
                return {
                  value: opt,
                  label: opt,
                  meta: n && n.delay !== 0 ? delayText(n.delay) : undefined,
                  metaColor: n && n.delay !== 0 ? delayColor(n.delay) : undefined,
                };
              })}
            />
          ) : (
            <div className="font-semibold text-[15px] mb-1 truncate">
              {lastNode ? lastNode.name : lastName}
            </div>
          )}

          <div className="text-[12px] mut mb-2.5 truncate">
            {t("actualExit")}：<span className="text-[var(--fg)]">{lastNode ? lastNode.name : lastName}</span>
          </div>
          <div className="flex items-center justify-between">
            <span className="tag">{lastNode ? lastNode.type : "内置"}</span>
            {lastNode && (
              <span
                className="font-mono tabular-nums text-[12.5px] font-medium"
                style={{ color: delayColor(lastNode.delay) }}
              >
                {delayText(lastNode.delay)}
              </span>
            )}
          </div>
        </div>

        {/* Core & network info */}
        <div className="card p-4 flex flex-col justify-between">
          <div className="flex items-center justify-between text-[12px] mut mb-2">
            <span className="font-medium text-[var(--fg)]">{t("listenerCore")}</span>
            <button
              type="button"
              onClick={onCopyTerminal}
              className="flex items-center gap-1 hover:text-[var(--fg)] cursor-pointer transition-colors"
            >
              <Copy size={12} />
              <span>{t("terminalProxy")}</span>
            </button>
          </div>
          <div className="font-mono font-semibold text-[17px] tracking-tight mb-1 tabular-nums flex items-center gap-2">
            <span>127.0.0.1:{settings.mixedPort}</span>
            {settings.mixedPort !== 7897 && (
              <span className="tag font-normal text-[11px] mut" title="同时兼容 Clash Verge 的 7897 代理端口">
                +7897
              </span>
            )}
          </div>
          <div className="text-[12.5px] mut truncate" title={core.version}>
            {shortCoreVersion}
          </div>
          <div className="text-[12px] mt-3 pt-2.5 border-t bd flex items-center justify-between">
            <span className="mut">{t("platform")}</span>
            <span className="font-mono text-[12px]">
              {core.platform} / {core.arch}
            </span>
          </div>
        </div>

        {/* Quick toggles */}
        <div className="card p-4 space-y-2.5">
          <div className="flex items-center justify-between gap-2">
            <div className="min-w-0">
              <div>{t("sysProxy")}</div>
              <div className="text-[11px] mut">
                HTTP / SOCKS5 :{settings.mixedPort}
              </div>
            </div>
            <div
              className={`tog ${settings.sysproxy ? "on" : ""} ${busySwitches.sysproxy ? "busy" : ""}`}
              onClick={onToggleSysproxy}
            />
          </div>

          <div className="flex items-center justify-between gap-2">
            <div className="min-w-0">
              <div className="flex items-center gap-1.5">
                <span>{t("tunMode")}</span>
                {settings.tun.enable && (
                  <span className="tag !py-0" style={{ color: "var(--ok)" }}>
                    {settings.tun.device}
                  </span>
                )}
              </div>
              <div className="text-[11px] mut truncate">
                {settings.tun.enable
                  ? `${settings.tun.stack} · 198.19.0.1/16 · ${t("tunGlobal")}`
                  : core.tunHelperInstalled
                  ? t("tunAuthorized")
                  : t("tunNeedAuth")}
              </div>
            </div>
            <div
              className={`tog ${settings.tun.enable ? "on" : ""} ${busySwitches.tun ? "busy" : ""}`}
              onClick={onToggleTun}
            />
          </div>

          <div className="flex items-center justify-between gap-2">
            <div className="min-w-0">
              <div>{t("allowLan")}</div>
              <div className="text-[11px] mut">{t("allowLanDesc")}</div>
            </div>
            <div
              className={`tog ${settings.allowLan ? "on" : ""} ${busySwitches.lan ? "busy" : ""}`}
              onClick={onToggleLan}
            />
          </div>

          <div className="pt-2 border-t bd grid grid-cols-2 gap-2">
            <button
              type="button"
              disabled={repairing || resetting}
              onClick={onForceRepair}
              title={t("forceRepairDesc")}
              className="btn justify-center text-xs !py-1.5"
            >
              {repairing ? (
                <Loader2 size={13} className="animate-spin" />
              ) : (
                <Wrench size={13} />
              )}
              <span className="truncate">{repairing ? t("repairing") : t("forceRepair")}</span>
            </button>
            <button
              type="button"
              disabled={repairing || resetting}
              onClick={onForceReset}
              title={t("forceResetDesc")}
              className="btn justify-center text-xs !py-1.5"
            >
              {resetting ? (
                <Loader2 size={13} className="animate-spin" />
              ) : (
                <RotateCcw size={13} />
              )}
              <span className="truncate">{resetting ? t("resetting") : t("forceReset")}</span>
            </button>
          </div>
        </div>

        {/* Saved Network Snapshot & One-Click Auto-Restore Guard */}
        <div className="card p-4 span-all">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-3 min-w-0">
              <div
                className={`w-9 h-9 rounded-xl flex items-center justify-center flex-none transition-all duration-300 ${
                  settings.networkGuardEnabled && !guardBusy ? "guard-active-glow" : ""
                }`}
                style={{
                  background: guardBusy
                    ? "color-mix(in srgb, var(--acc) 18%, var(--card2))"
                    : settings.networkGuardEnabled
                    ? "color-mix(in srgb, var(--ok) 16%, var(--card2))"
                    : "var(--card2)",
                  border: "1px solid var(--bd)",
                }}
              >
                {guardBusy ? (
                  <Loader2 size={17} className="animate-spin" style={{ color: "var(--acc)" }} />
                ) : (
                  <Sparkles
                    size={17}
                    style={{
                      color: settings.networkGuardEnabled ? "var(--ok)" : "var(--acc)",
                    }}
                  />
                )}
              </div>
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-semibold text-[14.5px]">常用网络守护</span>
                  <span className="tag !py-0 text-[11px] mut">
                    {savedNetworks.length > 0 ? `${savedNetworks.length} 套场景` : "未保存快照"}
                  </span>
                  {settings.networkLockEnabled && (
                    <span
                      className="tag !py-0 text-[11px] inline-flex items-center gap-1"
                      style={{
                        color: "var(--ok)",
                        borderColor: "color-mix(in srgb, var(--ok) 45%, transparent)",
                      }}
                    >
                      <Lock size={10} />
                      <span>
                        防篡改守护中{lockHealCount > 0 ? ` · 已拦截 ${lockHealCount} 次` : ""}
                      </span>
                    </span>
                  )}
                </div>
                <div className="text-[11.5px] mut mt-0.5 truncate">
                  {savedNetworks.length > 0
                    ? "点击卡片切换守护目标，断网或系统代理被改时可一键恢复到常用状态"
                    : "保存当前正常工作的网络配置，断网时开启开关即自动清理并 1:1 还原"}
                </div>
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2.5">
              {savedNetwork && (
                <button
                  type="button"
                  className="btn text-xs"
                  disabled={guardBusy || repairing || resetting}
                  onClick={onForceRestoreSaved}
                  title="立即清空异常网络并强制恢复到当前选中的守护目标"
                >
                  {guardBusy ? (
                    <Loader2 size={13} className="animate-spin" />
                  ) : (
                    <RotateCcw size={13} />
                  )}
                  <span>{guardBusy ? "恢复中…" : "清理并恢复"}</span>
                </button>
              )}

              <div className="flex items-center gap-2 pl-2 border-l bd">
                <span className="text-[12px] mut whitespace-nowrap">
                  {guardBusy
                    ? "检测恢复中"
                    : settings.networkGuardEnabled
                    ? "守护已开"
                    : "异常恢复"}
                </span>
                <div
                  className={`tog ${settings.networkGuardEnabled ? "on" : ""} ${
                    guardBusy ? "busy" : ""
                  }`}
                  onClick={onToggleNetworkGuard}
                  title="开启时自动检测网络，不通则先清理干净再恢复常用网络"
                />
              </div>

              <div className="flex items-center gap-2 pl-2 border-l bd">
                <span className="text-[12px] mut whitespace-nowrap inline-flex items-center gap-1">
                  {settings.networkLockEnabled ? (
                    <Lock size={12} style={{ color: "var(--ok)" }} />
                  ) : (
                    <LockOpen size={12} />
                  )}
                  <span>防篡改锁</span>
                </span>
                <div
                  className={`tog ${settings.networkLockEnabled ? "on" : ""} ${
                    lockingNetwork ? "busy" : guardBusy ? "opacity-70 pointer-events-none" : ""
                  }`}
                  onClick={onToggleNetworkLock}
                  title="开启后后台每 4 秒巡检，自动拦截并还原其他软件对系统代理/PAC/TUN 的外部篡改"
                />
              </div>
            </div>
          </div>

          <div className="mt-3.5 pt-3.5 border-t bd grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-2.5">
            {savedNetworks.map((preset) => {
              const isActive = savedNetwork?.id === preset.id;
              const isRenaming = editingPresetId === preset.id;
              const confirmingOverwrite =
                confirmAction?.id === preset.id && confirmAction.kind === "overwrite";
              const confirmingDelete =
                confirmAction?.id === preset.id && confirmAction.kind === "delete";
              const tokens = preset.summary
                .split("·")
                .map((s) => s.trim())
                .filter(Boolean);

              return (
                <div
                  key={preset.id}
                  onClick={() => {
                    if (!isRenaming) onSelectSavedNetwork(preset.id);
                  }}
                  className="rounded-xl border p-3.5 flex flex-col justify-between gap-3 cursor-pointer transition-all duration-200 relative overflow-hidden"
                  style={{
                    background: isActive
                      ? "color-mix(in srgb, var(--acc) 5%, var(--card))"
                      : "var(--card2)",
                    borderColor: isActive
                      ? "color-mix(in srgb, var(--acc) 55%, transparent)"
                      : "var(--bd)",
                    boxShadow: isActive
                      ? "0 4px 16px color-mix(in srgb, var(--acc) 10%, transparent)"
                      : "none",
                  }}
                >
                  {isActive && (
                    <span
                      className="absolute left-0 top-2.5 bottom-2.5 w-[3px] rounded-r-full"
                      style={{ background: "var(--acc)" }}
                    />
                  )}
                  <div className="space-y-2">
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0 flex-1">
                        {isRenaming ? (
                          <div
                            className="flex items-center gap-1"
                            onClick={(e) => e.stopPropagation()}
                          >
                            <input
                              autoFocus
                              className="inp !py-0.5 !px-2 text-[12.5px] w-full"
                              value={editingPresetName}
                              onChange={(e) => setEditingPresetName(e.target.value)}
                              onKeyDown={(e) => {
                                if (e.key === "Enter") {
                                  const nextName = editingPresetName.trim();
                                  if (nextName) onRenameSavedNetwork(preset.id, nextName);
                                  setEditingPresetId(null);
                                } else if (e.key === "Escape") {
                                  setEditingPresetId(null);
                                }
                              }}
                            />
                            <button
                              type="button"
                              className="btn icon !p-1"
                              title="保存名称"
                              onClick={() => {
                                const nextName = editingPresetName.trim();
                                if (nextName) onRenameSavedNetwork(preset.id, nextName);
                                setEditingPresetId(null);
                              }}
                            >
                              <Check size={12} style={{ color: "var(--ok)" }} />
                            </button>
                            <button
                              type="button"
                              className="btn icon !p-1"
                              title="取消"
                              onClick={() => setEditingPresetId(null)}
                            >
                              <X size={12} />
                            </button>
                          </div>
                        ) : (
                          <div className="flex items-center gap-2">
                            <span className="font-semibold text-[13.5px] truncate">
                              {preset.name}
                            </span>
                            {isActive && (
                              <span
                                className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded-full text-[10px] font-medium flex-none"
                                style={{
                                  color: "var(--acc)",
                                  background: "color-mix(in srgb, var(--acc) 12%, transparent)",
                                }}
                              >
                                <span
                                  className="w-1.5 h-1.5 rounded-full"
                                  style={{ background: "var(--acc)" }}
                                />
                                守护目标
                              </span>
                            )}
                          </div>
                        )}
                      </div>
                      {!isRenaming && (
                        <span className="text-[10.5px] mut flex-none whitespace-nowrap font-mono">
                          {preset.savedAt.slice(5)}
                        </span>
                      )}
                    </div>

                    <div className="flex flex-wrap gap-1.5">
                      {tokens.map((tk, i) => (
                        <span
                          key={i}
                          className="text-[11px] px-2 py-0.5 rounded-md border bd mut truncate max-w-full"
                          style={{ background: "var(--card)" }}
                        >
                          {tk}
                        </span>
                      ))}
                    </div>
                  </div>

                  <div
                    className="flex items-center justify-between gap-1.5 pt-2 border-t bd"
                    onClick={(e) => e.stopPropagation()}
                  >
                    <button
                      type="button"
                      disabled={guardBusy}
                      onClick={() => onApplySavedNetwork(preset.id)}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg text-[11.5px] font-medium cursor-pointer transition-all active:scale-95"
                      style={{
                        background: "color-mix(in srgb, var(--acc) 14%, transparent)",
                        color: "var(--acc)",
                      }}
                      title="切换到此常用网络并立即清理恢复"
                    >
                      <Play size={11} />
                      一键应用
                    </button>

                    <div className="flex items-center gap-1">
                      <button
                        type="button"
                        disabled={savingNetwork || guardBusy}
                        onClick={() => {
                          if (confirmingOverwrite) {
                            setConfirmAction(null);
                            onOverwriteSavedNetwork(preset.id);
                          } else {
                            setConfirmAction({ id: preset.id, kind: "overwrite" });
                          }
                        }}
                        className="inline-flex items-center gap-1 px-2 py-1 rounded-lg border bd text-[11px] cursor-pointer hover:border-[var(--bd-strong)] transition-colors"
                        style={
                          confirmingOverwrite
                            ? {
                                background: "color-mix(in srgb, var(--warn) 16%, var(--card))",
                                borderColor: "color-mix(in srgb, var(--warn) 55%, transparent)",
                                color: "var(--warn)",
                              }
                            : { background: "var(--card)", color: "var(--mut)" }
                        }
                        title="用当前网络状态覆写更新此快照"
                      >
                        <RefreshCw size={10.5} />
                        {confirmingOverwrite ? "确认覆写?" : "覆写"}
                      </button>
                      <button
                        type="button"
                        disabled={guardBusy}
                        onClick={() => {
                          setConfirmAction(null);
                          setEditingPresetId(preset.id);
                          setEditingPresetName(preset.name);
                        }}
                        className="inline-flex items-center px-1.5 py-1 rounded-lg border bd text-[11px] cursor-pointer hover:border-[var(--bd-strong)] transition-colors mut"
                        style={{ background: "var(--card)" }}
                        title="重命名此常用网络"
                      >
                        <Pencil size={10.5} />
                      </button>
                      <button
                        type="button"
                        disabled={guardBusy}
                        onClick={() => {
                          if (confirmingDelete) {
                            setConfirmAction(null);
                            onDeleteSavedNetwork(preset.id);
                          } else {
                            setConfirmAction({ id: preset.id, kind: "delete" });
                          }
                        }}
                        className="inline-flex items-center gap-1 px-1.5 py-1 rounded-lg border bd text-[11px] cursor-pointer hover:border-[var(--err)] transition-colors"
                        style={
                          confirmingDelete
                            ? {
                                background: "color-mix(in srgb, var(--err) 16%, var(--card))",
                                borderColor: "color-mix(in srgb, var(--err) 55%, transparent)",
                                color: "var(--err)",
                              }
                            : { background: "var(--card)", color: "var(--mut)" }
                        }
                        title="删除此常用网络"
                      >
                        <Trash2 size={10.5} />
                        {confirmingDelete && <span>确认?</span>}
                      </button>
                    </div>
                  </div>
                </div>
              );
            })}

            {/* Always-visible dashed "+ Save Current Network" card so 1-preset layouts look balanced */}
            <button
              type="button"
              disabled={savingNetwork || guardBusy}
              onClick={onOpenSaveNetwork}
              className="rounded-xl border border-dashed bd p-4 flex flex-col items-center justify-center gap-1.5 min-h-[118px] cursor-pointer mut hover:border-[var(--acc)] hover:text-[var(--fg)] transition-all duration-200 active:scale-[0.985]"
              style={{ background: "color-mix(in srgb, var(--card2) 55%, transparent)" }}
            >
              <div
                className="w-8 h-8 rounded-full flex items-center justify-center"
                style={{ background: "var(--card)", border: "1px solid var(--bd)" }}
              >
                {savingNetwork ? (
                  <Loader2 size={15} className="animate-spin" style={{ color: "var(--acc)" }} />
                ) : savedJustNow ? (
                  <Check size={15} style={{ color: "var(--ok)" }} />
                ) : (
                  <BookmarkPlus size={15} style={{ color: "var(--acc)" }} />
                )}
              </div>
              <div className="text-[12.5px] font-medium">
                {savedJustNow ? "已保存快照" : "保存当前网络为新场景"}
              </div>
              <div className="text-[11px] mut">
                如：公司内网 / 家里直连 / 日本静态
              </div>
            </button>
          </div>

          {guardBusy && (
            <div className="mt-3 pt-3 border-t bd fade-expand space-y-2.5">
              <div className="guard-shimmer-bar" />
              <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                {(
                  [
                    ["checking", "1. 检测连通性"],
                    ["cleaning", "2. 清理异常网络"],
                    ["restoring", "3. 恢复常用状态"],
                    ["verifying", "4. 校验网络双通"],
                  ] as [GuardStage, string][]
                ).map(([stageKey, label], idx) => {
                  const order: GuardStage[] = ["checking", "cleaning", "restoring", "verifying", "done"];
                  const curIdx = order.indexOf(guardStage);
                  const isActive = guardStage === stageKey;
                  const isDone = curIdx > idx;
                  return (
                    <div
                      key={stageKey}
                      className="rounded-lg border bd px-2.5 py-1.5 flex items-center gap-1.5 text-[11.5px] transition-all duration-300"
                      style={{
                        background: isActive
                          ? "color-mix(in srgb, var(--acc) 14%, var(--card2))"
                          : "var(--card2)",
                        borderColor: isActive
                          ? "color-mix(in srgb, var(--acc) 55%, transparent)"
                          : undefined,
                        opacity: isActive || isDone ? 1 : 0.55,
                      }}
                    >
                      {isActive ? (
                        <Loader2 size={12} className="animate-spin flex-none" style={{ color: "var(--acc)" }} />
                      ) : isDone ? (
                        <Check size={12} className="flex-none" style={{ color: "var(--ok)" }} />
                      ) : (
                        <span className="w-1.5 h-1.5 rounded-full bg-current opacity-40 flex-none" />
                      )}
                      <span className="truncate font-medium">{label}</span>
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          {!guardBusy && guardResult && (
            <div
              className="mt-3 pt-2.5 border-t bd fade-expand flex flex-wrap items-center justify-between gap-2 text-[12px]"
            >
              <div className="flex items-center gap-2 min-w-0">
                <span
                  className="w-2 h-2 rounded-full flex-none"
                  style={{
                    background: guardResult.verified ? "var(--ok)" : "var(--warn)",
                  }}
                />
                <span className="font-medium truncate">{guardResult.summary}</span>
              </div>
              <div className="flex flex-wrap gap-1.5">
                {guardResult.steps.map((st, i) => (
                  <span key={i} className="tag !py-0 text-[11px] mut">
                    {st}
                  </span>
                ))}
              </div>
            </div>
          )}
          {!guardBusy && lastLockEvent && settings.networkLockEnabled && (
            <div className="mt-2.5 pt-2 border-t bd fade-expand flex items-center justify-between gap-2 text-[11.5px] mut">
              <span className="inline-flex items-center gap-1.5 truncate">
                <Lock size={11} style={{ color: "var(--ok)" }} />
                <span>
                  最近拦截（{lastLockEvent.healedAt}）：{lastLockEvent.reason}
                </span>
              </span>
              <span className="tag !py-0 text-[10.5px]">累计 {lastLockEvent.healCount} 次</span>
            </div>
          )}
        </div>

        {/* Quick Per-Browser Proxy Toggles */}
        {browserRoutes.length > 0 && (
          <div className="card p-4 span-all">
            <div className="flex flex-wrap items-center justify-between gap-2 mb-3">
              <div className="flex items-center gap-2">
                <Compass size={15} className="mut" />
                <span className="font-semibold">{t("appSplitProxy")}</span>
                {activeBrowserCount > 0 && (
                  <span
                    className="tag !py-0"
                    style={{
                      color: "var(--ok)",
                      borderColor:
                        "color-mix(in srgb, var(--ok) 45%, transparent)",
                    }}
                  >
                    {activeBrowserCount} {t("activeCount")}
                  </span>
                )}
              </div>
              <button
                type="button"
                className="btn text-xs"
                onClick={onGoRules}
              >
                {t("manageSplit")}
                <ChevronRight size={13} />
              </button>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2.5">
              {browserRoutes.map((br) => (
                <div
                  key={br.id}
                  className={`node !cursor-default flex flex-col gap-2.5 !p-3 ${
                    br.enabled ? "sel" : ""
                  }`}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-medium text-[13px] truncate flex items-center gap-1.5">
                      <span
                        className="w-1.5 h-1.5 rounded-full flex-none"
                        style={{
                          background: br.enabled ? "var(--ok)" : "var(--mut)",
                          opacity: br.enabled ? 1 : 0.45,
                        }}
                      />
                      <span className="truncate">{br.name}</span>
                    </span>
                    <div
                      className={`tog ${br.enabled ? "on" : ""} ${
                        busySwitches[`browser:${br.id}`] ? "busy" : ""
                      }`}
                      style={{ transform: "scale(0.84)", transformOrigin: "right center" }}
                      onClick={() =>
                        onUpdateBrowserRoute(br.id, { enabled: !br.enabled })
                      }
                    />
                  </div>
                  <Select
                    compact
                    className="w-full"
                    value={br.targetProxy}
                    onChange={(val) =>
                      onUpdateBrowserRoute(br.id, { targetProxy: val })
                    }
                    options={Array.from(
                      new Set([br.targetProxy, ...targetOptions])
                    ).map((opt) => ({ value: opt, label: opt }))}
                  />
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Native Network Health & AI Unlock Check */}
        <div className="card p-4 span-all">
          <div className="flex flex-wrap justify-between items-center gap-2 mb-3.5">
            <div className="flex items-center gap-2">
              <ShieldCheck size={16} style={{ color: "var(--acc)" }} />
              <span className="font-semibold text-[14px]">{t("netHealth")}</span>
              {ipHealth && (
                <span
                  className="tag !py-0.5"
                  style={{
                    color:
                      !ipHealth.isHosting && !ipHealth.isProxy
                        ? "var(--ok)"
                        : ipHealth.isProxy
                        ? "var(--err)"
                        : "var(--warn)",
                  }}
                >
                  {ipHealth.ipTypeLabel}
                </span>
              )}
            </div>
            <button
              type="button"
              className="btn pri text-xs"
              onClick={onProbeSites}
              disabled={probingSites}
            >
              <RefreshCw
                size={13}
                className={probingSites ? "animate-spin" : ""}
              />
              {probingSites ? t("checking") : t("runCheck")}
            </button>
          </div>

          {ipHealth && (
            <div
              className="rounded-xl border bd px-4 py-3 mb-3.5 flex flex-wrap items-center gap-4"
              style={{ background: "var(--card2)" }}
            >
              <div className="flex items-center gap-3 pr-4 md:border-r bd">
                <div className="min-w-0">
                  <div className="text-[12px] mut">网络探测</div>
                  <div
                    className="text-[13px] font-medium mt-0.5 max-w-[260px] truncate"
                    title={ipHealth.claudeVerdict}
                  >
                    {ipHealth.claudeVerdict}
                  </div>
                </div>
              </div>

              {/* Dual-Exit IP Strip */}
              <div className="flex-1 min-w-[240px] grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div className="min-w-0">
                  <div className="text-[11.5px] mut">{t("proxyExit")}</div>
                  <div className="font-mono font-semibold text-[14px] tabular-nums mt-0.5 truncate">
                    {ipHealth.proxyIp}
                  </div>
                  <div
                    className="text-[11.5px] mut truncate"
                    title={`${ipHealth.isp} ${ipHealth.asn}`}
                  >
                    {ipHealth.country} {ipHealth.city} · {ipHealth.isp}
                  </div>
                </div>
                <div className="min-w-0 sm:border-l bd sm:pl-4">
                  <div className="text-[11.5px] mut">{t("directLocal")}</div>
                  <div className="font-mono font-semibold text-[14px] tabular-nums mt-0.5 truncate">
                    {ipHealth.directIp}
                  </div>
                  <div className="text-[11.5px] mut truncate">
                    {ipHealth.directLocation}
                  </div>
                </div>
              </div>
            </div>
          )}

          <div className="g-sites">
            {(ipHealth?.services?.length ? ipHealth.services : sites).map((s) => {
              const badgeColor =
                s.status === "restricted" || s.status === "timeout"
                  ? "var(--err)"
                  : s.status === "unknown"
                  ? "var(--warn)"
                  : s.status === "unlocked"
                  ? "var(--ok)"
                  : delayColor(s.delayMs);
              return (
                <div
                  key={s.name}
                  className="rounded-xl border bd px-3 py-2.5 flex flex-col justify-between gap-2"
                  style={{ background: "var(--card2)" }}
                >
                  <div className="flex items-center justify-between gap-1.5">
                    <span className="text-[13px] font-medium truncate">
                      {s.name}
                    </span>
                    <span
                      className="w-2 h-2 rounded-full flex-none"
                      style={{ background: badgeColor }}
                    />
                  </div>
                  <div className="flex items-baseline justify-between gap-1">
                    <span
                      className="font-mono font-semibold tabular-nums text-[14.5px] leading-none"
                      style={{ color: badgeColor }}
                    >
                      {s.delayMs && s.delayMs > 0 ? (
                        <>
                          {s.delayMs}
                          <span className="text-[10.5px] font-normal mut ml-0.5">
                            ms
                          </span>
                        </>
                      ) : (
                        <span className="text-[12px] font-normal">
                          {delayText(s.delayMs)}
                        </span>
                      )}
                    </span>
                    {s.note && (
                      <span
                        className="text-[11px] mut truncate max-w-[78px]"
                        title={s.note}
                      >
                        {s.note}
                      </span>
                    )}
                  </div>
                </div>
              );
            })}
          </div>

          {ipHealth?.diagnostics && ipHealth.diagnostics.length > 0 && (
            <div className="mt-3.5 pt-3 border-t bd">
              <div className="text-[12px] font-medium mut mb-2">
                {t("diagTitle")}
              </div>
              <div className="space-y-2">
                {ipHealth.diagnostics.map((d, idx) => {
                  const dotColor =
                    d.level === "error"
                      ? "var(--err)"
                      : d.level === "warn"
                      ? "var(--warn)"
                      : "var(--ok)";
                  return (
                    <div
                      key={idx}
                      className="rounded-xl border bd px-3 py-2 flex items-start gap-2.5 text-[12px]"
                      style={{ background: "var(--card2)" }}
                    >
                      <span
                        className="w-2 h-2 rounded-full flex-none mt-1.5"
                        style={{ background: dotColor }}
                      />
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                          <span className="font-medium text-[var(--fg)]">
                            {d.title}
                          </span>
                          <span className="text-[11.5px] mut">{d.detail}</span>
                        </div>
                        {d.suggestion && (
                          <div
                            className="text-[11.5px] mt-1"
                            style={{ color: dotColor }}
                          >
                            排查建议：{d.suggestion}
                          </div>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
