import { useCallback, useEffect, useState } from "react";
import { BookmarkPlus, Copy, FileCode2, Plus, Save, ShieldCheck, SlidersHorizontal, Trash2, X } from "lucide-react";
import { listProfileNodes } from "../api/backend";
import type { ProfileItem, ProfileNodeSummary, SavedNetworkProfile } from "../types";

export function ImportSubModal({
  open,
  loading,
  profiles,
  defaultMode = "new",
  defaultTargetId = null,
  onClose,
  onImport,
  onAppendNodes,
}: {
  open: boolean;
  loading: boolean;
  profiles: ProfileItem[];
  defaultMode?: "new" | "append";
  defaultTargetId?: string | null;
  onClose: () => void;
  onImport: (url: string, name: string) => void;
  onAppendNodes: (targetId: string, links: string) => void;
}) {
  const [mode, setMode] = useState<"new" | "append">(defaultMode);
  const [targetId, setTargetId] = useState<string>("");
  const [url, setUrl] = useState("");
  const [name, setName] = useState("");

  useEffect(() => {
    if (!open) return;
    setMode(defaultMode);
    const active = profiles.find((p) => p.active) || profiles[0];
    setTargetId(defaultTargetId || active?.id || "");
    setUrl("");
    setName("");
  }, [open, defaultMode, defaultTargetId, profiles]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-40 bg-black/55 backdrop-blur-sm flex items-end sm:items-center justify-center p-3"
      onClick={onClose}
    >
      <div
        className="card p-5 w-full max-w-[470px] shadow-2xl menu-pop"
        style={{ background: "var(--bg)" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between mb-3">
          <div className="font-semibold text-[15px]">
            {mode === "append" ? "追加节点到已有配置" : "导入订阅 / 节点"}
          </div>
          <button type="button" className="btn icon mut" onClick={onClose}>
            <X size={15} />
          </button>
        </div>

        {profiles.length > 0 && (
          <div className="seg w-full mb-3.5">
            <button
              type="button"
              className={`flex-1 text-xs ${mode === "new" ? "on" : ""}`}
              onClick={() => setMode("new")}
            >
              导入为新配置
            </button>
            <button
              type="button"
              className={`flex-1 text-xs ${mode === "append" ? "on" : ""}`}
              onClick={() => setMode("append")}
            >
              追加节点到已有配置
            </button>
          </div>
        )}

        {mode === "append" && (
          <div className="mb-3">
            <label className="text-xs mut">目标配置文件</label>
            <select
              className="inp w-full mt-1 text-xs"
              value={targetId}
              onChange={(e) => setTargetId(e.target.value)}
            >
              {profiles.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} ({p.nodesCount} 个节点{p.active ? " · 使用中" : ""})
                </option>
              ))}
            </select>
          </div>
        )}

        <label className="text-xs mut">
          {mode === "append"
            ? "粘贴单条或多条节点链接（每条换行，支持 ss:// / vmess:// / vless:// / trojan:// / hy2:// / ssconf://）"
            : "订阅链接、节点链接或完整 YAML（多条节点可换行分隔）"}
        </label>
        <textarea
          rows={4}
          autoFocus
          className="inp w-full mb-3 mt-1 font-mono text-xs resize-none scroll select-text"
          placeholder={
            mode === "append"
              ? "ss://...\n或 vmess:// / vless:// / trojan:// / hy2:// / ssconf://"
              : "https://example.com/sub?token=...\n或直接粘贴单条/多条 ss:// / vmess:// / vless:// / trojan:// / hy2:// 链接"
          }
          value={url}
          onChange={(e) => setUrl(e.target.value)}
        />

        {mode === "new" && (
          <>
            <label className="text-xs mut">配置名称（可选，留空自动识别）</label>
            <input
              className="inp w-full mb-3 mt-1"
              placeholder="我的订阅"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </>
        )}

        <div className="text-[11.5px] mut mb-4 leading-relaxed">
          {mode === "append"
            ? "新节点会自动去重命名并加入该配置的策略组，无需手动编辑 YAML。"
            : "支持 Clash / mihomo YAML、Base64 订阅、Outline (ssconf://)、单条/批量节点链接（ss / vmess / vless / trojan / hy2 / socks5）及本地 YAML 路径。"}
        </div>

        <div className="flex justify-end gap-2">
          <button type="button" className="btn" onClick={onClose} disabled={loading}>
            取消
          </button>
          <button
            type="button"
            className="btn pri"
            disabled={loading || !url.trim() || (mode === "append" && !targetId)}
            onClick={() =>
              mode === "append"
                ? onAppendNodes(targetId, url.trim())
                : onImport(url.trim(), name.trim())
            }
          >
            {loading
              ? mode === "append"
                ? "添加中…"
                : "导入中…"
              : mode === "append"
                ? "追加节点"
                : "导入"}
          </button>
        </div>
      </div>
    </div>
  );
}

