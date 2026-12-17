import { useState } from "react";
import {
  ArrowDownWideNarrow,
  Ban,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Layers,
  Loader2,
  Lock,
  Search,
  Server,
  Zap,
} from "lucide-react";
import { createT } from "../i18n";
import type { AppLanguage, ProxyGroup, ProxyNode } from "../types";
import { delayColor, delayText, findNode, resolveChain } from "../utils";

interface ProxiesProps {
  lang: AppLanguage;
  groups: ProxyGroup[];
  nodes: ProxyNode[];
  allProfileNodes: ProxyNode[];
  disabledProxies: string[];
  configLocked: boolean;
  testingMap: Record<string, boolean>;
  onSelect: (groupName: string, nodeName: string) => void;
  onTestGroup: (group: ProxyGroup) => void;
  onToggleDisableNode: (nodeName: string) => void;
}

function groupTypeLabel(type: string): string {
  switch (type) {
    case "Selector":
      return "手动选择";
    case "URLTest":
      return "自动测速";
    case "Fallback":
      return "故障转移";
    case "LoadBalance":
      return "负载均衡";
    case "Relay":
      return "链式转发";
    default:
      return type;
  }
}

export function Proxies({
  lang,
  groups,
  nodes,
  allProfileNodes,
  disabledProxies,
  configLocked,
  testingMap,
  onSelect,
  onTestGroup,
  onToggleDisableNode,
}: ProxiesProps) {
  const t = createT(lang);
  const [openIdx, setOpenIdx] = useState(0);
  const [query, setQuery] = useState("");
  const [sorted, setSorted] = useState(false);
  const [showDisabled, setShowDisabled] = useState(true);

  const g = groups[openIdx] || groups[0];
  if (!g) {
    return (
      <div className="card p-8 text-center mut">
        暂无策略组，请先在「订阅」页导入配置文件。
      </div>
    );
  }

  const disabledSet = new Set(disabledProxies);
  const mergedNames = Array.from(
    new Set([
      ...g.all,
      ...disabledProxies.filter((d) =>
        allProfileNodes.some((n) => n.name === d)
      ),
    ])
  );

  const q = query.trim().toLowerCase();
  const filtered = mergedNames.filter(
    (name) => !q || name.toLowerCase().includes(q)
  );

  const strategyItems: string[] = [];
  const activeRealItems: string[] = [];
  const disabledItems: string[] = [];

  for (const name of filtered) {
    const n = findNode(name, nodes) || findNode(name, allProfileNodes);
    const subGroup = groups.find((x) => x.name === name);
    const isRealNode =
      Boolean(n) && !subGroup && name !== "DIRECT" && name !== "REJECT";
    if (!isRealNode) {
      strategyItems.push(name);
    } else if (disabledSet.has(name)) {
      disabledItems.push(name);
    } else {
      activeRealItems.push(name);
    }
  }

  if (sorted) {
    activeRealItems.sort((a, b) => {
      const A = findNode(a, nodes);
      const B = findNode(b, nodes);
      const da = A && A.delay > 0 ? A.delay : 99999;
      const db = B && B.delay > 0 ? B.delay : 99999;
      return da - db;
    });
  }

  const chain = resolveChain(g, groups);
  const resolvedLeafName = chain[chain.length - 1];
  const resolvedLeafNode = findNode(resolvedLeafName, nodes);
  const totalNodes = allProfileNodes.length || nodes.length;
  const enabledNodesCount = Math.max(0, totalNodes - disabledProxies.length);
  const testingAny = Object.keys(testingMap).length > 0;

  return (
    <div>
      {/* Page Header */}
      <div className="flex flex-wrap items-end justify-between gap-3 mb-4">
        <div className="min-w-0">
          <div className="flex items-center gap-2.5 flex-wrap">
            <div className="text-[22px] font-semibold tracking-tight leading-tight">
              {t("proxiesTitle")}
            </div>
            {configLocked && (
              <span
                className="tag !py-0.5 inline-flex items-center gap-1 text-[11px]"
                style={{
                  color: "var(--warn)",
                  borderColor: "color-mix(in srgb, var(--warn) 45%, transparent)",
                }}
              >
                <Lock size={11} />
                已防误触锁定
              </span>
            )}
          </div>
          <div className="text-[12.5px] mut mt-1 flex flex-wrap items-center gap-2">
            <span>
              {groups.length} {t("groupsLabel")} · {enabledNodesCount} 可用节点
            </span>
            {disabledProxies.length > 0 && (
              <span
                className="tag !py-0 text-[11px]"
                style={{
                  color: "var(--warn)",
                  borderColor: "color-mix(in srgb, var(--warn) 40%, transparent)",
                }}
              >
                已禁用 {disabledProxies.length} 个
              </span>
            )}
          </div>
        </div>

        <div className="flex items-center gap-2 flex-wrap">
          <label className="inp flex items-center gap-1.5 w-44">
            <Search size={14} className="mut flex-none" />
            <input
              className="bg-transparent outline-none w-full text-xs"
              placeholder={t("filterNodes")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </label>
          <button
            type="button"
            className={`btn text-xs ${sorted ? "pri" : ""}`}
            onClick={() => setSorted((v) => !v)}
          >
            <ArrowDownWideNarrow size={14} />
            {t("sort")}
          </button>
          <button
            type="button"
            className="btn pri text-xs"
            disabled={testingAny}
            onClick={() => onTestGroup(g)}
          >
            {testingAny ? (
              <Loader2 size={14} className="animate-spin" />
            ) : (
              <Zap size={14} />
            )}
            {testingAny ? "测速中…" : t("speedTest")}
          </button>
        </div>
      </div>

      <div className="proxy-wrap">
        {/* Left Strategy Group Rail */}
        <div className="groups noscroll">
          {groups.map((item, i) => {
            const isSelected = i === openIdx;
            const itemChain = resolveChain(item, groups);
            const leaf = findNode(itemChain[itemChain.length - 1], nodes);
            return (
              <div
                key={item.name}
                onClick={() => setOpenIdx(i)}
                className="rounded-xl border p-3 cursor-pointer transition-all duration-200 relative overflow-hidden active:scale-[0.985]"
                style={{
                  background: isSelected
                    ? "color-mix(in srgb, var(--acc) 8%, var(--card))"
                    : "var(--card)",
                  borderColor: isSelected
                    ? "color-mix(in srgb, var(--acc) 55%, transparent)"
                    : "var(--bd)",
                  boxShadow: isSelected
                    ? "0 4px 14px color-mix(in srgb, var(--acc) 12%, transparent)"
                    : "var(--card-shadow)",
                }}
              >
                {isSelected && (
                  <span
                    className="absolute left-0 top-2.5 bottom-2.5 w-[3px] rounded-r-full"
                    style={{ background: "var(--acc)" }}
                  />
                )}
                <div className="flex justify-between items-center gap-2">
                  <b className="truncate text-[13.5px] font-semibold">{item.name}</b>
                  <span className="text-[10.5px] px-1.5 py-0.5 rounded-md border bd mut flex-none" style={{ background: "var(--card2)" }}>
                    {groupTypeLabel(item.type)}
                  </span>
                </div>
                <div className="text-[11.5px] mut mt-2 flex justify-between items-center gap-2">
                  <span className="truncate flex items-center gap-1.5 min-w-0">
                    <span
                      className="w-1.5 h-1.5 rounded-full flex-none"
                      style={{
                        background: leaf && leaf.delay > 0 ? delayColor(leaf.delay) : "var(--mut)",
                      }}
                    />
                    <span className="truncate">{item.now}</span>
                  </span>
                  {leaf && (
                    <span
                      className="font-mono tabular-nums whitespace-nowrap flex-none text-[11px] font-medium"
                      style={{ color: delayColor(leaf.delay) }}
                    >
                      {delayText(leaf.delay)}
                    </span>
                  )}
                </div>
              </div>
            );
          })}
        </div>

        {/* Right Node Workspace */}
        <div className="flex-1 min-w-0 space-y-3.5">
          {/* Active Group Summary Banner */}
          <div className="card px-4 py-3 flex flex-wrap items-center justify-between gap-3">
            <div className="min-w-0">
              <div className="font-semibold text-[14.5px] flex items-center gap-2 flex-wrap">
                <span className="truncate">{g.name}</span>
                <span className="tag !py-0 text-[11px] font-normal mut">
                  {groupTypeLabel(g.type)}
                </span>
              </div>
              <div className="flex items-center gap-1 flex-wrap text-[11.5px] mut mt-1">
                <span>当前链路</span>
                {chain.map((step, idx) => (
                  <span key={`${step}-${idx}`} className="inline-flex items-center gap-1">
                    {idx > 0 && <ChevronRight size={11} className="opacity-50" />}
                    <span
                      className={idx === chain.length - 1 ? "font-medium text-[var(--fg)]" : ""}
                    >
                      {step}
                    </span>
                  </span>
                ))}
              </div>
            </div>

            <div className="flex items-center gap-2 flex-none">
              {resolvedLeafNode && (
                <>
                  <span className="tag text-[11px] mut">{resolvedLeafNode.type}</span>
                  <span
                    className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-mono tabular-nums font-medium border bd"
                    style={{
                      background: "var(--card2)",
                      color: delayColor(resolvedLeafNode.delay),
                    }}
                  >
                    <span
                      className="w-1.5 h-1.5 rounded-full"
                      style={{ background: delayColor(resolvedLeafNode.delay) }}
                    />
                    {delayText(resolvedLeafNode.delay)}
                  </span>
                </>
              )}
            </div>
          </div>

          {/* Strategy Shortcuts (Subgroups / DIRECT / REJECT) */}
          {strategyItems.length > 0 && (
            <div>
              <div className="flex items-center gap-1.5 text-[11.5px] font-medium mut mb-2 px-0.5">
                <Layers size={12} />
                <span>策略入口 ({strategyItems.length})</span>
              </div>
              <div className="flex flex-wrap gap-2">
                {strategyItems.map((name) => {
                  const subGroup = groups.find((x) => x.name === name);
                  const isActive = g.now === name;
                  const subLeaf = subGroup
                    ? findNode(resolveChain(subGroup, groups).slice(-1)[0], nodes)
                    : undefined;
                  return (
                    <button
                      key={name}
                      type="button"
                      onClick={() => onSelect(g.name, name)}
                      className="rounded-xl border px-3.5 py-2.5 flex items-center gap-2.5 cursor-pointer transition-all duration-200 active:scale-[0.97] text-left"
                      style={{
                        background: isActive
                          ? "color-mix(in srgb, var(--acc) 10%, var(--card))"
                          : "var(--card)",
                        borderColor: isActive
                          ? "color-mix(in srgb, var(--acc) 60%, transparent)"
                          : "var(--bd)",
                        boxShadow: isActive
                          ? "0 3px 12px color-mix(in srgb, var(--acc) 14%, transparent)"
                          : "var(--card-shadow)",
                      }}
                    >
                      <div className="min-w-0">
                        <div className="flex items-center gap-1.5">
                          <span className="font-medium text-[13px] truncate">{name}</span>
                          {isActive && (
                            <span
                              className="w-4 h-4 rounded-full flex items-center justify-center flex-none"
                              style={{ background: "var(--acc)", color: "#fff" }}
                            >
                              <Check size={10} strokeWidth={2.8} />
                            </span>
                          )}
                        </div>
                        <div className="text-[11px] mut flex items-center gap-1.5 mt-0.5">
                          <span>{subGroup ? groupTypeLabel(subGroup.type) : "内置策略"}</span>
                          {subGroup && (
                            <span className="truncate max-w-[120px]">· {subGroup.now}</span>
                          )}
                          {subLeaf && subLeaf.delay > 0 && (
                            <span
                              className="font-mono tabular-nums"
                              style={{ color: delayColor(subLeaf.delay) }}
                            >
                              {delayText(subLeaf.delay)}
                            </span>
                          )}
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {/* Available Real Server Nodes */}
          <div>
            <div className="flex items-center justify-between gap-2 text-[11.5px] font-medium mut mb-2 px-0.5">
              <span className="inline-flex items-center gap-1.5">
                <Server size={12} />
                <span>可用节点 ({activeRealItems.length})</span>
              </span>
              {g.type !== "Selector" && (
                <span className="text-[11px] font-normal">
                  {g.type === "URLTest"
                    ? "自动择优选用延迟最低的可用节点"
                    : "按顺序选用第一个可用节点"}
                </span>
              )}
            </div>

            {activeRealItems.length === 0 ? (
              <div className="card p-6 text-center mut text-xs">
                {query
                  ? `未找到匹配 “${query}” 的可用节点`
                  : "当前策略组下暂无可用节点（可在下方已禁用列表中重新启用）"}
              </div>
            ) : (
              <div className="g-nodes">
                {activeRealItems.map((name) => {
                  const n = findNode(name, nodes) || findNode(name, allProfileNodes);
                  const testing = !!testingMap[name];
                  const isActive = g.now === name;
                  const delay = n?.delay || 0;
                  const barPct =
                    delay > 0 ? Math.max(18, Math.min(100, Math.round(100 - delay / 6))) : 0;

                  return (
                    <div
                      key={name}
                      onClick={() => onSelect(g.name, name)}
                      className="rounded-xl border p-3.5 flex flex-col justify-between gap-3 cursor-pointer transition-all duration-200 relative overflow-hidden hover:border-[var(--acc)] active:scale-[0.985]"
                      style={{
                        background: isActive
                          ? "color-mix(in srgb, var(--acc) 7%, var(--card))"
                          : "var(--card)",
                        borderColor: isActive
                          ? "color-mix(in srgb, var(--acc) 62%, transparent)"
                          : "var(--bd)",
                        boxShadow: isActive
                          ? "0 5px 18px color-mix(in srgb, var(--acc) 14%, transparent)"
                          : "var(--card-shadow)",
                      }}
                    >
                      {isActive && (
                        <span
                          className="absolute left-0 top-2.5 bottom-2.5 w-[3px] rounded-r-full"
                          style={{ background: "var(--acc)" }}
                        />
                      )}

                      <div className="flex items-start justify-between gap-2">
                        <div className="flex items-center gap-1.5 min-w-0">
                          {isActive && (
                            <span
                              className="w-4 h-4 rounded-full flex items-center justify-center flex-none"
                              style={{ background: "var(--acc)", color: "#fff" }}
                            >
                              <Check size={10} strokeWidth={2.8} />
                            </span>
                          )}
                          <div
                            className="font-semibold text-[13.5px] leading-snug truncate"
                            title={name}
                          >
                            {name}
                          </div>
                        </div>

                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            onToggleDisableNode(name);
                          }}
                          title="禁用该节点（自动选择与故障转移均不再选中）"
                          className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md border bd text-[11px] font-medium cursor-pointer transition-colors flex-none whitespace-nowrap mut hover:text-[var(--err)] hover:border-[var(--err)]"
                          style={{ background: "var(--card2)" }}
                        >
                          <Ban size={10.5} />
                          <span>禁用</span>
                        </button>
                      </div>

                      <div className="flex items-center justify-between gap-2 text-[11.5px]">
                        <div className="flex items-center gap-1.5 min-w-0 flex-wrap">
                          <span className="tag !py-0.5">{n ? n.type : "节点"}</span>
                          {n?.udp && <span className="tag !py-0.5">UDP</span>}
                        </div>
                        <div className="flex-none whitespace-nowrap">
                          {testing ? (
                            <Loader2 size={13} className="animate-spin mut" />
                          ) : n ? (
                            <span
                              className="inline-flex items-center gap-1.5 px-2 py-0.5 rounded-full font-mono tabular-nums font-medium text-[11.5px]"
                              style={{
                                color: delayColor(delay),
                                background:
                                  delay > 0
                                    ? `color-mix(in srgb, ${delayColor(delay)} 10%, transparent)`
                                    : "transparent",
                              }}
                            >
                              {delay > 0 && (
                                <span
                                  className="w-1.5 h-1.5 rounded-full"
                                  style={{ background: delayColor(delay) }}
                                />
                              )}
                              {delayText(delay)}
                            </span>
                          ) : null}
                        </div>
                      </div>

                      {barPct > 0 && (
                        <div
                          className="absolute left-0 right-0 bottom-0 h-[2px]"
                          style={{ background: "var(--card2)" }}
                        >
                          <div
                            className="h-full transition-all duration-300"
                            style={{
                              width: `${barPct}%`,
                              background: delayColor(delay),
                              opacity: 0.75,
                            }}
                          />
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          {/* Collapsible Compact Disabled Nodes Tray */}
          {disabledItems.length > 0 && (
            <div className="card p-3.5">
              <button
                type="button"
                onClick={() => setShowDisabled((v) => !v)}
                className="w-full flex items-center justify-between gap-2 cursor-pointer text-left"
              >
                <div className="flex items-center gap-2 min-w-0">
                  {showDisabled ? (
                    <ChevronDown size={14} className="mut flex-none" />
                  ) : (
                    <ChevronRight size={14} className="mut flex-none" />
                  )}
                  <span className="text-[12.5px] font-medium mut">
                    已禁用节点 ({disabledItems.length})
                  </span>
                  <span className="text-[11px] mut truncate hidden sm:inline">
                    · 自动选择与故障转移均已排除，点击右侧即可重新启用
                  </span>
                </div>
                <span className="text-[11px] mut flex-none">
                  {showDisabled ? "收起" : "展开"}
                </span>
              </button>

              {showDisabled && (
                <div className="mt-2.5 pt-2.5 border-t bd flex flex-wrap gap-2 fade-expand">
                  {disabledItems.map((name) => {
                    const n = findNode(name, nodes) || findNode(name, allProfileNodes);
                    return (
                      <div
                        key={name}
                        className="inline-flex items-center gap-2 pl-3 pr-1.5 py-1.5 rounded-lg border border-dashed bd text-xs"
                        style={{ background: "var(--card2)" }}
                      >
                        <span className="line-through mut font-medium truncate max-w-[160px]" title={name}>
                          {name}
                        </span>
                        {n && (
                          <span className="text-[10.5px] mut opacity-75">{n.type}</span>
                        )}
                        <button
                          type="button"
                          onClick={() => onToggleDisableNode(name)}
                          className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md text-[11px] font-medium cursor-pointer transition-all active:scale-95"
                          style={{
                            background: "color-mix(in srgb, var(--ok) 14%, var(--card))",
                            color: "var(--ok)",
                          }}
                        >
                          <CheckCircle2 size={11} />
                          启用
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
