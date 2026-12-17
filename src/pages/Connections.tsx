import { useMemo, useState } from "react";
import { Cpu, History, Layers, Search, Trash2, Unplug, X } from "lucide-react";
import { createT } from "../i18n";
import type { AppLanguage, ConnectionItem } from "../types";
import { formatBytes } from "../utils";

type ConnView = "active" | "closed" | "byProcess" | "byDomain";

interface ConnectionsProps {
  lang: AppLanguage;
  connections: ConnectionItem[];
  closedConnections: ConnectionItem[];
  coreMemoryBytes: number;
  onCloseOne: (id: string) => void;
  onCloseAll: () => void;
  onClearClosed: () => void;
}

interface GroupedRow {
  key: string;
  count: number;
  downloadSpeed: number;
  uploadSpeed: number;
  downloadTotal: number;
  uploadTotal: number;
  chains: string[];
  secondary: string[];
}

function extractDomain(hostPort: string): string {
  const idx = hostPort.lastIndexOf(":");
  if (idx > 0 && !hostPort.startsWith("[")) {
    return hostPort.slice(0, idx);
  }
  return hostPort;
}

export function Connections({
  lang,
  connections,
  closedConnections,
  coreMemoryBytes,
  onCloseOne,
  onCloseAll,
  onClearClosed,
}: ConnectionsProps) {
  const t = createT(lang);
  const [query, setQuery] = useState("");
  const [netFilter, setNetFilter] = useState<"all" | "tun" | "proxy">("all");
  const [view, setView] = useState<ConnView>("active");
  const q = query.trim().toLowerCase();

  const filterList = (src: ConnectionItem[]) =>
    src.filter((c) => {
      if (netFilter === "tun" && c.net !== "TUN") return false;
      if (netFilter === "proxy" && c.net === "TUN") return false;
      return (
        !q ||
        c.host.toLowerCase().includes(q) ||
        c.process.toLowerCase().includes(q) ||
        c.rule.toLowerCase().includes(q) ||
        c.chain.toLowerCase().includes(q)
      );
    });

  const activeList = useMemo(
    () => filterList(connections),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [connections, netFilter, q]
  );

  const closedList = useMemo(
    () => filterList(closedConnections),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [closedConnections, netFilter, q]
  );

  const groupedRows = useMemo<GroupedRow[]>(() => {
    if (view !== "byProcess" && view !== "byDomain") return [];
    const map = new Map<string, GroupedRow>();
    for (const c of activeList) {
      const key =
        view === "byProcess"
          ? c.process || "Unknown"
          : extractDomain(c.host) || "unknown";
      const sec = view === "byProcess" ? extractDomain(c.host) : c.process;
      const cur = map.get(key);
      if (cur) {
        cur.count += 1;
        cur.downloadSpeed += c.downloadSpeed;
        cur.uploadSpeed += c.uploadSpeed;
        cur.downloadTotal += c.downloadTotal || 0;
        cur.uploadTotal += c.uploadTotal || 0;
        if (c.chain && !cur.chains.includes(c.chain)) cur.chains.push(c.chain);
        if (sec && !cur.secondary.includes(sec)) cur.secondary.push(sec);
      } else {
        map.set(key, {
          key,
          count: 1,
          downloadSpeed: c.downloadSpeed,
          uploadSpeed: c.uploadSpeed,
          downloadTotal: c.downloadTotal || 0,
          uploadTotal: c.uploadTotal || 0,
          chains: c.chain ? [c.chain] : [],
          secondary: sec ? [sec] : [],
        });
      }
    }
    return Array.from(map.values()).sort(
      (a, b) =>
        b.downloadSpeed - a.downloadSpeed ||
        b.downloadTotal - a.downloadTotal ||
        b.count - a.count
    );
  }, [activeList, view]);

  return (
    <div>
      <div className="flex flex-wrap items-end justify-between gap-3 mb-4">
        <div>
          <div className="text-[22px] font-semibold tracking-tight leading-tight">
            {t("connsTitle")}
          </div>
          <div className="flex items-center gap-2.5 flex-wrap text-[12.5px] mut mt-1 tabular-nums">
            <span>
              <span className="animate-pulse">●</span> {t("live")} · {connections.length}
            </span>
            {closedConnections.length > 0 && (
              <span className="inline-flex items-center gap-1">
                <History size={12} /> 历史 {closedConnections.length}
              </span>
            )}
            {coreMemoryBytes > 0 && (
              <span
                className="tag inline-flex items-center gap-1 font-mono"
                title="mihomo 内核实时内存占用"
              >
                <Cpu size={11} />
                内核内存 {formatBytes(coreMemoryBytes)}
              </span>
            )}
          </div>
        </div>
        <div className="flex items-center gap-2 flex-wrap">
          <div className="seg text-xs">
            {(
              [
                ["active", `活动 (${connections.length})`],
                ["byProcess", "按进程"],
                ["byDomain", "按域名"],
                ["closed", `历史 (${closedConnections.length})`],
              ] as const
            ).map(([k, label]) => (
              <button
                key={k}
                className={view === k ? "on" : ""}
                onClick={() => setView(k)}
              >
                {label}
              </button>
            ))}
          </div>
          <div className="seg text-xs">
            {(
              [
                ["all", t("all")],
                ["tun", t("tunOnly")],
                ["proxy", t("sysProxy")],
              ] as const
            ).map(([k, label]) => (
              <button
                key={k}
                className={netFilter === k ? "on" : ""}
                onClick={() => setNetFilter(k)}
              >
                {label}
              </button>
            ))}
          </div>
          {view === "closed" ? (
            <button
              className="btn"
              disabled={closedConnections.length === 0}
              onClick={onClearClosed}
            >
              <Trash2 size={14} />
              清空历史
            </button>
          ) : (
            <button className="btn" onClick={onCloseAll}>
              <Unplug size={14} />
              {t("disconnectAll")}
            </button>
          )}
        </div>
      </div>

      <label className="inp flex items-center gap-2 w-full mb-3">
        <Search size={15} className="mut flex-none" />
        <input
          className="bg-transparent outline-none w-full"
          placeholder={t("searchConns")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      </label>

      {view === "byProcess" || view === "byDomain" ? (
        <div className="card overflow-x-auto scroll">
          <table className="w-full text-xs">
            <thead className="mut text-left">
              <tr className="border-b bd">
                <th className="p-2.5 font-normal">
                  <span className="inline-flex items-center gap-1">
                    <Layers size={12} />
                    {view === "byProcess" ? "进程" : "域名 / 目标"}
                  </span>
                </th>
                <th className="p-2.5 font-normal">连接数</th>
                <th className="p-2.5 font-normal hide-n">
                  {view === "byProcess" ? "访问域名" : "来源进程"}
                </th>
                <th className="p-2.5 font-normal hide-n">{t("chain")}</th>
                <th className="p-2.5 font-normal">实时速率</th>
                <th className="p-2.5 font-normal">累计流量</th>
              </tr>
            </thead>
            <tbody>
              {groupedRows.length === 0 ? (
                <tr>
                  <td colSpan={6} className="p-6 text-center mut">
                    {t("noConns")}
                  </td>
                </tr>
              ) : (
                groupedRows.map((g) => (
                  <tr
                    key={g.key}
                    className="border-b bd last:border-0 hover:bg-white/[0.03] transition-colors"
                  >
                    <td className="p-2.5 font-mono max-w-[240px] truncate font-medium">
                      {g.key}
                    </td>
                    <td className="p-2.5">
                      <span className="tag tabular-nums">{g.count}</span>
                    </td>
                    <td className="p-2.5 hide-n max-w-[220px] truncate mut">
                      {g.secondary.slice(0, 3).join(", ")}
                      {g.secondary.length > 3 ? ` +${g.secondary.length - 3}` : ""}
                    </td>
                    <td className="p-2.5 hide-n max-w-[200px] truncate">
                      {g.chains[0] || "-"}
                      {g.chains.length > 1 ? ` (+${g.chains.length - 1})` : ""}
                    </td>
                    <td className="p-2.5 font-mono tabular-nums whitespace-nowrap">
                      ↓ {formatBytes(g.downloadSpeed)}/s
                    </td>
                    <td className="p-2.5 font-mono tabular-nums whitespace-nowrap mut">
                      ↓ {formatBytes(g.downloadTotal)} · ↑ {formatBytes(g.uploadTotal)}
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      ) : (
        <div className="card overflow-x-auto scroll">
          <table className="w-full text-xs">
            <thead className="mut text-left">
              <tr className="border-b bd">
                <th className="p-2.5 font-normal">{t("host")}</th>
                <th className="p-2.5 font-normal hide-n">{t("process")}</th>
                <th className="p-2.5 font-normal">{t("rule")}</th>
                <th className="p-2.5 font-normal hide-n">{t("chain")}</th>
                <th className="p-2.5 font-normal">
                  {view === "closed" ? "累计流量" : t("downSpeed")}
                </th>
                <th className="p-2.5 font-normal hide-n">
                  {view === "closed" ? "关闭时间" : t("duration")}
                </th>
                {view === "active" && <th className="p-2.5" />}
              </tr>
            </thead>
            <tbody>
              {(view === "active" ? activeList : closedList).length === 0 ? (
                <tr>
                  <td colSpan={view === "active" ? 7 : 6} className="p-6 text-center mut">
                    {view === "closed" ? "暂无已关闭的连接记录" : t("noConns")}
                  </td>
                </tr>
              ) : (
                (view === "active" ? activeList : closedList).map((c) => (
                  <tr
                    key={`${view}-${c.id}-${c.closedAt || ""}`}
                    className="border-b bd last:border-0 hover:bg-white/[0.03] transition-colors"
                  >
                    <td className="p-2.5 font-mono max-w-[220px] truncate">
                      <span
                        className="tag mr-1.5"
                        style={
                          c.net === "TUN"
                            ? {
                                color: "var(--ok)",
                                borderColor:
                                  "color-mix(in srgb, var(--ok) 45%, transparent)",
                              }
                            : undefined
                        }
                      >
                        {c.net}
                      </span>
                      {c.host}
                    </td>
                    <td className="p-2.5 hide-n whitespace-nowrap">{c.process}</td>
                    <td className="p-2.5">
                      <span className="tag">{c.rule}</span>
                    </td>
                    <td className="p-2.5 hide-n truncate max-w-[180px]">
                      {c.chain}
                    </td>
                    <td className="p-2.5 font-mono tabular-nums whitespace-nowrap">
                      {view === "closed"
                        ? `↓ ${formatBytes(c.downloadTotal || 0)} · ↑ ${formatBytes(c.uploadTotal || 0)}`
                        : `${formatBytes(c.downloadSpeed)}/s`}
                    </td>
                    <td className="p-2.5 hide-n font-mono tabular-nums">
                      {view === "closed"
                        ? `${c.closedAt || "-"} (${c.elapsedSec}s)`
                        : `${c.elapsedSec}s`}
                    </td>
                    {view === "active" && (
                      <td className="p-2.5">
                        <button
                          className="mut hover:text-[var(--err)] flex cursor-pointer"
                          title="断开"
                          onClick={() => onCloseOne(c.id)}
                        >
                          <X size={14} />
                        </button>
                      </td>
                    )}
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
