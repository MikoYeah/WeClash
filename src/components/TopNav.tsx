import { useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  Activity,
  Globe,
  Layers,
  LayoutDashboard,
  Settings,
  ShieldCheck,
  Signpost,
  TerminalSquare,
} from "lucide-react";
import type { AppLanguage, PageKey } from "../types";
import { createT, type I18nKey } from "../i18n";
import { delayColor, delayText, formatBytes } from "../utils";

export const NAV_ITEMS: {
  key: PageKey;
  i18nKey: I18nKey;
  Icon: typeof LayoutDashboard;
}[] = [
  { key: "dash", i18nKey: "navDash", Icon: LayoutDashboard },
  { key: "proxy", i18nKey: "navProxy", Icon: Globe },
  { key: "profile", i18nKey: "navProfile", Icon: Layers },
  { key: "conn", i18nKey: "navConn", Icon: Activity },
  { key: "rules", i18nKey: "navRules", Icon: Signpost },
  { key: "ipcheck", i18nKey: "navIpCheck", Icon: ShieldCheck },
  { key: "logs", i18nKey: "navLogs", Icon: TerminalSquare },
  { key: "settings", i18nKey: "navSettings", Icon: Settings },
];

export function visibleNavItems(showIpCheckTab: boolean) {
  return NAV_ITEMS.filter((item) => showIpCheckTab || item.key !== "ipcheck").map(
    (item, idx) => ({ ...item, shortcut: `⌘${idx + 1}` })
  );
}

interface TopStripProps {
  lang: AppLanguage;
  onNavigate: (p: PageKey) => void;
  running: boolean;
  tunActive: boolean;
  activeNodeName: string;
  activeNodeDelay?: number;
  downloadSpeed: number;
  isMacDesktop: boolean;
}

/** Whisper-thin transparent top drag strip with only the live status pill on the right. */
export function TopStrip({
  lang,
  onNavigate,
  running,
  tunActive,
  activeNodeName,
  activeNodeDelay,
  downloadSpeed,
  isMacDesktop,
}: TopStripProps) {
  const t = createT(lang);
  return (
    <header
      className={`topstrip ${isMacDesktop ? "macos-inset" : ""}`}
      data-tauri-drag-region
    >
      <div className="flex-1 h-full" data-tauri-drag-region />
      <div
        className="status-cap"
        onClick={() => onNavigate("proxy")}
        title={t("activeProxy")}
      >
        {running ? (
          <>
            <span
              className="w-2 h-2 rounded-full flex-none ring-live"
              style={{ background: "var(--ok)" }}
            />
            {tunActive && (
              <span
                className="tag !py-0 !px-1.5 flex-none"
                style={{
                  color: "var(--ok)",
                  borderColor: "color-mix(in srgb, var(--ok) 45%, transparent)",
                }}
              >
                TUN
              </span>
            )}
            <span className="cap-node truncate max-w-[180px] font-medium text-[12.5px]">
              {activeNodeName}
            </span>
            {activeNodeDelay !== undefined && activeNodeDelay > 0 && (
              <span
                className="font-mono tabular-nums text-[11.5px] flex-none"
                style={{ color: delayColor(activeNodeDelay) }}
              >
                {delayText(activeNodeDelay)}
              </span>
            )}
            <span className="font-mono tabular-nums text-[11.5px] mut flex-none min-w-[68px] text-right">
              ↓ {formatBytes(downloadSpeed)}/s
            </span>
          </>
        ) : (
          <>
            <span
              className="w-2 h-2 rounded-full flex-none"
              style={{ background: "var(--mut)" }}
            />
            <span className="mut text-[12.5px]">{t("disconnected")}</span>
          </>
        )}
      </div>
    </header>
  );
}

