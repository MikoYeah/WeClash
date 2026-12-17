import { useEffect, useState, type ReactNode } from "react";
import { Check, Cloud, Cpu, Globe2, Loader2, Network, RefreshCw, RotateCcw, Shield, SlidersHorizontal, Wrench } from "lucide-react";
import { checkAppUpdate, exportBackup, importBackup, installAppUpdate, isTauriEnv, webdavBackupPull, webdavBackupPush } from "../api/backend";
import type { AppStateSnapshot, UpdateInfo } from "../types";
import { Select } from "../components/Select";
import { createT, LANGUAGE_OPTIONS, type I18nKey } from "../i18n";
import type { AccentTheme, AppLanguage, AppSettings, BgEffect, CoreStatus, TunStack } from "../types";

const ICON_OPTIONS: { id: AppSettings["appIcon"]; key: I18nKey }[] = [
  { id: "auto", key: "iconAuto" },
  { id: "paper", key: "iconPaper" },
  { id: "obsidian", key: "iconObsidian" },
  { id: "aurora", key: "iconAurora" },
  { id: "cobalt", key: "iconCobalt" },
];

const PALETTE_OPTIONS: { id: AccentTheme; label: string; grad: string }[] = [
  { id: "aurora", label: "Aurora", grad: "linear-gradient(135deg,#6e8bff,#a86bff)" },
  { id: "midnight", label: "Midnight", grad: "linear-gradient(135deg,#38bdf8,#6366f1)" },
  { id: "emerald", label: "Emerald", grad: "linear-gradient(135deg,#10b981,#06b6d4)" },
  { id: "sunset", label: "Sunset", grad: "linear-gradient(135deg,#f97316,#ec4899)" },
  { id: "rose", label: "Rose", grad: "linear-gradient(135deg,#f43f5e,#a855f7)" },
];

const BG_EFFECT_OPTIONS: { id: BgEffect; key: I18nKey }[] = [
  { id: "none", key: "effectNone" },
  { id: "snow", key: "effectSnow" },
  { id: "aurora", key: "effectAurora" },
  { id: "stars", key: "effectStars" },
];

interface SettingsProps {
  settings: AppSettings;
  core: CoreStatus;
  isDemo: boolean;
  updatingGeo: boolean;
  repairing: boolean;
  resetting: boolean;
  onPatch: (next: AppSettings) => void;
  onToggleTun: () => void;
  onForceRepair: () => void;
  onForceReset: () => void;
  onToggleDemoMode: () => void;
  onUpdateGeo: () => void;
  onInstallHelper: () => void;
  onUninstallHelper: () => void;
  onSnapshot?: (s: AppStateSnapshot) => void;
  onToast?: (msg: string) => void;
  detectedUpdate?: UpdateInfo | null;
  onUpdateDetected?: (info: UpdateInfo) => void;
}

function Section({
  title,
  icon,
  badge,
  children,
}: {
  title: string;
  icon: ReactNode;
  badge?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="card overflow-hidden">
      <div className="flex items-center justify-between gap-2 px-4 py-3 border-b bd">
        <div className="flex items-center gap-2 font-semibold text-[13.5px]">
          <span className="mut">{icon}</span>
          <span>{title}</span>
        </div>
        {badge}
      </div>
      <div className="px-4">{children}</div>
    </div>
  );
}

function Row({
  title,
  desc,
  control,
}: {
  title: string;
  desc?: string;
  control: ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-4 py-3 border-b bd last:border-0">
      <div className="min-w-0">
        <div className="leading-snug">{title}</div>
        {desc && <div className="text-[11px] mut mt-0.5 leading-snug">{desc}</div>}
      </div>
      <div className="flex-none max-w-[60%]">{control}</div>
    </div>
  );
}

