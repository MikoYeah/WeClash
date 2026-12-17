import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Activity,
  CheckCircle2,
  Cloud,
  Copy,
  Cpu,
  Globe,
  History,
  Loader2,
  Radar,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Trash2,
  Wifi,
} from "lucide-react";
import type { ExitIpCard, FullIpAuditReport } from "../types";

const HISTORY_KEY = "weclash-ip-audit-history-v1";

interface AuditHistoryEntry {
  id: string;
  checkedAt: string;
  nodeName: string;
  ip: string;
  countryCode: string;
  location: string;
  trustScore: number;
  trustLabel: string;
  ipTypeLabel: string;
  dnsStatus: string;
}

interface WebRtcProbeResult {
  checking: boolean;
  status: "safe" | "leaked" | "disabled";
  label: string;
  publicIps: string[];
  localIps: string[];
  note: string;
}

interface DeviceFingerprint {
  timezone: string;
  utcOffset: string;
  languages: string;
  osBrowser: string;
  cookieEnabled: boolean;
  webglRenderer: string;
  canvasHash: string;
  webglHash: string;
}

function countryFlag(cc: string): string {
  const code = (cc || "").trim().toUpperCase();
  if (code.length !== 2 || !/^[A-Z]{2}$/.test(code)) return "🌐";
  return String.fromCodePoint(
    0x1f1e6 + code.charCodeAt(0) - 65,
    0x1f1e6 + code.charCodeAt(1) - 65
  );
}

function fnv1aHex(str: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < str.length; i++) {
    h ^= str.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return (h >>> 0).toString(16).toUpperCase().padStart(8, "0");
}

function collectDeviceFingerprint(): DeviceFingerprint {
  const timezone =
    Intl.DateTimeFormat().resolvedOptions().timeZone || "Unknown";
  const offsetMin = -new Date().getTimezoneOffset();
  const sign = offsetMin >= 0 ? "+" : "-";
  const absH = Math.floor(Math.abs(offsetMin) / 60);
  const absM = Math.abs(offsetMin) % 60;
  const utcOffset = `UTC${sign}${absH}${absM ? `:${String(absM).padStart(2, "0")}` : ""}`;

  const languages = (navigator.languages || [navigator.language])
    .filter(Boolean)
    .join(", ");

  const ua = navigator.userAgent || "";
  const os = /Mac OS X/i.test(ua)
    ? "macOS"
    : /Windows/i.test(ua)
    ? "Windows"
    : /Linux/i.test(ua)
    ? "Linux"
    : "Desktop";
  const engineMatch =
    ua.match(/(Chrome|Safari|Edg|Firefox|AppleWebKit)\/[\d.]+/) || [];
  const osBrowser = `${os} / ${engineMatch[0] || "WebView"}`;

  let canvasHash = "UNAVAILABLE";
  try {
    const c = document.createElement("canvas");
    c.width = 220;
    c.height = 40;
    const ctx = c.getContext("2d");
    if (ctx) {
      ctx.fillStyle = "#f2f4f8";
      ctx.fillRect(0, 0, 220, 40);
      ctx.font = "15px -apple-system, sans-serif";
      ctx.fillStyle = "#4a6cf7";
      ctx.fillText("WeClash-FP-2026!@#", 8, 25);
      canvasHash = fnv1aHex(c.toDataURL());
    }
  } catch {
    // ignore
  }

  let webglRenderer = "Unavailable";
  let webglHash = "UNAVAILABLE";
  try {
    const c = document.createElement("canvas");
    const gl =
      (c.getContext("webgl2") as WebGLRenderingContext | null) ||
      (c.getContext("webgl") as WebGLRenderingContext | null);
    if (gl) {
      const dbg = gl.getExtension("WEBGL_debug_renderer_info");
      const renderer = dbg
        ? String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || "")
        : String(gl.getParameter(gl.RENDERER) || "");
      const vendor = dbg
        ? String(gl.getParameter(dbg.UNMASKED_VENDOR_WEBGL) || "")
        : String(gl.getParameter(gl.VENDOR) || "");
      webglRenderer = renderer || vendor || "WebGL";
      const params = [
        vendor,
        renderer,
        String(gl.getParameter(gl.VERSION) || ""),
        String(gl.getParameter(gl.SHADING_LANGUAGE_VERSION) || ""),
        String(gl.getParameter(gl.MAX_TEXTURE_SIZE) || ""),
      ].join("|");
      webglHash = fnv1aHex(params);
    }
  } catch {
    // ignore
  }

  return {
    timezone,
    utcOffset,
    languages,
    osBrowser,
    cookieEnabled: navigator.cookieEnabled,
    webglRenderer,
    canvasHash,
    webglHash,
  };
}