/** Floating vertical glass dock centered on the left side (VisionOS / macOS style). */
export function SideDock({
  page,
  lang,
  connectionsCount,
  showIpCheckTab,
  hasUpdate,
  onNavigate,
}: {
  page: PageKey;
  lang: AppLanguage;
  connectionsCount: number;
  showIpCheckTab: boolean;
  hasUpdate?: boolean;
  onNavigate: (p: PageKey) => void;
}) {
  const t = createT(lang);
  const navItems = visibleNavItems(showIpCheckTab);
  const railRef = useRef<HTMLDivElement>(null);
  const itemRefs = useRef<Record<string, HTMLButtonElement | null>>({});
  const pageRef = useRef<PageKey>(page);
  pageRef.current = page;
  const [pill, setPill] = useState({ top: 0, height: 0, ready: false, animate: false });

  const updatePill = (targetPage: PageKey, animate = false) => {
    const el = itemRefs.current[targetPage];
    if (!el) return;
    setPill((prev) => ({
      top: el.offsetTop,
      height: el.offsetHeight,
      ready: true,
      animate: prev.ready && animate,
    }));
  };

  useLayoutEffect(() => updatePill(page, true), [page, lang, showIpCheckTab]);

  useEffect(() => {
    const rail = railRef.current;
    if (!rail) return;
    let first = true;
    const onResize = () => {
      if (first) {
        first = false;
        return;
      }
      updatePill(pageRef.current, false);
    };
    const ro = new ResizeObserver(onResize);
    ro.observe(rail);
    window.addEventListener("resize", onResize);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", onResize);
    };
  }, []);

  return (
    <aside className="dock-aside">
      <nav className="dock-rail" ref={railRef}>
        {pill.ready && (
          <span
            className="dock-pill grad"
            style={{
              transform: `translate3d(0, ${pill.top}px, 0)`,
              height: pill.height,
              transition: pill.animate ? undefined : "none",
            }}
          />
        )}
        {navItems.map(({ key, i18nKey, shortcut, Icon }) => {
          const active = page === key;
          const label = t(i18nKey);
          return (
            <button
              key={key}
              type="button"
              ref={(el) => {
                itemRefs.current[key] = el;
              }}
              className={`dock-item group ${active ? "on" : ""}`}
              onClick={() => onNavigate(key)}
            >
              <Icon
                key={active ? `${key}-on` : key}
                size={18}
                strokeWidth={active ? 2.15 : 1.8}
                className={
                  active
                    ? "dock-icon-active"
                    : "transition-transform duration-200 group-hover:scale-110"
                }
              />
              {key === "conn" && connectionsCount > 0 && (
                <span className="dock-badge font-mono tabular-nums">
                  {connectionsCount > 99 ? "99" : connectionsCount}
                </span>
              )}
              {key === "settings" && hasUpdate && (
                <span
                  className="absolute top-1.5 right-1.5 w-2 h-2 rounded-full"
                  style={{ background: "var(--err)", boxShadow: "0 0 0 2px var(--bg)" }}
                />
              )}
              <span className="dock-tip">
                <span>{label}</span>
                <span className="opacity-55 font-mono text-[10.5px]">{shortcut}</span>
              </span>
            </button>
          );
        })}
      </nav>
    </aside>
  );
}

