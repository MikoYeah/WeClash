import { useEffect, useMemo, useState } from "react";
import {
  AppWindow,
  ArrowRight,
  Check,
  CheckCircle2,
  Compass,
  Link2,
  Loader2,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { listInstalledApps } from "../api/backend";
import { Select } from "../components/Select";
import { createT } from "../i18n";
import type {
  AppSettings,
  BrowserRoute,
  ChainedProxyConfig,
  InstalledApp,
  ProxyGroup,
  ProxyNode,
  RuleItem,
} from "../types";

interface RulesProps {
  rules: RuleItem[];
  settings: AppSettings;
  groups: ProxyGroup[];
  nodes: ProxyNode[];
  onPatchSettings: (next: AppSettings) => void;
}

export function Rules({
  rules,
  settings,
  groups,
  nodes,
  onPatchSettings,
}: RulesProps) {
  const t = createT(settings.language);
  const [tab, setTab] = useState<"browser" | "all">("browser");
  const [query, setQuery] = useState("");
  const [addingBrowser, setAddingBrowser] = useState(false);
  const [newBrName, setNewBrName] = useState("");
  const [newBrProc, setNewBrProc] = useState("");
  const [newBrTarget, setNewBrTarget] = useState("DIRECT");

  const [pickerOpen, setPickerOpen] = useState(false);
  const [loadingApps, setLoadingApps] = useState(false);
  const [installedApps, setInstalledApps] = useState<InstalledApp[]>([]);
  const [appSearch, setAppSearch] = useState("");
  const [pickerTarget, setPickerTarget] = useState("DIRECT");

  const [addingChain, setAddingChain] = useState(false);
  const [cName, setCName] = useState("");
  const [cProto, setCProto] = useState<"http" | "socks5">("http");
  const [cServer, setCServer] = useState("");
  const [cPort, setCPort] = useState("1000");
  const [cUser, setCUser] = useState("");
  const [cPass, setCPass] = useState("");
  const [cDialer, setCDialer] = useState("日本VIP线路");

  const browserRoutes = settings.browserRoutes || [];
  const chainedProxies = settings.chainedProxies || [];

  // Target choices for browser routes (chained proxies + strategy groups + nodes + DIRECT/REJECT)
  const targetOptions = Array.from(
    new Set([
      ...chainedProxies.filter((c) => c.enabled).map((c) => c.name),
      ...groups.map((g) => g.name),
      ...nodes.map((n) => n.name),
      "DIRECT",
      "REJECT",
    ])
  );

  // Relay choices for chained proxy dialer-proxy (exclude chained proxies themselves to prevent loops)
  const chainNames = new Set(chainedProxies.map((c) => c.name));
  const dialerOptions = Array.from(
    new Set([
      ...nodes.filter((n) => !chainNames.has(n.name)).map((n) => n.name),
      ...groups.map((g) => g.name),
      "DIRECT",
    ])
  );

  const updateBrowser = (id: string, patch: Partial<BrowserRoute>) => {
    const next = browserRoutes.map((b) =>
      b.id === id ? { ...b, ...patch } : b
    );
    onPatchSettings({ ...settings, browserRoutes: next });
  };

  const deleteBrowser = (id: string) => {
    onPatchSettings({
      ...settings,
      browserRoutes: browserRoutes.filter((b) => b.id !== id),
    });
  };

  const openAppPicker = async () => {
    setPickerOpen(true);
    setAppSearch("");
    setPickerTarget("DIRECT");
    if (installedApps.length > 0) return;
    setLoadingApps(true);
    try {
      const list = await listInstalledApps();
      setInstalledApps(list);
    } finally {
      setLoadingApps(false);
    }
  };

  useEffect(() => {
    if (!pickerOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setPickerOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pickerOpen]);

  const filteredApps = useMemo(() => {
    const k = appSearch.trim().toLowerCase();
    if (!k) return installedApps;
    return installedApps.filter(
      (a) =>
        a.name.toLowerCase().includes(k) ||
        a.processName.toLowerCase().includes(k) ||
        a.bundlePath.toLowerCase().includes(k)
    );
  }, [appSearch, installedApps]);

  const addInstalledApp = (app: InstalledApp) => {
    const exists = browserRoutes.find(
      (b) =>
        (b.bundlePath && b.bundlePath === app.bundlePath) ||
        b.processName.toLowerCase() === app.processName.toLowerCase() ||
        b.name.toLowerCase() === app.name.toLowerCase()
    );
    if (exists) {
      updateBrowser(exists.id, {
        enabled: true,
        targetProxy: pickerTarget,
        bundlePath: exists.bundlePath || app.bundlePath,
      });
      return;
    }
    const item: BrowserRoute = {
      id: `app-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      name: app.name,
      processName: app.processName,
      bundlePath: app.bundlePath,
      enabled: true,
      targetProxy: pickerTarget,
    };
    onPatchSettings({
      ...settings,
      browserRoutes: [...browserRoutes, item],
    });
  };

  const addBrowser = () => {
    const proc = newBrProc.trim() || newBrName.trim();
    if (!proc) return;
    const item: BrowserRoute = {
      id: `app-${Date.now()}`,
      name: newBrName.trim() || proc,
      processName: proc,
      bundlePath: "",
      enabled: true,
      targetProxy: newBrTarget || "DIRECT",
    };
    onPatchSettings({
      ...settings,
      browserRoutes: [...browserRoutes, item],
    });
    setNewBrName("");
    setNewBrProc("");
    setAddingBrowser(false);
  };

  const updateChain = (id: string, patch: Partial<ChainedProxyConfig>) => {
    const next = chainedProxies.map((c) =>
      c.id === id ? { ...c, ...patch } : c
    );
    onPatchSettings({ ...settings, chainedProxies: next });
  };

  const deleteChain = (id: string) => {
    onPatchSettings({
      ...settings,
      chainedProxies: chainedProxies.filter((c) => c.id !== id),
    });
  };

  const addChain = () => {
    if (!cServer.trim()) return;
    const item: ChainedProxyConfig = {
      id: `chain-${Date.now()}`,
      name: cName.trim() || `静态IP ${cServer.trim()}`,
      protocol: cProto,
      server: cServer.trim(),
      port: Number(cPort) || 1000,
      username: cUser.trim(),
      password: cPass.trim(),
      dialerProxy: cDialer || "DIRECT",
      enabled: true,
    };
    onPatchSettings({
      ...settings,
      chainedProxies: [...chainedProxies, item],
    });
    setCName("");
    setCServer("");
    setCPort("1000");
    setCUser("");
    setCPass("");
    setAddingChain(false);
  };

  const q = query.trim().toLowerCase();
  const firstHitIdx = q
    ? rules.findIndex((r) => r.payload && q.includes(r.payload.toLowerCase()))
    : -1;
  const firstHit = firstHitIdx >= 0 ? rules[firstHitIdx] : null;
  const activeBrowserCount = browserRoutes.filter((b) => b.enabled).length;

  return (
    <div>
      <div className="flex flex-wrap items-end justify-between gap-3 mb-4">
        <div>
          <div className="text-[22px] font-semibold tracking-tight leading-tight">
            {t("rulesTitle")}
          </div>
          <div className="text-[12.5px] mut mt-1">
            {activeBrowserCount} {t("activeCount")} · {chainedProxies.filter((c) => c.enabled).length} {t("chainedTitle")} · {rules.length}
          </div>
        </div>
        <div className="seg">
          <button
            className={tab === "browser" ? "on" : ""}
            onClick={() => setTab("browser")}
          >
            {t("tabBrowserChain")}
          </button>
          <button
            className={tab === "all" ? "on" : ""}
            onClick={() => setTab("all")}
          >
            {t("tabAllRules")} ({rules.length})
          </button>
        </div>
      </div>

      {tab === "browser" ? (
        <div className="space-y-4">
          {/* Card 1: Per-Browser Routing */}
          <div className="card overflow-hidden">
            <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-3 border-b bd">
              <div className="flex items-center gap-2">
                <Compass size={15} className="mut" />
                <span className="font-semibold text-[13.5px]">
                  {t("appSplitProxy")}
                </span>
                <span className="tag">按进程分流 · 独立开关</span>
              </div>
              <div className="flex items-center gap-2 flex-wrap">
                <button
                  type="button"
                  className="btn pri text-xs"
                  onClick={() => void openAppPicker()}
                >
                  <AppWindow size={13} />
                  选择本机应用
                </button>
                <button
                  type="button"
                  className="btn text-xs"
                  onClick={() => setAddingBrowser((v) => !v)}
                >
                  <Plus size={13} />
                  手动添加
                </button>
              </div>
            </div>

            <div className="px-4 py-2.5 text-xs mut border-b bd">
              点击「选择本机应用」可直接从电脑已安装软件中勾选并设为 <b>直连 (DIRECT)</b> 或指定节点，自动覆盖整个 .app 及其 Helper / 后台子进程；关闭开关则恢复默认分流。
            </div>

            {addingBrowser && (
              <div className="px-4 py-3 border-b bd flex flex-wrap items-center gap-2" style={{ background: "var(--card2)" }}>
                <input
                  className="inp text-xs flex-1 min-w-[130px]"
                  placeholder="显示名称（如 微信 / Dia）"
                  value={newBrName}
                  onChange={(e) => setNewBrName(e.target.value)}
                />
                <input
                  className="inp text-xs flex-1 min-w-[150px] font-mono"
                  placeholder="进程名（如 WeChat）"
                  value={newBrProc}
                  onChange={(e) => setNewBrProc(e.target.value)}
                />
                <Select
                  compact
                  className="w-[160px]"
                  value={newBrTarget}
                  onChange={setNewBrTarget}
                  options={["DIRECT", ...targetOptions.filter((x) => x !== "DIRECT")].map(
                    (opt) => ({
                      value: opt,
                      label: opt === "DIRECT" ? "DIRECT (直连)" : opt,
                    })
                  )}
                />
                <button type="button" className="btn pri text-xs" onClick={addBrowser}>
                  添加
                </button>
                <button
                  type="button"
                  className="btn text-xs"
                  onClick={() => setAddingBrowser(false)}
                >
                  取消
                </button>
              </div>
            )}

            <div className="divide-y bd">
              {browserRoutes.map((br) => {
                const isDirect = br.targetProxy.toUpperCase() === "DIRECT";
                return (
                  <div
                    key={br.id}
                    className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 border-b bd last:border-0"
                  >
                    <div className="flex items-center gap-3 min-w-0">
                      <div
                        className={`tog ${br.enabled ? "on" : ""}`}
                        onClick={() =>
                          updateBrowser(br.id, { enabled: !br.enabled })
                        }
                      />
                      <div className="min-w-0">
                        <div className="font-medium flex items-center gap-2 flex-wrap">
                          <span>{br.name}</span>
                          {br.enabled && (
                            <span
                              className="tag !py-0 text-[11px]"
                              style={{
                                color: isDirect ? "var(--ok)" : "var(--acc)",
                                borderColor: isDirect
                                  ? "color-mix(in srgb, var(--ok) 40%, transparent)"
                                  : "color-mix(in srgb, var(--acc) 40%, transparent)",
                              }}
                            >
                              {isDirect ? "已直连" : "独立代理中"}
                            </span>
                          )}
                        </div>
                        <div className="text-[11px] mut font-mono truncate">
                          {br.bundlePath
                            ? `${br.bundlePath}/*`
                            : `PROCESS-NAME: ${br.processName}`}
                        </div>
                      </div>
                    </div>

                    <div className="flex items-center gap-2">
                      <Select
                        compact
                        className="w-[190px]"
                        value={br.targetProxy}
                        onChange={(val) =>
                          updateBrowser(br.id, { targetProxy: val })
                        }
                        options={Array.from(
                          new Set([
                            "DIRECT",
                            br.targetProxy,
                            ...targetOptions,
                          ])
                        ).map((opt) => ({
                          value: opt,
                          label: opt === "DIRECT" ? "DIRECT (直连)" : opt,
                        }))}
                      />
                      <button
                        type="button"
                        className="btn icon mut hover:text-[var(--err)]"
                        title="移除此应用规则"
                        onClick={() => deleteBrowser(br.id)}
                      >
                        <Trash2 size={13} />
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          {/* Card 2: Chained Static IP Proxies */}
          <div className="card overflow-hidden">
            <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-3 border-b bd">
              <div className="flex items-center gap-2">
                <Link2 size={15} className="mut" />
                <span className="font-semibold text-[13.5px]">
                  {t("chainedTitle")}
                </span>
                <span className="tag">免填 Wi-Fi 系统代理</span>
              </div>
              <button
                className="btn pri text-xs"
                onClick={() => setAddingChain((v) => !v)}
              >
                <Plus size={13} />
                {t("addStaticIp")}
              </button>
            </div>

            <div className="px-4 py-2.5 text-xs mut border-b bd">
              自动通过前置中转节点（如「日本VIP线路」）连接静态住宅/独享 IP，无需再去系统 Wi-Fi 里手动填写代理和账号密码。
            </div>

            {addingChain && (
              <div
                className="p-4 border-b bd grid grid-cols-1 sm:grid-cols-3 gap-2.5 text-xs"
                style={{ background: "var(--card2)" }}
              >
                <input
                  className="inp"
                  placeholder="节点名称（如 🇯🇵 东京静态IP）"
                  value={cName}
                  onChange={(e) => setCName(e.target.value)}
                />
                <div className="flex gap-2">
                  <Select
                    compact
                    className="w-24"
                    value={cProto}
                    onChange={(val) => setCProto(val as "http" | "socks5")}
                    options={[
                      { value: "http", label: "HTTP" },
                      { value: "socks5", label: "SOCKS5" },
                    ]}
                  />
                  <input
                    className="inp flex-1 font-mono"
                    placeholder="服务器 IP"
                    value={cServer}
                    onChange={(e) => setCServer(e.target.value)}
                  />
                </div>
                <input
                  type="number"
                  className="inp font-mono"
                  placeholder="端口（如 1000）"
                  value={cPort}
                  onChange={(e) => setCPort(e.target.value)}
                />
                <input
                  className="inp font-mono"
                  placeholder="用户名（可选）"
                  value={cUser}
                  onChange={(e) => setCUser(e.target.value)}
                />
                <input
                  type="password"
                  className="inp font-mono"
                  placeholder="密码（可选）"
                  value={cPass}
                  onChange={(e) => setCPass(e.target.value)}
                />
                <Select
                  compact
                  className="w-full"
                  value={cDialer}
                  onChange={setCDialer}
                  options={dialerOptions.map((opt) => ({
                    value: opt,
                    label: `中转：${opt}`,
                  }))}
                />
                <div className="sm:col-span-3 flex justify-end gap-2 pt-1">
                  <button
                    className="btn"
                    onClick={() => setAddingChain(false)}
                  >
                    取消
                  </button>
                  <button className="btn pri" onClick={addChain}>
                    保存并启用
                  </button>
                </div>
              </div>
            )}

            {chainedProxies.length === 0 ? (
              <div className="p-6 text-center text-xs mut">
                暂无链式静态 IP 节点，点击右上角「添加静态 IP」即可配置。
              </div>
            ) : (
              <div>
                {chainedProxies.map((c) => (
                  <div
                    key={c.id}
                    className="flex flex-wrap items-center justify-between gap-3 px-4 py-3 border-b bd last:border-0"
                  >
                    <div className="flex items-center gap-3 min-w-0">
                      <div
                        className={`tog ${c.enabled ? "on" : ""}`}
                        onClick={() =>
                          updateChain(c.id, { enabled: !c.enabled })
                        }
                      />
                      <div className="min-w-0">
                        <div className="font-medium flex items-center gap-2 flex-wrap">
                          <span>{c.name}</span>
                          <span className="tag font-mono uppercase">
                            {c.protocol}
                          </span>
                          <span className="text-xs mut font-mono">
                            {c.server}:{c.port}
                          </span>
                        </div>
                        <div className="text-[11px] mut mt-1 flex items-center gap-1.5 flex-wrap">
                          <span>链路：本机</span>
                          <ArrowRight size={11} />
                          <span style={{ color: "var(--acc)" }}>
                            {c.dialerProxy || "DIRECT"}
                          </span>
                          <ArrowRight size={11} />
                          <span style={{ color: "var(--ok)" }}>{c.name}</span>
                        </div>
                      </div>
                    </div>

                    <div className="flex items-center gap-2">
                      <span className="text-[11px] mut">{t("relay")}</span>
                      <Select
                        compact
                        className="w-[165px]"
                        value={c.dialerProxy}
                        onChange={(val) =>
                          updateChain(c.id, { dialerProxy: val })
                        }
                        options={Array.from(
                          new Set([c.dialerProxy, ...dialerOptions])
                        ).map((opt) => ({ value: opt, label: opt }))}
                      />
                      <button
                        className="btn icon mut hover:text-[var(--err)]"
                        title="删除"
                        onClick={() => deleteChain(c.id)}
                      >
                        <Trash2 size={13} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      ) : (
        <>
          <label className="inp flex items-center gap-2 w-full mb-3">
            <Search size={15} className="mut flex-none" />
            <input
              className="bg-transparent outline-none w-full"
              placeholder={t("searchRules")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </label>

          {firstHit && (
            <div
              className="card px-3.5 py-2.5 mb-3 flex items-center justify-between gap-2 text-xs"
              style={{
                borderColor: "color-mix(in srgb, var(--acc) 55%, transparent)",
                background: "color-mix(in srgb, var(--acc) 10%, var(--card))",
              }}
            >
              <div className="flex items-center gap-2 min-w-0">
                <CheckCircle2
                  size={14}
                  style={{ color: "var(--acc)" }}
                  className="flex-none"
                />
                <span className="truncate">
                  命中第 <b>#{firstHitIdx + 1}</b> 条规则：
                  <span className="font-mono ml-1">
                    {firstHit.type}({firstHit.payload})
                  </span>
                </span>
              </div>
              <span
                className="font-medium flex-none"
                style={{ color: "var(--acc)" }}
              >
                → {firstHit.proxy}
              </span>
            </div>
          )}

          <div className="card overflow-hidden">
            {rules.map((r, i) => {
              const hit = Boolean(
                q && r.payload && q.includes(r.payload.toLowerCase())
              );
              const matchesFilter =
                !q ||
                hit ||
                `${r.type} ${r.payload} ${r.proxy}`.toLowerCase().includes(q);
              if (!matchesFilter) return null;
              return (
                <div
                  key={`${r.type}-${r.payload}-${i}`}
                  className="flex items-center gap-2 sm:gap-3 px-3 py-2 border-b bd last:border-0 text-xs hover:bg-white/[0.02]"
                  style={
                    hit
                      ? {
                          background:
                            "color-mix(in srgb, var(--acc) 16%, transparent)",
                        }
                      : undefined
                  }
                >
                  <span className="mut w-6 text-right flex-none font-mono tabular-nums">
                    {i + 1}
                  </span>
                  <span className="tag flex-none">{r.type}</span>
                  <span className="font-mono flex-1 truncate">
                    {r.payload || "*"}
                  </span>
                  <span
                    className="flex-none"
                    style={{
                      color:
                        r.proxy === "DIRECT"
                          ? "var(--ok)"
                          : r.proxy === "REJECT"
                          ? "var(--err)"
                          : "var(--acc)",
                    }}
                  >
                    {r.proxy}
                  </span>
                  {hit && (
                    <span
                      className="tag flex-none"
                      style={{ color: "var(--acc)" }}
                    >
                      命中
                    </span>
                  )}
                </div>
              );
            })}
          </div>
        </>
      )}

      {pickerOpen && (
        <div
          className="fixed inset-0 z-40 bg-black/55 backdrop-blur-sm flex items-end sm:items-center justify-center p-3"
          onClick={() => setPickerOpen(false)}
        >
          <div
            className="card w-full max-w-[560px] max-h-[82vh] flex flex-col overflow-hidden shadow-2xl menu-pop"
            style={{ background: "var(--bg)" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between gap-2 px-4 py-3 border-b bd">
              <div className="flex items-center gap-2 font-semibold text-[15px]">
                <AppWindow size={16} style={{ color: "var(--acc)" }} />
                <span>选择本机已安装应用</span>
                <span className="tag !py-0 text-[11px] font-normal mut">
                  {installedApps.length} 个应用
                </span>
              </div>
              <button
                type="button"
                className="btn icon mut"
                onClick={() => setPickerOpen(false)}
              >
                <X size={15} />
              </button>
            </div>

            <div className="px-4 py-3 border-b bd space-y-2.5" style={{ background: "var(--card2)" }}>
              <div className="flex flex-wrap items-center gap-2">
                <label className="inp flex items-center gap-2 flex-1 min-w-[200px]" style={{ background: "var(--card)" }}>
                  <Search size={14} className="mut flex-none" />
                  <input
                    autoFocus
                    className="bg-transparent outline-none w-full text-xs"
                    placeholder="搜索应用名或进程名（如：微信、钉钉、aTrust、电建通）"
                    value={appSearch}
                    onChange={(e) => setAppSearch(e.target.value)}
                  />
                </label>
                <Select
                  compact
                  className="w-[175px]"
                  value={pickerTarget}
                  onChange={setPickerTarget}
                  options={["DIRECT", ...targetOptions.filter((x) => x !== "DIRECT")].map(
                    (opt) => ({
                      value: opt,
                      label: opt === "DIRECT" ? "DIRECT (直连)" : opt,
                    })
                  )}
                />
              </div>
              <div className="text-[11px] mut">
                添加后将自动绑定整个 <code className="font-mono">.app</code> 路径及其全部 Helper / 后台子进程，并立即热重载生效
              </div>
            </div>

            <div className="flex-1 overflow-auto scroll divide-y bd">
              {loadingApps ? (
                <div className="p-8 flex items-center justify-center gap-2 text-xs mut">
                  <Loader2 size={15} className="animate-spin" />
                  正在扫描本机已安装应用…
                </div>
              ) : filteredApps.length === 0 ? (
                <div className="p-8 text-center text-xs mut">
                  未找到匹配 “{appSearch}” 的本机应用，也可使用「手动添加」自定义进程名
                </div>
              ) : (
                filteredApps.map((app) => {
                  const matched = browserRoutes.find(
                    (b) =>
                      (b.bundlePath && b.bundlePath === app.bundlePath) ||
                      b.processName.toLowerCase() === app.processName.toLowerCase() ||
                      b.name.toLowerCase() === app.name.toLowerCase()
                  );
                  const alreadySame =
                    matched &&
                    matched.enabled &&
                    matched.targetProxy === pickerTarget;
                  return (
                    <div
                      key={app.bundlePath || `${app.name}-${app.processName}`}
                      className="flex items-center justify-between gap-3 px-4 py-2.5 hover:bg-white/[0.03] transition-colors"
                    >
                      <div className="min-w-0">
                        <div className="font-medium text-[13px] truncate flex items-center gap-2">
                          <span>{app.name}</span>
                          {matched && matched.enabled && (
                            <span
                              className="tag !py-0 text-[10.5px]"
                              style={{
                                color:
                                  matched.targetProxy === "DIRECT"
                                    ? "var(--ok)"
                                    : "var(--acc)",
                              }}
                            >
                              {matched.targetProxy === "DIRECT"
                                ? "已直连"
                                : matched.targetProxy}
                            </span>
                          )}
                        </div>
                        <div className="text-[11px] mut font-mono truncate">
                          {app.bundlePath || app.processName}
                        </div>
                      </div>
                      <button
                        type="button"
                        disabled={Boolean(alreadySame)}
                        onClick={() => addInstalledApp(app)}
                        className={`btn !py-1 !px-2.5 text-[11.5px] flex-none ${
                          alreadySame ? "" : pickerTarget === "DIRECT" ? "pri" : ""
                        }`}
                      >
                        {alreadySame ? (
                          <>
                            <Check size={12} style={{ color: "var(--ok)" }} />
                            已生效
                          </>
                        ) : (
                          <>
                            <Plus size={12} />
                            {pickerTarget === "DIRECT" ? "设为直连" : "应用分流"}
                          </>
                        )}
                      </button>
                    </div>
                  );
                })
              )}
            </div>

            <div className="px-4 py-2.5 border-t bd flex justify-end">
              <button
                type="button"
                className="btn text-xs"
                onClick={() => setPickerOpen(false)}
              >
                完成
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