function isPrivateIp(ip: string): boolean {
  return (
    ip.startsWith("10.") ||
    ip.startsWith("192.168.") ||
    ip.startsWith("127.") ||
    /^172\.(1[6-9]|2\d|3[0-1])\./.test(ip) ||
    ip.endsWith(".local") ||
    ip.includes(":")
  );
}

async function runWebRtcLeakProbe(
  proxyExitIp?: string
): Promise<WebRtcProbeResult> {
  if (typeof RTCPeerConnection === "undefined") {
    return {
      checking: false,
      status: "disabled",
      label: "WebRTC 已禁用或不支持",
      publicIps: [],
      localIps: [],
      note: "当前 WebView 环境未暴露 RTCPeerConnection，无 UDP IP 泄露风险",
    };
  }
  return new Promise((resolve) => {
    const publicSet = new Set<string>();
    const localSet = new Set<string>();
    let done = false;
    let pc: RTCPeerConnection | null = null;

    const finish = () => {
      if (done) return;
      done = true;
      try {
        pc?.close();
      } catch {
        // ignore
      }
      const publicIps = Array.from(publicSet);
      const localIps = Array.from(localSet);
      const leakedNonProxy = publicIps.filter(
        (ip) => !proxyExitIp || ip !== proxyExitIp
      );
      if (leakedNonProxy.length > 0) {
        resolve({
          checking: false,
          status: "leaked",
          label: `检测到外部 UDP IP (${leakedNonProxy.length})`,
          publicIps,
          localIps,
          note: "STUN 探测返回了非代理公网 IP，建议开启 TUN 模式或在浏览器禁用 WebRTC 真实 IP",
        });
      } else {
        resolve({
          checking: false,
          status: "safe",
          label: "WebRTC 已禁用或无泄露",
          publicIps,
          localIps,
          note:
            publicIps.length > 0
              ? "WebRTC 出口与当前代理一致，未泄露真实 IP"
              : "未检测到真实公网 UDP 候选地址，无泄露风险",
        });
      }
    };

    try {
      pc = new RTCPeerConnection({
        iceServers: [
          { urls: "stun:stun.cloudflare.com:3478" },
          { urls: "stun:stun.l.google.com:19302" },
        ],
      });
      pc.createDataChannel("weclash-probe");
      pc.onicecandidate = (ev) => {
        const cand = ev.candidate?.candidate;
        if (!cand) {
          finish();
          return;
        }
        const m = cand.match(
          /(\d{1,3}(?:\.\d{1,3}){3}|[a-f0-9-]+\.local)/i
        );
        if (m) {
          const ip = m[1];
          if (isPrivateIp(ip)) localSet.add(ip);
          else publicSet.add(ip);
        }
      };
      pc.createOffer()
        .then((offer) => pc?.setLocalDescription(offer))
        .catch(() => finish());
      window.setTimeout(finish, 2200);
    } catch {
      finish();
    }
  });
}