/** Optional classic top capsule navigation bar (when user selects "Top Bar" layout in Settings). */
export function TopCapsuleBar({
  page,
  lang,
  connectionsCount,
  showIpCheckTab,
  hasUpdate,
  onNavigate,
  running,
  tunActive,
  activeNodeName,
  activeNodeDelay,
  downloadSpeed,
  isMacDesktop,
}: TopStripProps & {
  page: PageKey;
  connectionsCount: number;
  showIpCheckTab: boolean;
  hasUpdate?: boolean;
}) {
  const t = createT(lang);
  const navItems = visibleNavItems(showIpCheckTab);
  const navRef = useRef<HTMLDivElement>(null);
  const itemRefs = useRef<Record<string, HTMLDivElement | null>>({});
  const pageRef = useRef<PageKey>(page);
  pageRef.current = page;
  const [pill, setPill] = useState({ left: 0, width: 0, ready: false, animate: false });

  const updatePill = (targetPage: PageKey, animate = false) => {
    const el = itemRefs.current[targetPage];
    if (!el) return;
    setPill((prev) => ({
      left: el.offsetLeft,
      width: el.offsetWidth,
      ready: true,
      animate: prev.ready && animate,
    }));
  };

  useLayoutEffect(() => updatePill(page, true), [page, connectionsCount, lang, showIpCheckTab]);

  useEffect(() => {
    const nav = navRef.current;
    if (!nav) return;
    let first = true;
    const onResize = () => {
      if (first) {
        first = false;
        return;
      }
      updatePill(pageRef.current, false);
    };
    const ro = new ResizeObserver(onResize);
    ro.observe(nav);
    window.addEventListener("resize", onResize);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", onResize);
    };
  }, []);

  return (
    <header
      className={`topbar ${isMacDesktop ? "macos-inset" : ""}`}
      data-tauri-drag-region
    >
      <div className="topnav-wrap min-w-0 flex-initial">
        <nav className="capnav" ref={navRef}>
          {pill.ready && (
            <span
              className="pill grad"
              style={{
                transform: `translate3d(${pill.left}px, 0, 0)`,
                width: pill.width,
                transition: pill.animate ? undefined : "none",
              }}
            />
          )}
          {navItems.map(({ key, i18nKey, Icon }) => {
            const active = page === key;
            const label = t(i18nKey);
            return (
              <div
                key={key}
                ref={(el) => {
                  itemRefs.current[key] = el;
                }}
                className={`it ${active ? "on" : ""}`}
                onClick={() => onNavigate(key)}
                title={label}
              >
                <Icon size={15} strokeWidth={1.85} />
                <span className="lbl-wide">{label}</span>
                {key === "conn" && connectionsCount > 0 && (
                  <span className="lbl-wide text-[10.5px] opacity-75 font-mono tabular-nums">
                    {connectionsCount > 99 ? "99+" : connectionsCount}
                  </span>
                )}
                {key === "settings" && hasUpdate && (
                  <span
                    className="w-1.5 h-1.5 rounded-full flex-none"
                    style={{ background: "var(--err)" }}
                  />
                )}
              </div>
            );
          })}
        </nav>
      </div>
      <div className="flex-1 h-full min-w-[12px]" data-tauri-drag-region />
      <div
        className="status-cap"
        onClick={() => onNavigate("proxy")}
        title={t("activeProxy")}
      >
        {running ? (
          <>
            <span
              className="w-2 h-2 rounded-full flex-none ring-live"
              style={{ background: "var(--ok)" }}
            />
            {tunActive && (
              <span
                className="tag !py-0 !px-1.5 flex-none"
                style={{
                  color: "var(--ok)",
                  borderColor: "color-mix(in srgb, var(--ok) 45%, transparent)",
                }}
              >
                TUN
              </span>
            )}
            <span className="cap-node truncate max-w-[180px] font-medium text-[12.5px]">
              {activeNodeName}
            </span>
            {activeNodeDelay !== undefined && activeNodeDelay > 0 && (
              <span
                className="font-mono tabular-nums text-[11.5px] flex-none"
                style={{ color: delayColor(activeNodeDelay) }}
              >
                {delayText(activeNodeDelay)}
              </span>
            )}
            <span className="font-mono tabular-nums text-[11.5px] mut flex-none min-w-[68px] text-right">
              ↓ {formatBytes(downloadSpeed)}/s
            </span>
          </>
        ) : (
          <>
            <span
              className="w-2 h-2 rounded-full flex-none"
              style={{ background: "var(--mut)" }}
            />
            <span className="mut text-[12.5px]">{t("disconnected")}</span>
          </>
        )}
      </div>
    </header>
  );
}

export function BottomNav({
  page,
  lang,
  showIpCheckTab,
  onNavigate,
}: {
  page: PageKey;
  lang: AppLanguage;
  showIpCheckTab: boolean;
  onNavigate: (p: PageKey) => void;
}) {
  const t = createT(lang);
  const navItems = visibleNavItems(showIpCheckTab);
  return (
    <nav className="botnav">
      {navItems.map(({ key, i18nKey, Icon }) => {
        const active = page === key;
        return (
          <div
            key={key}
            className={`it ${active ? "on" : ""}`}
            onClick={() => onNavigate(key)}
          >
            <Icon size={20} strokeWidth={active ? 2 : 1.75} />
            <span>{t(i18nKey)}</span>
          </div>
        );
      })}
    </nav>
  );
}
