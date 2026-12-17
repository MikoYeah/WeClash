import { useEffect, useState } from "react";
import { Copy, Database, FileCode2, Plus, RefreshCw, SlidersHorizontal, Trash2 } from "lucide-react";
import { createT } from "../i18n";
import type { AppLanguage, OverrideItem, ProfileItem, ProviderInfo } from "../types";

interface ProfilesProps {
  lang: AppLanguage;
  profiles: ProfileItem[];
  overrides: OverrideItem[];
  providers: ProviderInfo[];
  refreshingId: string | null;
  refreshingProvider: string | null;
  onOpenImport: () => void;
  onOpenAddNode: (profile: ProfileItem) => void;
  onEditMeta: (profile: ProfileItem) => void;
  onEditYaml: (profile: ProfileItem) => void;
  onCopyUrl: (url: string) => void;
  onActivate: (id: string) => void;
  onRefresh: (id: string) => void;
  onRefreshAll: () => void;
  onDelete: (id: string) => void;
  onEditMerge: () => void;
  onEditScript: () => void;
  onToggleOverride: (id: string) => void;
  onRefreshProvider: (p: ProviderInfo) => void;
  onReloadProviders: () => void;
}

export function Profiles({
  lang,
  profiles,
  overrides,
  providers,
  refreshingId,
  refreshingProvider,
  onOpenImport,
  onOpenAddNode,
  onEditMeta,
  onCopyUrl,
  onActivate,
  onRefresh,
  onRefreshAll,
  onDelete,
  onEditMerge,
  onEditScript,
  onToggleOverride,
  onRefreshProvider,
  onReloadProviders,
}: ProfilesProps) {
  const t = createT(lang);
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);

  useEffect(() => {
    if (!confirmDeleteId) return;
    const timer = window.setTimeout(() => setConfirmDeleteId(null), 3500);
    return () => window.clearTimeout(timer);
  }, [confirmDeleteId]);

  return (
    <div>
      <div className="flex flex-wrap items-end justify-between gap-3 mb-4">
        <div className="min-w-0">
          <div className="text-[22px] font-semibold tracking-tight leading-tight">
            {t("profilesTitle")}
          </div>
          <div className="text-[12.5px] mut mt-1">
            {profiles.length} {t("configsLabel")} · 点击卡片切换订阅，支持单条节点追加、删改与多协议订阅导入
          </div>
        </div>
        <div className="flex gap-2">
          <button type="button" className="btn" onClick={onRefreshAll}>
            <RefreshCw size={14} />
            {t("updateAll")}
          </button>
          <button type="button" className="btn pri" onClick={onOpenImport}>
            <Plus size={14} />
            {t("importBtn")}
          </button>
        </div>
      </div>

      <div className="g-subs">
        {profiles.map((s) => {
          const confirmingDel = confirmDeleteId === s.id;
          return (
            <div
              key={s.id}
              className="card p-4 cursor-pointer min-w-0 flex flex-col justify-between"
              style={
                s.active
                  ? {
                      borderColor: "var(--acc)",
                      boxShadow: "0 0 0 1px var(--acc) inset",
                    }
                  : undefined
              }
              onClick={() => onActivate(s.id)}
            >
              <div>
                <div className="flex justify-between items-start gap-2">
                  <div className="min-w-0 flex-1">
                    <div className="font-semibold flex items-center gap-1.5 flex-wrap">
                      <span className="truncate">{s.name}</span>
                      {s.active && (
                        <span className="tag !py-0" style={{ color: "var(--acc)" }}>
                          {t("inUse")}
                        </span>
                      )}
                      {!s.local && (s.updateIntervalHours || 0) > 0 && (
                        <span className="tag !py-0 text-[10.5px] mut">
                          每 {s.updateIntervalHours}h 更新
                        </span>
                      )}
                    </div>
                    <div className="text-[11px] mut truncate mt-0.5" title={s.url}>
                      {s.url}
                    </div>
                  </div>
                </div>

                {s.local || s.totalGb <= 0 ? (
                  <div className="text-xs mut mt-3.5">
                    {s.local ? "本地配置文件" : "未返回流量统计"}
                  </div>
                ) : (
                  <>
                    <div className="mt-3.5 h-1.5 rounded bg-black/30 overflow-hidden">
                      <div
                        className="h-full grad"
                        style={{
                          width: `${Math.min(100, (s.usedGb / s.totalGb) * 100)}%`,
                        }}
                      />
                    </div>
                    <div className="flex justify-between text-[11px] mut mt-1.5">
                      <span>
                        {s.usedGb} / {s.totalGb} GB
                      </span>
                      <span>到期 {s.expire}</span>
                    </div>
                  </>
                )}

                <div className="flex justify-between text-[11px] mut mt-2">
                  <span>{s.nodesCount} 个节点</span>
                  <span>更新于 {s.updatedAt}</span>
                </div>
              </div>

              <div
                className="flex items-center justify-between gap-1.5 mt-3 pt-2.5 border-t bd flex-wrap"
                onClick={(e) => e.stopPropagation()}
              >
                <div className="flex items-center gap-1.5 flex-wrap">
                  <button
                    type="button"
                    className="btn !py-1 !px-2.5 text-[11.5px]"
                    title="直接向此配置追加单条或多条 ss:// / vless:// / vmess:// / trojan:// / hy2:// 节点"
                    onClick={() => onOpenAddNode(s)}
                  >
                    <Plus size={12} />
                    加节点
                  </button>
                  <button
                    type="button"
                    className="btn !py-1 !px-2.5 text-[11.5px]"
                    title="管理节点列表、修改订阅名称、链接、自动更新频率（高级 YAML 也在其中）"
                    onClick={() => onEditMeta(s)}
                  >
                    <SlidersHorizontal size={12} />
                    管理
                  </button>
                  {!s.local && (
                    <button
                      type="button"
                      className="btn !py-1 !px-2.5 text-[11.5px]"
                      title="立即拉取最新订阅节点"
                      onClick={() => onRefresh(s.id)}
                    >
                      <RefreshCw
                        size={12}
                        className={refreshingId === s.id ? "animate-spin" : ""}
                      />
                      更新
                    </button>
                  )}
                  {!s.local && (
                    <button
                      type="button"
                      className="btn !py-1 !px-2 text-[11.5px] mut"
                      title="复制订阅链接"
                      onClick={() => onCopyUrl(s.url)}
                    >
                      <Copy size={12} />
                      复制
                    </button>
                  )}
                </div>

                {profiles.length > 1 && (
                  <button
                    type="button"
                    className="btn !py-1 !px-2 text-[11.5px]"
                    style={
                      confirmingDel
                        ? {
                            borderColor: "color-mix(in srgb, var(--err) 55%, transparent)",
                            color: "var(--err)",
                          }
                        : undefined
                    }
                    title="删除此配置"
                    onClick={() => {
                      if (confirmingDel) {
                        setConfirmDeleteId(null);
                        onDelete(s.id);
                      } else {
                        setConfirmDeleteId(s.id);
                      }
                    }}
                  >
                    <Trash2 size={12} />
                    {confirmingDel && <span>确认删除?</span>}
                  </button>
                )}
              </div>
            </div>
          );
        })}

        <div
          className="card p-4 border-dashed flex flex-col items-center justify-center mut cursor-pointer min-h-[140px] hover:border-[var(--acc)] transition-colors"
          onClick={onOpenImport}
        >
          <div
            className="w-10 h-10 rounded-full flex items-center justify-center"
            style={{ background: "var(--card2)" }}
          >
            <Plus size={20} />
          </div>
          <div className="text-xs mt-2">{t("importHint")}</div>
        </div>
      </div>

      <div className="card p-4 mt-4">
        <div className="flex flex-wrap items-center justify-between gap-2 mb-1">
          <div className="font-semibold">{t("overrides")}</div>
          <div className="flex items-center gap-1.5">
            <button type="button" className="btn !py-1 !px-2.5 text-[11.5px] mut" onClick={onEditMerge}>
              <FileCode2 size={12} />
              高级：merge.yaml
            </button>
            <button type="button" className="btn !py-1 !px-2.5 text-[11.5px] mut" onClick={onEditScript}>
              <FileCode2 size={12} />
              高级：script.js
            </button>
          </div>
        </div>
        <div className="text-xs mut mb-3">
          常用增强直接点开关即可生效；日常浏览器/域名分流建议去「规则」页可视化配置，无需手改代码
        </div>
        <div className="flex gap-2 flex-wrap">
          {overrides.map((ov) => (
            <div
              key={ov.id}
              className="tag !px-2.5 !py-1.5 flex items-center gap-2 cursor-pointer"
              title={ov.description}
              onClick={() => onToggleOverride(ov.id)}
            >
              <span>{ov.name}</span>
              <span
                className={`tog ${ov.enabled ? "on" : ""}`}
                style={{ transform: "scale(0.7)" }}
              />
            </div>
          ))}
        </div>
      </div>

      <div className="card p-4 mt-4">
        <div className="flex items-center justify-between gap-2 mb-2.5">
          <div className="flex items-center gap-2">
            <Database size={15} className="mut" />
            <span className="font-semibold">资源提供者 (Proxy / Rule Providers)</span>
            <span className="tag !py-0 text-[11px] mut">{providers.length}</span>
          </div>
          <button type="button" className="btn text-xs" onClick={onReloadProviders}>
            <RefreshCw size={12} />
            刷新列表
          </button>
        </div>
        {providers.length === 0 ? (
          <div className="text-xs mut">
            当前运行的订阅未包含外部 Proxy / Rule Providers（如果订阅使用外部规则集或节点集，启动内核后会在此展示并支持一键更新）。
          </div>
        ) : (
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2.5">
            {providers.map((p) => {
              const key = `${p.kind}:${p.name}`;
              return (
                <div
                  key={key}
                  className="rounded-xl border bd p-3 flex items-center justify-between gap-2"
                  style={{ background: "var(--card2)" }}
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="font-medium text-[13px] truncate">{p.name}</span>
                      <span className="tag !py-0 text-[10.5px]">
                        {p.kind === "proxy" ? "节点集" : "规则集"}
                      </span>
                    </div>
                    <div className="text-[11px] mut mt-1">
                      {p.count} 条 · {p.vehicleType} · {p.updatedAt}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn icon flex-none"
                    title="更新该 Provider"
                    onClick={() => onRefreshProvider(p)}
                  >
                    <RefreshCw
                      size={13}
                      className={refreshingProvider === key ? "animate-spin" : ""}
                    />
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