export function Settings({
  settings,
  core,
  isDemo,
  updatingGeo,
  repairing,
  resetting,
  onPatch,
  onToggleTun,
  onForceRepair,
  onForceReset,
  onToggleDemoMode,
  onUpdateGeo,
  onInstallHelper,
  onUninstallHelper,
  onSnapshot,
  onToast,
  detectedUpdate,
  onUpdateDetected,
}: SettingsProps) {
  const [syncBusy, setSyncBusy] = useState("");
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(detectedUpdate ?? null);
  useEffect(() => {
    if (detectedUpdate) setUpdateInfo(detectedUpdate);
  }, [detectedUpdate]);
  const runSync = async (key: string, fn: () => Promise<void>) => {
    if (!isTauriEnv()) { onToast?.("预览模式不可用"); return; }
    setSyncBusy(key);
    try { await fn(); } catch (e: any) { onToast?.(String(e)); }
    finally { setSyncBusy(""); }
  };
  const t = createT(settings.language);
  const patch = (partial: Partial<AppSettings>) =>
    onPatch({ ...settings, ...partial });
  const patchTun = (partial: Partial<AppSettings["tun"]>) =>
    onPatch({ ...settings, tun: { ...settings.tun, ...partial } });
  const patchDns = (partial: Partial<AppSettings["dns"]>) =>
    onPatch({ ...settings, dns: { ...settings.dns, ...partial } });

  return (
    <div>
      <div className="flex flex-wrap items-end justify-between gap-3 mb-4">
        <div>
          <div className="text-[22px] font-semibold tracking-tight leading-tight">{t("settingsTitle")}</div>
          <div className="text-[12.5px] mut mt-1">
            {t("settingsSub")}
          </div>
        </div>
      </div>

      <div className="g-settings">
        {/* Left column */}
        <div className="space-y-3.5 min-w-0">
          <Section title={t("secGeneral")} icon={<SlidersHorizontal size={15} />}>
            <Row
              title={t("language")}
              desc={t("languageDesc")}
              control={
                <Select
                  compact
                  className="w-36"
                  value={settings.language || "en"}
                  onChange={(val) => patch({ language: val as AppLanguage })}
                  options={LANGUAGE_OPTIONS.map((o) => ({
                    value: o.id,
                    label: o.label,
                  }))}
                />
              }
            />
            <Row
              title={t("autoLaunch")}
              control={
                <div
                  className={`tog ${settings.autoLaunch ? "on" : ""}`}
                  onClick={() => patch({ autoLaunch: !settings.autoLaunch })}
                />
              }
            />
            <Row
              title={t("silentStart")}
              desc={t("silentStartDesc")}
              control={
                <div
                  className={`tog ${settings.silentStart ? "on" : ""}`}
                  onClick={() => patch({ silentStart: !settings.silentStart })}
                />
              }
            />
            <Row
              title={t("navLayout")}
              desc={t("navLayoutDesc")}
              control={
                <div className="seg">
                  {(
                    [
                      ["dock", t("layoutDock")],
                      ["top", t("layoutTop")],
                    ] as const
                  ).map(([k, label]) => (
                    <button
                      key={k}
                      className={(settings.navLayout || "dock") === k ? "on" : ""}
                      onClick={() => patch({ navLayout: k })}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              }
            />
            <Row
              title="显示「IP 纯净度体检」标签页"
              desc="在导航栏开启独立的 IP 纯净度、AI 信任分、DNS/WebRTC 泄露与指纹体检面板"
              control={
                <div
                  className={`tog ${settings.showIpCheckTab !== false ? "on" : ""}`}
                  onClick={() =>
                    patch({ showIpCheckTab: settings.showIpCheckTab === false })
                  }
                />
              }
            />
            <Row
              title={t("appearance")}
              control={
                <div className="seg">
                  {(
                    [
                      ["dark", t("dark")],
                      ["light", t("light")],
                      ["system", t("followSys")],
                    ] as const
                  ).map(([k, label]) => (
                    <button
                      key={k}
                      className={settings.theme === k ? "on" : ""}
                      onClick={() => patch({ theme: k })}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              }
            />
            <Row
              title={t("bgEffect")}
              desc={t("bgEffectDesc")}
              control={
                <div className="seg">
                  {BG_EFFECT_OPTIONS.map((opt) => (
                    <button
                      key={opt.id}
                      className={(settings.bgEffect || "snow") === opt.id ? "on" : ""}
                      onClick={() => patch({ bgEffect: opt.id })}
                    >
                      {t(opt.key)}
                    </button>
                  ))}
                </div>
              }
            />
            <div className="py-3 border-b bd">
              <div className="mb-2">
                <div className="leading-snug">{t("accentTheme")}</div>
                <div className="text-[11px] mut mt-0.5">
                  {t("accentThemeDesc")}
                </div>
              </div>
              <div className="grid grid-cols-5 gap-2">
                {PALETTE_OPTIONS.map((p) => {
                  const active = (settings.accentTheme || "aurora") === p.id;
                  return (
                    <button
                      key={p.id}
                      type="button"
                      onClick={() => patch({ accentTheme: p.id })}
                      className={`node flex flex-col items-center gap-1.5 !p-2 relative ${
                        active ? "sel" : ""
                      }`}
                    >
                      <span
                        className="w-6 h-6 rounded-full shadow-md"
                        style={{ background: p.grad }}
                      />
                      <span className="text-[11px] truncate w-full text-center">
                        {p.label}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
            <Row
              title={t("traySpeed")}
              control={
                <div
                  className={`tog ${settings.showSpeedInTray ? "on" : ""}`}
                  onClick={() =>
                    patch({ showSpeedInTray: !settings.showSpeedInTray })
                  }
                />
              }
            />
            <div className="py-3 border-t bd">
              <div className="flex items-center justify-between mb-2.5">
                <div>
                  <div className="leading-snug">{t("appIcon")}</div>
                  <div className="text-[11px] mut mt-0.5">
                    {t("appIconDesc")}
                  </div>
                </div>
              </div>
              <div className="grid grid-cols-5 gap-2">
                {ICON_OPTIONS.map((opt) => {
                  const active = (settings.appIcon || "auto") === opt.id;
                  const label = t(opt.key);
                  const isLightUi =
                    settings.theme === "light" ||
                    (settings.theme === "system" &&
                      window.matchMedia("(prefers-color-scheme: light)").matches);
                  const previewId =
                    opt.id === "auto"
                      ? isLightUi
                        ? "paper"
                        : "obsidian"
                      : opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() => patch({ appIcon: opt.id })}
                      className={`node flex flex-col items-center gap-1.5 !p-2 relative ${
                        active ? "sel" : ""
                      }`}
                    >
                      <img
                        src={`/icons/${previewId}.png`}
                        alt={label}
                        className="w-10 h-10 object-contain"
                      />
                      <span className="text-[11px] truncate w-full text-center">
                        {label}
                      </span>
                      {active && (
                        <span
                          className="absolute top-1.5 right-1.5 w-4 h-4 rounded-full flex items-center justify-center text-white"
                          style={{ background: "var(--acc)" }}
                        >
                          <Check size={10} strokeWidth={3} />
                        </span>
                      )}
                    </button>
                  );
                })}
              </div>
            </div>
          </Section>

          <Section title={t("secNetwork")} icon={<Network size={15} />}>
            <Row
              title={t("mixedPort")}
              desc={t("mixedPortDesc")}
              control={
                <input
                  type="number"
                  className="inp w-24 text-right font-mono tabular-nums"
                  key={settings.mixedPort}
                  defaultValue={settings.mixedPort}
                  onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }}
                  onBlur={(e) => {
                    const value = Number(e.target.value);
                    e.target.value = String(settings.mixedPort);
                    if (Number.isInteger(value) && value > 0 && value <= 65535 && value !== settings.mixedPort) patch({mixedPort: value});
                  }}
                />
              }
            />
            <Row
              title={t("allowLan")}
              control={
                <div
                  className={`tog ${settings.allowLan ? "on" : ""}`}
                  onClick={() => patch({ allowLan: !settings.allowLan })}
                />
              }
            />
            <Row
              title="IPv6"
              control={
                <div
                  className={`tog ${settings.ipv6 ? "on" : ""}`}
                  onClick={() => patch({ ipv6: !settings.ipv6 })}
                />
              }
            />
            <Row
              title={t("bypass")}
              desc={t("bypassDesc")}
              control={
                <input
                  className="inp w-52 max-w-full text-xs font-mono"
                  key={settings.bypass}
                  defaultValue={settings.bypass}
                  onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }}
                  onBlur={(e) => {
                    const value = e.target.value.trim();
                    e.target.value = settings.bypass;
                    if (value !== settings.bypass) patch({ bypass: value });
                  }}
                />
              }
            />
            <Row
              title={t("forceRepair")}
              desc={t("forceRepairDesc")}
              control={
                <button
                  type="button"
                  className="btn text-xs"
                  disabled={repairing || resetting}
                  onClick={onForceRepair}
                >
                  {repairing ? (
                    <Loader2 size={13} className="animate-spin" />
                  ) : (
                    <Wrench size={13} />
                  )}
                  <span>{repairing ? t("repairing") : t("forceRepair")}</span>
                </button>
              }
            />
            <Row
              title={t("forceReset")}
              desc={t("forceResetDesc")}
              control={
                <button
                  type="button"
                  className="btn text-xs"
                  disabled={repairing || resetting}
                  onClick={onForceReset}
                >
                  {resetting ? (
                    <Loader2 size={13} className="animate-spin" />
                  ) : (
                    <RotateCcw size={13} />
                  )}
                  <span>{resetting ? t("resetting") : t("forceReset")}</span>
                </button>
              }
            />
          </Section>

          <Section title={t("secDns")} icon={<Globe2 size={15} />}>
            <Row
              title={t("dnsOverride")}
              control={
                <div
                  className={`tog ${settings.dns.enable ? "on" : ""}`}
                  onClick={() => patchDns({ enable: !settings.dns.enable })}
                />
              }
            />
            <Row
              title={t("enhancedMode")}
              control={
                <div className="seg">
                  {(["fake-ip", "redir-host"] as const).map((m) => (
                    <button
                      key={m}
                      className={settings.dns.enhancedMode === m ? "on" : ""}
                      onClick={() => patchDns({ enhancedMode: m })}
                    >
                      {m}
                    </button>
                  ))}
                </div>
              }
            />
            <Row
              title={t("upstreamDns")}
              control={
                <input
                  className="inp w-52 max-w-full text-xs font-mono"
                  key={settings.dns.upstream}
                  defaultValue={settings.dns.upstream}
                  onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }}
                  onBlur={(e) => {
                    const value = e.target.value.trim();
                    e.target.value = settings.dns.upstream;
                    if (value !== settings.dns.upstream) patchDns({ upstream: value });
                  }}
                />
              }
            />
          </Section>
        </div>

        {/* Right column */}
        <div className="space-y-3.5 min-w-0">
          <Section
            title={t("secTun")}
            icon={<Shield size={15} />}
            badge={
              settings.tun.enable ? (
                <span
                  className="tag"
                  style={{
                    color: "var(--ok)",
                    borderColor: "color-mix(in srgb, var(--ok) 45%, transparent)",
                  }}
                >
                  {settings.tun.device} · {t("running")}
                  {core.adopted ? ` · ${t("coreAdopted")}` : ""}
                </span>
              ) : (
                <span className="tag mut">{t("effectNone")}</span>
              )
            }
          >
            <Row
              title={t("enableTun")}
              desc={t("enableTunDesc")}
              control={
                <div
                  className={`tog ${settings.tun.enable ? "on" : ""}`}
                  onClick={onToggleTun}
                />
              }
            />
            <Row
              title={t("tunStack")}
              desc={t("tunStackDesc")}
              control={
                <div className="seg">
                  {(["Mixed", "gVisor", "System"] as TunStack[]).map((st) => (
                    <button
                      key={st}
                      className={settings.tun.stack === st ? "on" : ""}
                      onClick={() => patchTun({ stack: st })}
                    >
                      {st}
                    </button>
                  ))}
                </div>
              }
            />
            <Row
              title={t("tunNic")}
              desc={t("tunNicDesc")}
              control={
                <input
                  className="inp w-28 text-right font-mono"
                  key={settings.tun.device}
                  defaultValue={settings.tun.device}
                  onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }}
                  onBlur={(e) => {
                    const value = e.target.value.trim();
                    e.target.value = settings.tun.device;
                    if (value !== settings.tun.device) patchTun({ device: value });
                  }}
                />
              }
            />
            <Row
              title={t("autoRoute")}
              desc={t("autoRouteDesc")}
              control={
                <div
                  className={`tog ${settings.tun.autoRoute ? "on" : ""}`}
                  onClick={() =>
                    patchTun({ autoRoute: !settings.tun.autoRoute })
                  }
                />
              }
            />
            <Row
              title={t("strictRoute")}
              desc={t("strictRouteDesc")}
              control={
                <div
                  className={`tog ${settings.tun.strictRoute ? "on" : ""}`}
                  onClick={() =>
                    patchTun({ strictRoute: !settings.tun.strictRoute })
                  }
                />
              }
            />
            <Row
              title={t("dnsHijack")}
              desc={t("dnsHijackDesc")}
              control={
                <div
                  className={`tog ${settings.tun.dnsHijack ? "on" : ""}`}
                  onClick={() =>
                    patchTun({ dnsHijack: !settings.tun.dnsHijack })
                  }
                />
              }
            />
            <Row
              title={t("tunMtu")}
              desc={t("tunMtuDesc")}
              control={
                <input
                  className="inp w-28 text-right font-mono"
                  key={settings.tun.mtu}
                  defaultValue={settings.tun.mtu}
                  inputMode="numeric"
                  onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }}
                  onBlur={(e) => {
                    const value = parseInt(e.target.value, 10);
                    e.target.value = String(settings.tun.mtu);
                    if (Number.isFinite(value) && value >= 576 && value <= 9000 && value !== settings.tun.mtu)
                      patchTun({ mtu: value });
                  }}
                />
              }
            />
            <Row
              title={t("tunNat")}
              desc={t("tunNatDesc")}
              control={
                <div
                  className={`tog ${settings.tun.endpointIndependentNat ? "on" : ""}`}
                  onClick={() =>
                    patchTun({ endpointIndependentNat: !settings.tun.endpointIndependentNat })
                  }
                />
              }
            />
            <Row
              title={t("tunRouteExclude")}
              desc={t("tunRouteExcludeDesc")}
              control={
                <input
                  className="inp w-44 text-right font-mono"
                  key={settings.tun.routeExcludeAddress}
                  defaultValue={settings.tun.routeExcludeAddress}
                  placeholder="203.0.113.0/24"
                  onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }}
                  onBlur={(e) => {
                    const value = e.target.value.trim();
                    e.target.value = settings.tun.routeExcludeAddress;
                    if (value !== settings.tun.routeExcludeAddress)
                      patchTun({ routeExcludeAddress: value });
                  }}
                />
              }
            />
            <Row
              title={t("helperService")}
              desc={
                core.tunHelperNeedsUpdate
                  ? "检测到内核版本或路径变更，请刷新特权服务以免 TUN 启动失败"
                  : t("helperServiceDesc")
              }
              control={
                core.tunHelperInstalled ? (
                  <div className="flex items-center gap-2 flex-wrap justify-end">
                    {core.tunHelperNeedsUpdate ? (
                      <>
                        <span className="text-xs font-medium" style={{ color: "var(--warn)" }}>
                          ● 需更新服务
                        </span>
                        <button className="btn pri text-xs" onClick={onInstallHelper}>
                          更新服务
                        </button>
                      </>
                    ) : (
                      <span className="text-xs" style={{ color: "var(--ok)" }}>
                        ● {t("installed")}
                      </span>
                    )}
                    <button className="btn text-xs" onClick={onUninstallHelper}>
                      {t("uninstall")}
                    </button>
                  </div>
                ) : (
                  <button className="btn pri text-xs" onClick={onInstallHelper}>
                    {t("installService")}
                  </button>
                )
              }
            />
          </Section>

          <Section
            title={t("secCore")}
            icon={<Cpu size={15} />}
            badge={
              <span
                className="tag"
                style={{
                  color: !isDemo ? "var(--ok)" : "var(--warn)",
                }}
              >
                {!isDemo ? t("realCore") : t("demoMode")}
              </span>
            }
          >
            <Row
              title={t("demoMode")}
              desc={
                !core.binaryFound
                  ? "mihomo core not found"
                  : isDemo
                  ? "Simulated data only; host network untouched"
                  : "Off · driving live mihomo core"
              }
              control={
                <div
                  className={`tog ${isDemo ? "on" : ""} ${
                    !core.binaryFound ? "opacity-60" : ""
                  }`}
                  onClick={onToggleDemoMode}
                />
              }
            />
            <Row
              title="mihomo"
              desc={
                core.binaryPath
                  ? core.binaryPath
                  : "pnpm fetch-core"
              }
              control={
                <span className="font-mono text-xs mut truncate max-w-[160px] block">
                  {core.version}
                </span>
              }
            />
            <Row
              title={t("autoUpdateSub")}
              desc={t("autoUpdateSubDesc")}
              control={
                <div className="seg">
                  {(
                    [
                      [0, t("manual")],
                      [6, "6h"],
                      [12, "12h"],
                      [24, "24h"],
                    ] as const
                  ).map(([h, label]) => (
                    <button
                      key={h}
                      className={(settings.autoUpdateSubHours ?? 12) === h ? "on" : ""}
                      onClick={() => patch({ autoUpdateSubHours: h })}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              }
            />
            <Row
              title={t("geoDb")}
              desc={`Country.mmdb · ${core.geoUpdatedAt || "-"}`}
              control={
                <button
                  type="button"
                  className="btn text-xs"
                  disabled={updatingGeo}
                  onClick={onUpdateGeo}
                >
                  <RefreshCw
                    size={13}
                    className={updatingGeo ? "animate-spin" : ""}
                  />
                  {updatingGeo ? t("updating") : t("updateNow")}
                </button>
              }
            />
            <Row
              title={t("extController")}
              desc={`${core.controllerUrl} · REST + WebSocket`}
              control={
                <span className="font-mono text-xs mut">
                  {core.platform}-{core.arch}
                </span>
              }
            />
          </Section>
          <Section title={t("secSync")} icon={<Cloud size={15} />}>
            <Row
              title={t("exportBackup")}
              desc="settings + profiles + overrides → ~/Downloads"
              control={
                <div className="flex gap-2">
                  <button type="button" className="btn text-xs" disabled={!!syncBusy}
                    onClick={() => runSync("export", async () => onToast?.(await exportBackup()))}>
                    {t("exportBackup")}
                  </button>
                  <button type="button" className="btn text-xs" disabled={!!syncBusy}
                    onClick={() => runSync("import", async () => { onSnapshot?.(await importBackup()); onToast?.("备份已恢复"); })}>
                    {t("importBackup")}
                  </button>
                </div>
              }
            />
            <Row
              title="WebDAV URL"
              desc="https://dav.example.com/remote.php/dav/files/user/"
              control={
                <input className="inp w-52 text-right font-mono" key={settings.webdavUrl ?? ""}
                  defaultValue={settings.webdavUrl ?? ""} placeholder="https://…"
                  onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }}
                  onBlur={(e) => { const v = e.target.value.trim(); if (v !== (settings.webdavUrl ?? "")) patch({ webdavUrl: v }); }} />
              }
            />
            <Row
              title="WebDAV"
              desc="username / password"
              control={
                <div className="flex gap-2">
                  <input className="inp w-24 text-right" key={settings.webdavUser ?? ""}
                    defaultValue={settings.webdavUser ?? ""} placeholder="user"
                    onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }}
                    onBlur={(e) => { const v = e.target.value.trim(); if (v !== (settings.webdavUser ?? "")) patch({ webdavUser: v }); }} />
                  <input className="inp w-24 text-right" type="password" key={settings.webdavPassword ?? ""}
                    defaultValue={settings.webdavPassword ?? ""} placeholder="password"
                    onKeyDown={(e) => { if (e.key === "Enter") e.currentTarget.blur(); }}
                    onBlur={(e) => { const v = e.target.value; if (v !== (settings.webdavPassword ?? "")) patch({ webdavPassword: v }); }} />
                </div>
              }
            />
            <Row
              title="WebDAV"
              desc="weclash-backup.json"
              control={
                <div className="flex gap-2">
                  <button type="button" className="btn text-xs" disabled={!!syncBusy}
                    onClick={() => runSync("push", async () => onToast?.(await webdavBackupPush()))}>
                    {t("webdavPush")}
                  </button>
                  <button type="button" className="btn text-xs" disabled={!!syncBusy}
                    onClick={() => runSync("pull", async () => { onSnapshot?.(await webdavBackupPull()); onToast?.("已从 WebDAV 恢复"); })}>
                    {t("webdavPull")}
                  </button>
                </div>
              }
            />
            <Row
              title={t("appUpdate")}
              desc={
                updateInfo
                  ? `v${updateInfo.current} → v${updateInfo.latest}${
                      updateInfo.hasUpdate
                        ? updateInfo.checksumUrl
                          ? " · SHA-256 校验就绪"
                          : ""
                        : " · up to date"
                    }`
                  : "GitHub Releases · MikoYeah/WeClash"
              }
              control={
                <div className="flex gap-2 items-center">
                  <div className={`tog ${settings.autoCheckUpdate !== false ? "on" : ""}`}
                    title={t("autoCheckUpdate")}
                    onClick={() => patch({ autoCheckUpdate: settings.autoCheckUpdate === false })} />
                  {updateInfo?.hasUpdate ? (
                    <button type="button" className="btn pri text-xs" disabled={!!syncBusy}
                      onClick={() => runSync("install", async () => onToast?.(await installAppUpdate()))}>
                      {syncBusy === "install" ? "…" : `v${updateInfo.latest}`}
                    </button>
                  ) : (
                    <button type="button" className="btn text-xs" disabled={!!syncBusy}
                      onClick={() => runSync("check", async () => {
                        const info = await checkAppUpdate();
                        setUpdateInfo(info);
                        onUpdateDetected?.(info);
                        onToast?.(info.hasUpdate ? `发现新版本 v${info.latest}` : "当前已是最新版本");
                      })}>
                      {t("checkUpdate")}
                    </button>
                  )}
                </div>
              }
            />
          </Section>
        </div>
      </div>
    </div>
  );
}