function loadHistory(): AuditHistoryEntry[] {
  try {
    const raw = localStorage.getItem(HISTORY_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function saveHistory(list: AuditHistoryEntry[]) {
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(list.slice(0, 30)));
  } catch {
    // ignore
  }
}

interface IpCheckProps {
  report: FullIpAuditReport | null;
  loading: boolean;
  activeNodeName: string;
  running: boolean;
  isDemo?: boolean;
  onRunAudit: () => Promise<FullIpAuditReport | null>;
  onCopy: (text: string, msg?: string) => void;
}

export function IpCheck({
  report,
  loading,
  activeNodeName,
  running,
  isDemo,
  onRunAudit,
  onCopy,
}: IpCheckProps) {
  const fp = useMemo(() => collectDeviceFingerprint(), []);
  const [webrtc, setWebrtc] = useState<WebRtcProbeResult>({
    checking: false,
    status: "safe",
    label: "点击检测",
    publicIps: [],
    localIps: [],
    note: "使用 STUN 探测是否存在真实 UDP IP 泄露",
  });
  const [history, setHistory] = useState<AuditHistoryEntry[]>(() => loadHistory());

  const runWebRtc = useCallback(async (exitIp?: string) => {
    setWebrtc((prev) => ({ ...prev, checking: true }));
    if (isDemo) {
      await new Promise((r) => setTimeout(r, 260));
      setWebrtc({
        checking: false,
        status: "safe",
        label: "WebRTC 已禁用或无泄露",
        publicIps: [],
        localIps: [],
        note: "未检测到真实公网 UDP 候选地址，无泄露风险",
      });
      return;
    }
    const res = await runWebRtcLeakProbe(exitIp);
    setWebrtc(res);
  }, [isDemo]);

  const handleFullRun = useCallback(async () => {
    const [res] = await Promise.all([onRunAudit(), runWebRtc(report?.claude.ip)]);
    if (res && res.claude.ip) {
      void runWebRtc(res.claude.ip);
      const loc = [res.claude.country, res.claude.city]
        .filter(Boolean)
        .join(" · ");
      const entry: AuditHistoryEntry = {
        id: `${Date.now()}`,
        checkedAt: res.checkedAt,
        nodeName: activeNodeName || "-",
        ip: res.claude.ip,
        countryCode: res.claude.countryCode,
        location: loc || res.claude.countryCode || "-",
        trustScore: res.trustScore,
        trustLabel: res.trustLabel,
        ipTypeLabel: res.ipTypeLabel,
        dnsStatus: res.dnsLeak.status,
      };
      setHistory((prev) => {
        const next = [entry, ...prev].slice(0, 30);
        saveHistory(next);
        return next;
      });
    }
  }, [activeNodeName, onRunAudit, report?.claude.ip, runWebRtc]);

  // Run WebRTC check once on first open so fingerprint & WebRTC cards are immediately informative
  useEffect(() => {
    void runWebRtc(report?.claude.ip);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const scoreColor = (score: number) =>
    score >= 85
      ? "var(--ok)"
      : score >= 60
      ? "var(--warn)"
      : "var(--err)";

  const formatLoc = (card?: ExitIpCard) => {
    if (!card || !card.ok) return card?.note || "点击「开始全面体检」获取";
    return [card.country, card.region, card.city, card.isp]
      .filter((x, i, arr) => x && arr.indexOf(x) === i)
      .join(" · ");
  };

  const tzMatch =
    report?.timezone && fp.timezone
      ? report.timezone.toLowerCase() === fp.timezone.toLowerCase()
      : null;

  const copySummary = () => {
    if (!report) return;
    const lines = [
      `WeClash IP 纯净度与 AI 体检报告 (${report.checkedAt})`,
      `当前节点: ${activeNodeName}`,
      `国内直连出口: ${report.domestic.ip || "-"} (${formatLoc(report.domestic)})`,
      `Cloudflare 出口: ${report.cloudflare.ip || "-"} (${formatLoc(report.cloudflare)})`,
      `Claude AI 出口: ${report.claude.ip || "-"} (${formatLoc(report.claude)})`,
      `AI 信任评分: ${report.trustScore}/100 (${report.trustLabel})`,
      `IP 属性: ${report.ipTypeLabel} · ${report.asn} · ${report.isp}`,
      `安全风控: VPN=${report.security.vpn ? "是" : "否"} Proxy=${report.security.proxy ? "是" : "否"} Tor=${report.security.tor ? "是" : "否"} Crawler=${report.security.crawler ? "是" : "否"} Abuse=${report.security.abuser ? "是" : "否"}`,
      `DNS 出口: ${report.dnsLeak.dnsIp || "-"} (${report.dnsLeak.label} · ${report.dnsLeak.dnsGeo})`,
      `WebRTC: ${webrtc.label}`,
      `本地时区: ${fp.timezone} (${fp.utcOffset}) / IP 时区: ${report.timezone || "-"}`,
    ];
    onCopy(lines.join("\n"), "完整体检报告已复制到剪贴板");
  };

  return (
    <div className="space-y-4">
      {/* Page Hero Bar */}
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div className="min-w-0">
          <div className="flex items-center gap-2.5 flex-wrap">
            <div className="text-[22px] font-semibold tracking-tight leading-tight">
              IP 纯净度与 AI 体检
            </div>
            <span
              className="tag !py-0.5 text-[11px] inline-flex items-center gap-1.5"
              style={
                running
                  ? {
                      color: "var(--ok)",
                      borderColor: "color-mix(in srgb, var(--ok) 40%, transparent)",
                    }
                  : undefined
              }
            >
              <span
                className="w-1.5 h-1.5 rounded-full"
                style={{ background: running ? "var(--ok)" : "var(--mut)" }}
              />
              {running ? `当前节点：${activeNodeName}` : "内核未运行（将测直连）"}
            </span>
          </div>
          <div className="text-[12.5px] mut mt-1">
            三路出口对照 · AI 信任评分 · 6 项风控信号 · DNS/WebRTC 泄露检测 · 本地指纹一致性
            {report ? ` · 上次检测 ${report.checkedAt}` : ""}
          </div>
        </div>

        <div className="flex items-center gap-2 flex-wrap">
          {report && (
            <button type="button" className="btn text-xs" onClick={copySummary}>
              <Copy size={13} />
              复制报告
            </button>
          )}
          <button
            type="button"
            className="btn pri text-xs"
            disabled={loading}
            onClick={() => void handleFullRun()}
          >
            {loading ? (
              <Loader2 size={14} className="animate-spin" />
            ) : (
              <Radar size={14} />
            )}
            <span>{loading ? "全面体检中…" : report ? "重新全面体检" : "开始全面体检"}</span>
          </button>
        </div>
      </div>

      {loading && <div className="guard-shimmer-bar" />}

      {/* Row 1: 3-Channel Exit IP Cards */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-3.5">
        {(
          [
            {
              key: "domestic",
              title: "国内直连出口 IPv4",
              icon: <Globe size={13} style={{ color: "var(--ok)" }} />,
              accent: "var(--ok)",
              data: report?.domestic,
            },
            {
              key: "cloudflare",
              title: "CLOUDFLARE 出口 IP",
              icon: <Cloud size={13} style={{ color: "#f97316" }} />,
              accent: "#f97316",
              data: report?.cloudflare,
            },
            {
              key: "claude",
              title: "CLAUDE / AI 出口 IP",
              icon: <Sparkles size={13} style={{ color: "var(--acc)" }} />,
              accent: "var(--acc)",
              data: report?.claude,
            },
          ] as const
        ).map((item) => (
          <div
            key={item.key}
            className="card p-4 relative overflow-hidden flex flex-col justify-between gap-2"
          >
            <span
              className="absolute top-0 left-0 right-0 h-[2.5px]"
              style={{ background: item.accent, opacity: item.data?.ok ? 0.85 : 0.25 }}
            />
            <div className="flex items-center justify-between gap-2">
              <span className="text-[11px] font-semibold tracking-wider uppercase mut inline-flex items-center gap-1.5">
                {item.icon}
                {item.title}
              </span>
              {item.data?.ip && (
                <button
                  type="button"
                  onClick={() => onCopy(item.data!.ip, `已复制 IP：${item.data!.ip}`)}
                  className="mut hover:text-[var(--fg)] cursor-pointer transition-colors"
                  title="复制 IP"
                >
                  <Copy size={12} />
                </button>
              )}
            </div>

            <div className="flex items-center gap-2.5 min-w-0 my-0.5">
              <span className="text-[22px] leading-none flex-none">
                {item.data?.ok ? countryFlag(item.data.countryCode) : "🌐"}
              </span>
              <span className="font-mono font-bold text-[19px] tracking-tight truncate tabular-nums">
                {item.data?.ip || (loading ? "探测中…" : "—")}
              </span>
            </div>

            <div className="text-[11.5px] mut truncate" title={formatLoc(item.data)}>
              {formatLoc(item.data)}
            </div>
          </div>
        ))}
      </div>

      {/* Row 2: Trust Score | IP Attributes | Security Detection */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-3.5">
        {/* Card 2A: Trust Score Gauge */}
        <div className="card p-4 flex flex-col justify-between gap-3">
          <div className="text-[11px] font-semibold tracking-wider uppercase mut">
            AI 信任评分 (TRUST SCORE)
          </div>

          <div className="flex flex-col items-center text-center py-1">
            <div className="flex items-baseline gap-2">
              <span
                className="font-mono font-bold text-[38px] leading-none tabular-nums"
                style={{
                  color: report ? scoreColor(report.trustScore) : "var(--mut)",
                }}
              >
                {report ? report.trustScore : "—"}
              </span>
              {report && (
                <span
                  className="px-2.5 py-0.5 rounded-full text-xs font-semibold"
                  style={{
                    color: scoreColor(report.trustScore),
                    background: `color-mix(in srgb, ${scoreColor(report.trustScore)} 14%, transparent)`,
                  }}
                >
                  {report.trustLabel}
                </span>
              )}
            </div>
            <div className="text-[12px] mut mt-2 leading-relaxed">
              {report
                ? report.trustDesc
                : "点击右上角「开始全面体检」评估当前出口 IP 的 AI 适配度与信誉分"}
            </div>
          </div>

          {/* Spectrum Gauge */}
          <div>
            <div className="relative h-2.5 rounded-full overflow-visible" style={{
              background: "linear-gradient(90deg, #ef4444 0%, #f97316 32%, #eab308 58%, #22c55e 100%)",
            }}>
              {report && (
                <span
                  className="absolute top-1/2 -translate-y-1/2 -translate-x-1/2 w-3.5 h-5 rounded-full border-2 shadow-md transition-all duration-500"
                  style={{
                    left: `${Math.max(3, Math.min(97, report.trustScore))}%`,
                    background: "var(--card)",
                    borderColor: "var(--fg)",
                  }}
                />
              )}
            </div>
            <div className="flex justify-between text-[10.5px] mut mt-1.5 font-mono tabular-nums">
              <span>0 高危</span>
              <span>25</span>
              <span>50</span>
              <span>75</span>
              <span>100 可信</span>
            </div>
          </div>

          {/* AI Supported Regions */}
          <div className="pt-2.5 border-t bd flex items-center justify-between gap-2 flex-wrap">
            <span className="text-[11.5px] mut">AI 支持地区</span>
            <div className="flex items-center gap-1.5 flex-wrap">
              {(
                [
                  ["Claude", report?.claudeSupported],
                  ["ChatGPT", report?.openaiSupported],
                  ["Gemini", report?.geminiSupported],
                ] as const
              ).map(([label, ok]) => (
                <span
                  key={label}
                  className="text-[11px] px-2 py-0.5 rounded-md font-medium"
                  style={
                    ok === undefined
                      ? { background: "var(--card2)", color: "var(--mut)" }
                      : ok
                      ? {
                          background: "color-mix(in srgb, var(--ok) 14%, transparent)",
                          color: "var(--ok)",
                        }
                      : {
                          background: "color-mix(in srgb, var(--err) 14%, transparent)",
                          color: "var(--err)",
                        }
                  }
                >
                  {label} {ok === undefined ? "·" : ok ? "✓" : "✕"}
                </span>
              ))}
            </div>
          </div>
        </div>

        {/* Card 2B: IP Attributes */}
        <div className="card p-4 flex flex-col justify-between">
          <div className="text-[11px] font-semibold tracking-wider uppercase mut mb-3">
            出口 IP 属性
          </div>
          <div className="space-y-2.5 text-[12.5px] flex-1">
            <AttrRow
              label="国家 / 地区"
              value={
                report?.claude.country
                  ? `${countryFlag(report.claude.countryCode)} ${report.claude.country}`
                  : "—"
              }
            />
            <AttrRow label="城市" value={report?.claude.city || "—"} />
            <div className="flex items-center justify-between gap-2 py-1 border-b bd">
              <span className="mut">IP 属性</span>
              {report ? (
                <span
                  className="px-2 py-0.5 rounded-md text-[11.5px] font-medium"
                  style={{
                    color:
                      report.ipTypeTag === "residential" || report.ipTypeTag === "mobile"
                        ? "var(--ok)"
                        : report.ipTypeTag === "business"
                        ? "var(--acc)"
                        : report.ipTypeTag === "datacenter"
                        ? "var(--warn)"
                        : "var(--err)",
                    background:
                      report.ipTypeTag === "residential" || report.ipTypeTag === "mobile"
                        ? "color-mix(in srgb, var(--ok) 14%, transparent)"
                        : report.ipTypeTag === "business"
                        ? "color-mix(in srgb, var(--acc) 14%, transparent)"
                        : report.ipTypeTag === "datacenter"
                        ? "color-mix(in srgb, var(--warn) 14%, transparent)"
                        : "color-mix(in srgb, var(--err) 14%, transparent)",
                  }}
                >
                  {report.ipTypeLabel}
                </span>
              ) : (
                <span className="mut">—</span>
              )}
            </div>
            <AttrRow
              label="ASN"
              value={report?.asn || "—"}
              mono
            />
            <AttrRow label="运营商 (ISP)" value={report?.isp || "—"} />
            <AttrRow
              label="IP 归属时区"
              value={report?.timezone || "—"}
              mono
              last
            />
          </div>
        </div>

        {/* Card 2C: Security Signals */}
        <div className="card p-4 flex flex-col justify-between">
          <div className="flex items-center justify-between mb-3">
            <span className="text-[11px] font-semibold tracking-wider uppercase mut">
              出口 IP 安全风控检测
            </span>
            {report && (
              <span className="text-[11px] font-mono mut">
                风险值 {report.security.riskScore}
              </span>
            )}
          </div>
          <div className="space-y-2.5 text-[12.5px] flex-1">
            {(
              [
                ["VPN 标记", report?.security.vpn, "未检测到", "已检出"],
                ["代理 (Proxy)", report?.security.proxy, "未检测到", "已检出"],
                ["Tor 节点", report?.security.tor, "未检测到", "已检出"],
                ["机房 / IDC", report?.security.datacenter, "否", "是 (机房)"],
                ["机器人 (Crawler)", report?.security.crawler, "否", "已检出"],
                ["滥用黑名单记录", report?.security.abuser, "无记录", "有风险"],
              ] as const
            ).map(([label, flagged, okTxt, badTxt], idx, arr) => (
              <div
                key={label}
                className={`flex items-center justify-between gap-2 py-1 ${
                  idx < arr.length - 1 ? "border-b bd" : ""
                }`}
              >
                <span className="mut">{label}</span>
                {flagged === undefined ? (
                  <span className="mut">—</span>
                ) : (
                  <span
                    className="px-2 py-0.5 rounded-md text-[11.5px] font-medium"
                    style={
                      !flagged
                        ? {
                            background: "color-mix(in srgb, var(--ok) 14%, transparent)",
                            color: "var(--ok)",
                          }
                        : {
                            background: "color-mix(in srgb, var(--err) 14%, transparent)",
                            color: "var(--err)",
                          }
                    }
                  >
                    {flagged ? badTxt : okTxt}
                  </span>
                )}
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* Row 3: Service Availability | DNS Leak | WebRTC UDP Leak */}
      <div className="grid grid-cols-1 lg:grid-cols-3 gap-3.5">
        {/* Card 3A: AI & Core Services */}
        <div className="card p-4 flex flex-col justify-between gap-3">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold tracking-wider uppercase mut inline-flex items-center gap-1.5">
              <Activity size={13} />
              AI 与核心服务可用性
            </span>
            <button
              type="button"
              disabled={loading}
              onClick={() => void handleFullRun()}
              className="btn !py-0.5 !px-2 text-[11px]"
            >
              <RefreshCw size={11} className={loading ? "animate-spin" : ""} />
              刷新
            </button>
          </div>

          <div className="space-y-2 text-[12.5px]">
            {(
              report?.services || [
                { name: "claude.ai", host: "claude.ai", delayMs: null, status: "idle", note: "" },
                { name: "anthropic.com", host: "api.anthropic.com", delayMs: null, status: "idle", note: "" },
                { name: "chatgpt.com", host: "chatgpt.com", delayMs: null, status: "idle", note: "" },
                { name: "gemini.google.com", host: "gemini.google.com", delayMs: null, status: "idle", note: "" },
                { name: "github.com", host: "github.com", delayMs: null, status: "idle", note: "" },
              ]
            ).map((svc) => {
              const badge =
                svc.status === "fast"
                  ? { label: "极速", color: "var(--ok)" }
                  : svc.status === "good"
                  ? { label: "正常", color: "var(--ok)" }
                  : svc.status === "slow"
                  ? { label: "较慢", color: "var(--warn)" }
                  : svc.status === "restricted"
                  ? { label: "受限", color: "var(--err)" }
                  : svc.status === "timeout"
                  ? { label: "超时", color: "var(--err)" }
                  : { label: "未测", color: "var(--mut)" };
              return (
                <div
                  key={svc.name}
                  className="flex items-center justify-between gap-2 py-1 border-b bd last:border-0"
                >
                  <span className="font-mono text-[12px] truncate">{svc.name}</span>
                  <div className="flex items-center gap-2 flex-none">
                    <span
                      className="px-2 py-0.5 rounded-md text-[11px] font-medium"
                      style={{
                        color: badge.color,
                        background: `color-mix(in srgb, ${badge.color} 13%, transparent)`,
                      }}
                    >
                      {badge.label}
                    </span>
                    <span className="font-mono tabular-nums text-[11.5px] mut w-12 text-right">
                      {svc.delayMs !== null ? `${svc.delayMs}ms` : "—"}
                    </span>
                  </div>
                </div>
              );
            })}
          </div>

          {report && report.officialStatuses.length > 0 && (
            <div className="pt-2 border-t bd space-y-1.5">
              {report.officialStatuses.map((st) => (
                <div
                  key={st.name}
                  className="flex items-center justify-between text-[11.5px]"
                >
                  <span className="mut">{st.name}</span>
                  <span
                    className="px-2 py-0.5 rounded-md font-medium"
                    style={{
                      color: st.ok ? "var(--ok)" : "var(--warn)",
                      background: `color-mix(in srgb, ${
                        st.ok ? "var(--ok)" : "var(--warn)"
                      } 13%, transparent)`,
                    }}
                  >
                    {st.label}
                  </span>
                </div>
              ))}
            </div>
          )}
        </div>

        {/* Card 3B: DNS Leak Detection */}
        <div className="card p-4 flex flex-col justify-between gap-3">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold tracking-wider uppercase mut inline-flex items-center gap-1.5">
              <ShieldCheck size={13} />
              DNS 泄露检测
            </span>
            <button
              type="button"
              disabled={loading}
              onClick={() => void handleFullRun()}
              className="btn !py-0.5 !px-2 text-[11px]"
            >
              重新检测
            </button>
          </div>

          <div className="space-y-3 text-[12.5px] flex-1">
            <div className="flex items-center justify-between py-1 border-b bd">
              <span className="mut">泄露状态</span>
              {report ? (
                <span
                  className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-md text-xs font-medium"
                  style={{
                    color:
                      report.dnsLeak.status === "safe"
                        ? "var(--ok)"
                        : report.dnsLeak.status === "warn"
                        ? "var(--warn)"
                        : "var(--mut)",
                    background:
                      report.dnsLeak.status === "safe"
                        ? "color-mix(in srgb, var(--ok) 14%, transparent)"
                        : report.dnsLeak.status === "warn"
                        ? "color-mix(in srgb, var(--warn) 16%, transparent)"
                        : "var(--card2)",
                  }}
                >
                  {report.dnsLeak.status === "safe" ? (
                    <CheckCircle2 size={12} />
                  ) : (
                    <ShieldAlert size={12} />
                  )}
                  {report.dnsLeak.label}
                </span>
              ) : (
                <span className="mut">—</span>
              )}
            </div>

            <div className="flex items-center justify-between gap-2 py-1 border-b bd">
              <span className="mut">DNS 出口 IP</span>
              <span className="font-mono font-semibold text-[12.5px] truncate">
                {report?.dnsLeak.dnsIp
                  ? `${countryFlag(report.dnsLeak.dnsCountryCode)} ${report.dnsLeak.dnsIp}`
                  : "—"}
              </span>
            </div>

            <div className="flex items-center justify-between gap-2 py-1 border-b bd">
              <span className="mut">DNS 归属 / 运营商</span>
              <span className="truncate max-w-[190px] text-right">
                {report?.dnsLeak.dnsIsp || report?.dnsLeak.dnsGeo || "—"}
              </span>
            </div>

            <div className="text-[11.5px] mut leading-relaxed">
              {report?.dnsLeak.note ||
                "通过随机子域 EDNS 实测当前实际发起解析的上游 DNS 出口"}
            </div>
          </div>
        </div>

        {/* Card 3C: WebRTC UDP Leak Detection */}
        <div className="card p-4 flex flex-col justify-between gap-3">
          <div className="flex items-center justify-between">
            <span className="text-[11px] font-semibold tracking-wider uppercase mut inline-flex items-center gap-1.5">
              <Wifi size={13} />
              WEBRTC UDP 泄露检测
            </span>
            <button
              type="button"
              disabled={webrtc.checking}
              onClick={() => void runWebRtc(report?.claude.ip)}
              className="btn !py-0.5 !px-2 text-[11px]"
            >
              <RefreshCw size={11} className={webrtc.checking ? "animate-spin" : ""} />
              深度查询
            </button>
          </div>

          <div className="space-y-3 text-[12.5px] flex-1">
            <div className="flex items-center justify-between py-1 border-b bd">
              <span className="mut">检测状态</span>
              <span
                className="inline-flex items-center gap-1 px-2.5 py-0.5 rounded-md text-xs font-medium"
                style={{
                  color: webrtc.status === "leaked" ? "var(--err)" : "var(--ok)",
                  background: `color-mix(in srgb, ${
                    webrtc.status === "leaked" ? "var(--err)" : "var(--ok)"
                  } 14%, transparent)`,
                }}
              >
                {webrtc.checking ? (
                  <Loader2 size={12} className="animate-spin" />
                ) : webrtc.status === "leaked" ? (
                  <ShieldAlert size={12} />
                ) : (
                  <CheckCircle2 size={12} />
                )}
                {webrtc.checking ? "STUN 探测中…" : webrtc.label}
              </span>
            </div>

            <div className="flex items-center justify-between gap-2 py-1 border-b bd">
              <span className="mut">公网 UDP 候选</span>
              <span className="font-mono text-[12px] truncate max-w-[180px]">
                {webrtc.publicIps.length > 0 ? webrtc.publicIps.join(", ") : "无暴露"}
              </span>
            </div>

            <div className="flex items-center justify-between gap-2 py-1 border-b bd">
              <span className="mut">局域网候选</span>
              <span className="font-mono text-[12px] mut truncate max-w-[180px]">
                {webrtc.localIps.length > 0 ? webrtc.localIps.join(", ") : "已隐藏 (mDNS)"}
              </span>
            </div>

            <div className="text-[11.5px] mut leading-relaxed">{webrtc.note}</div>
          </div>
        </div>
      </div>

      {/* Row 4: Device & Browser Environment Fingerprint Consistency */}
      <div className="card p-4">
        <div className="flex items-center justify-between gap-2 mb-3">
          <span className="text-[11px] font-semibold tracking-wider uppercase mut inline-flex items-center gap-1.5">
            <Cpu size={13} />
            用户设备与环境指纹一致性
          </span>
          <span className="text-[11px] mut">100% 本地计算，不上传任何指纹数据</span>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-x-8 gap-y-2.5 text-[12.5px]">
          <div className="flex items-center justify-between gap-2 py-1.5 border-b bd">
            <span className="mut">系统时区</span>
            <div className="flex items-center gap-2 min-w-0">
              {tzMatch !== null && (
                <span
                  className="px-2 py-0.5 rounded-md text-[11px] font-medium flex-none"
                  style={{
                    color: tzMatch ? "var(--ok)" : "var(--warn)",
                    background: `color-mix(in srgb, ${
                      tzMatch ? "var(--ok)" : "var(--warn)"
                    } 14%, transparent)`,
                  }}
                >
                  {tzMatch ? "时区一致" : "与出口 IP 不同"}
                </span>
              )}
              <span className="font-mono truncate">
                {fp.timezone} ({fp.utcOffset})
              </span>
            </div>
          </div>

          <div className="flex items-center justify-between gap-2 py-1.5 border-b bd">
            <span className="mut">语言偏好</span>
            <span className="font-mono truncate max-w-[260px]">{fp.languages}</span>
          </div>

          <div className="flex items-center justify-between gap-2 py-1.5 border-b bd">
            <span className="mut">操作系统 / 引擎</span>
            <span className="font-mono truncate">{fp.osBrowser}</span>
          </div>

          <div className="flex items-center justify-between gap-2 py-1.5 border-b bd">
            <span className="mut">Cookie 状态</span>
            <span
              className="px-2 py-0.5 rounded-md text-[11px] font-medium"
              style={{
                color: fp.cookieEnabled ? "var(--ok)" : "var(--warn)",
                background: `color-mix(in srgb, ${
                  fp.cookieEnabled ? "var(--ok)" : "var(--warn)"
                } 14%, transparent)`,
              }}
            >
              {fp.cookieEnabled ? "已启用" : "已禁用"}
            </span>
          </div>

          <div className="flex items-center justify-between gap-2 py-1.5 border-b bd md:border-b-0">
            <span className="mut flex-none">WebGL 渲染器</span>
            <span className="font-mono text-[11.5px] truncate text-right" title={fp.webglRenderer}>
              {fp.webglRenderer}
            </span>
          </div>

          <div className="flex items-center justify-between gap-2 py-1.5">
            <span className="mut">Canvas / WebGL 指纹</span>
            <div className="flex items-center gap-2 font-mono text-[12px]">
              <span className="tag !py-0">{fp.canvasHash}</span>
              <span className="tag !py-0">{fp.webglHash}</span>
            </div>
          </div>
        </div>
      </div>

      {/* Row 5: Local Audit History for Multi-Node Comparison */}
      <div className="card p-4">
        <div className="flex items-center justify-between gap-2 mb-3">
          <div className="flex items-center gap-2 min-w-0">
            <History size={14} className="mut flex-none" />
            <span className="text-[12px] font-semibold">
              出口 IP 体检历史记录（支持多节点横向对比）
            </span>
            <span className="tag !py-0 text-[10.5px] mut">
              {history.length} 条 · 仅存本地
            </span>
          </div>
          {history.length > 0 && (
            <button
              type="button"
              className="btn !py-1 !px-2.5 text-[11.5px] mut"
              onClick={() => {
                setHistory([]);
                saveHistory([]);
              }}
            >
              <Trash2 size={12} />
              清除
            </button>
          )}
        </div>

        {history.length === 0 ? (
          <div className="text-xs mut py-4 text-center">
            暂无历史记录 — 切换不同代理节点后点击「开始全面体检」，即可在这里直观对比各节点 IP 纯净度与得分
          </div>
        ) : (
          <div className="overflow-x-auto scroll">
            <table className="w-full text-xs">
              <thead className="mut text-left">
                <tr className="border-b bd">
                  <th className="py-2 pr-3 font-normal">时间</th>
                  <th className="py-2 pr-3 font-normal">节点</th>
                  <th className="py-2 pr-3 font-normal">Claude 出口 IP</th>
                  <th className="py-2 pr-3 font-normal">地区</th>
                  <th className="py-2 pr-3 font-normal">信任分</th>
                  <th className="py-2 pr-3 font-normal">IP 属性</th>
                  <th className="py-2 font-normal">DNS</th>
                </tr>
              </thead>
              <tbody>
                {history.map((h) => (
                  <tr key={h.id} className="border-b bd last:border-0">
                    <td className="py-2 pr-3 font-mono mut whitespace-nowrap">
                      {h.checkedAt.slice(5)}
                    </td>
                    <td className="py-2 pr-3 font-medium max-w-[140px] truncate">
                      {h.nodeName}
                    </td>
                    <td className="py-2 pr-3 font-mono whitespace-nowrap">
                      {countryFlag(h.countryCode)} {h.ip}
                    </td>
                    <td className="py-2 pr-3 truncate max-w-[140px]">{h.location}</td>
                    <td className="py-2 pr-3 whitespace-nowrap">
                      <span
                        className="px-2 py-0.5 rounded-full font-mono font-semibold text-[11px]"
                        style={{
                          color: scoreColor(h.trustScore),
                          background: `color-mix(in srgb, ${scoreColor(h.trustScore)} 14%, transparent)`,
                        }}
                      >
                        {h.trustScore} · {h.trustLabel}
                      </span>
                    </td>
                    <td className="py-2 pr-3 mut whitespace-nowrap">{h.ipTypeLabel}</td>
                    <td className="py-2 whitespace-nowrap">
                      <span
                        className="text-[11px]"
                        style={{
                          color: h.dnsStatus === "safe" ? "var(--ok)" : "var(--warn)",
                        }}
                      >
                        {h.dnsStatus === "safe" ? "安全" : "注意"}
                      </span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}

function AttrRow({
  label,
  value,
  mono,
  last,
}: {
  label: string;
  value: string;
  mono?: boolean;
  last?: boolean;
}) {
  return (
    <div
      className={`flex items-center justify-between gap-2 py-1 ${
        last ? "" : "border-b bd"
      }`}
    >
      <span className="mut flex-none">{label}</span>
      <span
        className={`truncate text-right font-medium ${mono ? "font-mono text-[12px]" : ""}`}
        title={value}
      >
        {value}
      </span>
    </div>
  );
}