export function TunHelperModal({
  open,
  loading,
  onClose,
  onAuthorize,
}: {
  open: boolean;
  loading: boolean;
  onClose: () => void;
  onAuthorize: () => void;
}) {
  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-40 bg-black/55 backdrop-blur-sm flex items-end sm:items-center justify-center p-3"
      onClick={onClose}
    >
      <div
        className="card p-5 w-full max-w-[420px] shadow-2xl"
        style={{ background: "var(--bg)" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-3 mb-3">
          <div className="w-10 h-10 rounded-xl grad text-white flex items-center justify-center flex-none">
            <ShieldCheck size={20} />
          </div>
          <div>
            <div className="font-semibold text-[14px]">启用 TUN</div>
            <div className="text-xs mut">系统需要管理员授权以创建虚拟网卡</div>
          </div>
        </div>
        <div
          className="card p-3 text-xs mut space-y-1.5 mb-4"
          style={{ background: "var(--card2)" }}
        >
          <div>• macOS 在启动 TUN 时按需授权，关闭后释放权限</div>
          <div>• 开启后可接管终端 (git / ssh / curl)、UDP 及游戏流量</div>
          <div>• macOS 将创建 utun 虚拟网卡并自动接管系统路由</div>
        </div>
        <div className="flex justify-end gap-2">
          <button className="btn" onClick={onClose} disabled={loading}>
            暂不开启
          </button>
          <button className="btn pri" onClick={onAuthorize} disabled={loading}>
            {loading ? "授权中…" : "授权并开启 TUN"}
          </button>
        </div>
      </div>
    </div>
  );
}

export function YamlEditorModal({
  open,
  title,
  initialContent,
  saving,
  error,
  onClose,
  onCopy,
  onSave,
}: {
  open: boolean;
  title: string;
  initialContent: string;
  saving: boolean;
  error: string | null;
  onClose: () => void;
  onCopy: (content: string) => void;
  onSave: (content: string) => void;
}) {
  const [content, setContent] = useState(initialContent);

  useEffect(() => {
    setContent(initialContent);
  }, [initialContent, open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        if (!saving) onSave(content);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [content, onSave, open, saving]);

  if (!open) return null;
  const lines = content.split("\n").length;

  return (
    <div
      className="fixed inset-0 z-40 bg-black/60 backdrop-blur-sm flex items-center justify-center p-3 sm:p-6"
      onClick={onClose}
    >
      <div
        className="card w-full max-w-[860px] h-[min(82vh,680px)] flex flex-col overflow-hidden shadow-2xl"
        style={{ background: "var(--bg)" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between gap-2 px-4 py-3 border-b bd">
          <div className="flex items-center gap-2 min-w-0">
            <FileCode2 size={16} style={{ color: "var(--acc)" }} className="flex-none" />
            <span className="font-semibold text-[14px] truncate">{title}</span>
            <span className="tag font-mono text-[11px]">{lines} 行 · YAML</span>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              className="btn text-xs"
              onClick={() => onCopy(content)}
            >
              <Copy size={13} />
              复制
            </button>
            <button
              type="button"
              className="btn pri text-xs"
              disabled={saving}
              onClick={() => onSave(content)}
            >
              <Save size={13} />
              {saving ? "保存中…" : "保存并应用 (⌘S)"}
            </button>
            <button
              type="button"
              className="btn icon mut hover:text-[var(--fg)]"
              onClick={onClose}
              title="关闭 (Esc)"
            >
              <X size={15} />
            </button>
          </div>
        </div>

        {error && (
          <div
            className="px-4 py-2 text-xs border-b bd"
            style={{
              background: "color-mix(in srgb, var(--err) 14%, transparent)",
              color: "var(--err)",
            }}
          >
            {error}
          </div>
        )}

        <textarea
          className="flex-1 w-full p-4 font-mono text-[12.5px] leading-relaxed bg-transparent outline-none resize-none scroll select-text"
          style={{ color: "var(--fg)", tabSize: 2 }}
          spellCheck={false}
          value={content}
          onChange={(e) => setContent(e.target.value)}
        />
      </div>
    </div>
  );
}

export function SaveNetworkModal({
  open,
  saving,
  existing,
  activeId,
  onClose,
  onSave,
}: {
  open: boolean;
  saving: boolean;
  existing: SavedNetworkProfile[];
  activeId: string | null;
  onClose: () => void;
  onSave: (name: string, overwriteId?: string) => void;
}) {
  const [mode, setMode] = useState<"new" | "overwrite">("new");
  const [name, setName] = useState("");
  const [targetId, setTargetId] = useState<string>("");

  useEffect(() => {
    if (!open) return;
    if (existing.length > 0) {
      const def = existing.find((x) => x.id === activeId) || existing[0];
      setTargetId(def.id);
      setMode("new");
      setName("");
    } else {
      setMode("new");
      setName("公司常用网络");
      setTargetId("");
    }
  }, [open, existing, activeId]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-40 bg-black/55 backdrop-blur-sm flex items-end sm:items-center justify-center p-3"
      onClick={onClose}
    >
      <div
        className="card p-5 w-full max-w-[430px] shadow-2xl menu-pop"
        style={{ background: "var(--bg)" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between mb-3">
          <div className="flex items-center gap-2 font-semibold text-[15px]">
            <BookmarkPlus size={16} style={{ color: "var(--acc)" }} />
            <span>保存当前网络为常用快照</span>
          </div>
          <button type="button" className="btn icon mut" onClick={onClose}>
            <X size={15} />
          </button>
        </div>

        {existing.length > 0 && (
          <div className="seg w-full mb-3.5">
            <button
              type="button"
              className={`flex-1 ${mode === "new" ? "on" : ""}`}
              onClick={() => setMode("new")}
            >
              另存为新场景
            </button>
            <button
              type="button"
              className={`flex-1 ${mode === "overwrite" ? "on" : ""}`}
              onClick={() => setMode("overwrite")}
            >
              覆写更新已有
            </button>
          </div>
        )}

        {mode === "new" ? (
          <div className="mb-4">
            <label className="text-xs mut">常用网络名称（如：公司内网、家里直连、日本静态）</label>
            <input
              autoFocus
              className="inp w-full mt-1.5"
              placeholder={`常用网络 ${existing.length + 1}`}
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </div>
        ) : (
          <div className="mb-4 space-y-2">
            <label className="text-xs mut">选择要覆写更新的常用网络</label>
            <div className="space-y-1.5 max-h-[180px] overflow-auto scroll">
              {existing.map((p) => (
                <div
                  key={p.id}
                  onClick={() => setTargetId(p.id)}
                  className={`node !p-2.5 ${targetId === p.id ? "sel" : ""}`}
                >
                  <div className="flex items-center justify-between gap-2 text-[13px] font-medium">
                    <span className="truncate">{p.name}</span>
                    <span className="text-[11px] mut flex-none">{p.savedAt}</span>
                  </div>
                  <div className="text-[11px] mut truncate mt-0.5">{p.summary}</div>
                </div>
              ))}
            </div>
          </div>
        )}

        <div className="text-[11.5px] mut mb-4">
          将完整记录当前的代理模式、TUN 协议栈、选中节点、链式静态 IP、浏览器独立代理与系统代理配置。
        </div>

        <div className="flex justify-end gap-2">
          <button type="button" className="btn" onClick={onClose} disabled={saving}>
            取消
          </button>
          <button
            type="button"
            className="btn pri"
            disabled={saving || (mode === "overwrite" && !targetId)}
            onClick={() =>
              mode === "overwrite"
                ? onSave("", targetId)
                : onSave(name.trim() || `常用网络 ${existing.length + 1}`)
            }
          >
            {saving ? "保存中…" : mode === "overwrite" ? "覆写更新" : "保存快照"}
          </button>
        </div>
      </div>
    </div>
  );
}

export function EditProfileModal({
  profile,
  saving,
  onClose,
  onSave,
  onCopyUrl,
  onOpenYaml,
  onAppendNodes,
  onRemoveNode,
}: {
  profile: ProfileItem | null;
  saving: boolean;
  onClose: () => void;
  onSave: (id: string, name: string, url: string, updateIntervalHours: number) => void;
  onCopyUrl: (url: string) => void;
  onOpenYaml: (profile: ProfileItem) => void;
  onAppendNodes: (id: string, links: string) => Promise<boolean>;
  onRemoveNode: (id: string, nodeName: string) => Promise<boolean>;
}) {
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [interval, setInterval] = useState(0);
  const [nodes, setNodes] = useState<ProfileNodeSummary[]>([]);
  const [loadingNodes, setLoadingNodes] = useState(false);
  const [newNodeLink, setNewNodeLink] = useState("");
  const [addingNode, setAddingNode] = useState(false);
  const [removingNode, setRemovingNode] = useState<string | null>(null);
  const [nodeError, setNodeError] = useState<string | null>(null);

  const reloadNodes = useCallback(async (profileId: string) => {
    setLoadingNodes(true);
    setNodeError(null);
    try {
      const list = await listProfileNodes(profileId);
      setNodes(list);
    } catch (e: any) {
      setNodeError(String(e));
    } finally {
      setLoadingNodes(false);
    }
  }, []);

  useEffect(() => {
    if (!profile) return;
    setName(profile.name);
    setUrl(profile.url);
    setInterval(profile.updateIntervalHours || 0);
    setNewNodeLink("");
    setNodeError(null);
    void reloadNodes(profile.id);
  }, [profile?.id, reloadNodes]);

  if (!profile) return null;

  const handleQuickAdd = async () => {
    const trimmed = newNodeLink.trim();
    if (!trimmed || addingNode) return;
    setAddingNode(true);
    setNodeError(null);
    try {
      const ok = await onAppendNodes(profile.id, trimmed);
      if (ok) {
        setNewNodeLink("");
        await reloadNodes(profile.id);
      }
    } catch (e: any) {
      setNodeError(String(e));
    } finally {
      setAddingNode(false);
    }
  };

  const handleDeleteNode = async (nodeName: string) => {
    if (removingNode) return;
    setRemovingNode(nodeName);
    setNodeError(null);
    try {
      const ok = await onRemoveNode(profile.id, nodeName);
      if (ok) {
        await reloadNodes(profile.id);
      }
    } catch (e: any) {
      setNodeError(String(e));
    } finally {
      setRemovingNode(null);
    }
  };

  return (
    <div
      className="fixed inset-0 z-40 bg-black/55 backdrop-blur-sm flex items-end sm:items-center justify-center p-3"
      onClick={onClose}
    >
      <div
        className="card p-5 w-full max-w-[540px] max-h-[86vh] flex flex-col shadow-2xl menu-pop"
        style={{ background: "var(--bg)" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between mb-3.5 flex-none">
          <div className="flex items-center gap-2 font-semibold text-[15px]">
            <SlidersHorizontal size={16} style={{ color: "var(--acc)" }} />
            <span>管理订阅配置</span>
          </div>
          <button type="button" className="btn icon mut" onClick={onClose}>
            <X size={15} />
          </button>
        </div>

        <div className="space-y-3.5 mb-4 overflow-y-auto scroll pr-1">
          <div>
            <label className="text-xs mut">配置名称</label>
            <input
              className="inp w-full mt-1"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </div>

          {!profile.local && (
            <div>
              <div className="flex items-center justify-between">
                <label className="text-xs mut">订阅链接 (URL)</label>
                <button
                  type="button"
                  className="text-[11px] flex items-center gap-1 cursor-pointer hover:underline"
                  style={{ color: "var(--acc)" }}
                  onClick={() => onCopyUrl(url)}
                >
                  <Copy size={11} />
                  复制链接
                </button>
              </div>
              <textarea
                rows={2}
                className="inp w-full mt-1 font-mono text-xs resize-none select-text"
                value={url}
                onChange={(e) => setUrl(e.target.value)}
              />
            </div>
          )}

          {!profile.local && (
            <div>
              <label className="text-xs mut">独立自动更新频率</label>
              <div className="seg w-full mt-1">
                {(
                  [
                    [0, "跟随全局"],
                    [6, "6 小时"],
                    [12, "12 小时"],
                    [24, "24 小时"],
                  ] as [number, string][]
                ).map(([h, lbl]) => (
                  <button
                    key={h}
                    type="button"
                    className={`flex-1 text-xs ${interval === h ? "on" : ""}`}
                    onClick={() => setInterval(h)}
                  >
                    {lbl}
                  </button>
                ))}
              </div>
            </div>
          )}

          <div
            className="rounded-xl border bd p-3 space-y-2"
            style={{ background: "var(--card2)" }}
          >
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-medium">快速添加节点链接</span>
              <span className="text-[10.5px] mut">ss / vmess / vless / trojan / hy2 / ssconf</span>
            </div>
            <div className="flex gap-2 items-start">
              <textarea
                rows={2}
                className="inp flex-1 font-mono text-xs resize-none scroll select-text"
                placeholder="粘贴单条或多条 ss:// ... 链接直接加入本配置"
                value={newNodeLink}
                onChange={(e) => setNewNodeLink(e.target.value)}
              />
              <button
                type="button"
                className="btn pri text-xs flex-none"
                disabled={addingNode || !newNodeLink.trim()}
                onClick={() => void handleQuickAdd()}
              >
                <Plus size={13} />
                {addingNode ? "添加中…" : "添加"}
              </button>
            </div>
            {nodeError && (
              <div className="text-[11px] break-words" style={{ color: "var(--err)" }}>
                {nodeError}
              </div>
            )}
          </div>

          <div
            className="rounded-xl border bd p-3 space-y-2"
            style={{ background: "var(--card2)" }}
          >
            <div className="flex items-center justify-between text-xs">
              <span className="font-medium">当前配置节点（{nodes.length} 个）</span>
              <span className="text-[11px] mut">更新于 {profile.updatedAt}</span>
            </div>
            {loadingNodes ? (
              <div className="text-[11.5px] mut py-2">正在读取节点列表…</div>
            ) : nodes.length === 0 ? (
              <div className="text-[11.5px] mut py-2">
                当前配置暂无独立节点，可在上方直接粘贴一条 ss:// 链接添加。
              </div>
            ) : (
              <div className="max-h-[180px] overflow-y-auto scroll space-y-1.5 pr-0.5">
                {nodes.map((n) => (
                  <div
                    key={n.name}
                    className="flex items-center justify-between gap-2 rounded-lg border bd px-2.5 py-1.5"
                    style={{ background: "var(--bg)" }}
                  >
                    <div className="min-w-0 flex-1">
                      <div className="text-xs font-medium truncate">{n.name}</div>
                      <div className="text-[10.5px] mut font-mono truncate">
                        {n.protocol} · {n.server}:{n.port}
                      </div>
                    </div>
                    <button
                      type="button"
                      className="btn icon !w-7 !h-7 mut hover:text-[var(--err)] flex-none"
                      title={`移除节点「${n.name}」`}
                      disabled={removingNode === n.name}
                      onClick={() => void handleDeleteNode(n.name)}
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>

        <div className="flex items-center justify-between gap-2 pt-3 border-t bd flex-none">
          <button
            type="button"
            className="btn text-xs"
            onClick={() => {
              const target = profile;
              onClose();
              onOpenYaml(target);
            }}
          >
            <FileCode2 size={13} />
            高级：编辑 YAML
          </button>
          <div className="flex gap-2">
            <button type="button" className="btn" onClick={onClose} disabled={saving}>
              取消
            </button>
            <button
              type="button"
              className="btn pri"
              disabled={saving || !name.trim()}
              onClick={() => onSave(profile.id, name.trim(), url.trim(), interval)}
            >
              {saving ? "保存中…" : "保存"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
