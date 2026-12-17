import { useState } from "react";
import { Download, Pause, Play, Search, Trash2 } from "lucide-react";
import { createT } from "../i18n";
import type { AppLanguage, LogEntry, LogLevel } from "../types";

const LEVEL_COLORS: Record<Exclude<LogLevel, "all">, string> = {
  info: "var(--acc)",
  warn: "var(--warn)",
  error: "var(--err)",
  debug: "var(--mut)",
};

export function Logs({
  lang,
  logs,
  onClear,
  onExport,
}: {
  lang: AppLanguage;
  logs: LogEntry[];
  onClear: () => void;
  onExport: () => void;
}) {
  const t = createT(lang);
  const [level, setLevel] = useState<LogLevel>("all");
  const [query, setQuery] = useState("");
  const [paused, setPaused] = useState(false);
  const [snapshot, setSnapshot] = useState<LogEntry[]>([]);

  const source = paused ? snapshot : logs;
  const q = query.trim().toLowerCase();
  const list = source
    .filter(
      (l) =>
        (level === "all" || l.level === level) &&
        (!q || l.message.toLowerCase().includes(q))
    )
    .slice(-150)
    .reverse();

  const togglePause = () => {
    if (!paused) setSnapshot(logs);
    setPaused((v) => !v);
  };

  return (
    <div>
      <div className="flex flex-wrap items-end justify-between gap-3 mb-4">
        <div>
          <div className="text-[22px] font-semibold tracking-tight leading-tight">{t("logsTitle")}</div>
          <div className="text-[12.5px] mut mt-1">
            {paused ? (
              <span>{t("paused")}</span>
            ) : (
              <>
                <span className="animate-pulse">●</span> {t("live")}
              </>
            )}
          </div>
        </div>
        <div className="flex gap-2">
          <button className="btn" onClick={togglePause}>
            {paused ? <Play size={14} /> : <Pause size={14} />}
            {paused ? t("resume") : t("pause")}
          </button>
          <button className="btn" onClick={onClear}>
            <Trash2 size={14} />
            {t("clear")}
          </button>
          <button className="btn" onClick={onExport}>
            <Download size={14} />
            {t("exportLogs")}
          </button>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-2 mb-3">
        <div className="overflow-x-auto noscroll">
          <div className="seg">
            {(["all", "info", "warn", "error", "debug"] as LogLevel[]).map(
              (k) => (
                <button
                  key={k}
                  className={level === k ? "on" : ""}
                  onClick={() => setLevel(k)}
                >
                  {k.toUpperCase()}
                </button>
              )
            )}
          </div>
        </div>
        <label className="inp flex items-center gap-1.5 flex-1 min-w-[180px]">
          <Search size={14} className="mut flex-none" />
          <input
            className="bg-transparent outline-none w-full text-xs"
            placeholder={t("filterLogs")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </label>
      </div>

      <div className="card p-3 font-mono text-[11.5px] space-y-1 break-all select-text">
        {list.length === 0 ? (
          <div className="mut">{t("noLogs")}</div>
        ) : (
          list.map((l) => (
            <div key={l.id}>
              <span className="mut tabular-nums">{l.time}</span>{" "}
              <span style={{ color: LEVEL_COLORS[l.level] }}>
                [{l.level.toUpperCase()}]
              </span>{" "}
              {l.message}
            </div>
          ))
        )}
      </div>
    </div>
  );
}
