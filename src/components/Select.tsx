import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown } from "lucide-react";

export interface SelectOption {
  value: string;
  label: string;
  meta?: string;
  metaColor?: string;
}

interface SelectProps {
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
  className?: string;
  compact?: boolean;
  placeholder?: string;
}

export function Select({
  value,
  options,
  onChange,
  className = "",
  compact = false,
  placeholder = "请选择",
}: SelectProps) {
  const [open, setOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({
    top: 0,
    left: 0,
    width: 180,
    openUp: false,
  });

  const current = options.find((o) => o.value === value);

  const updatePos = () => {
    const el = triggerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const estHeight = Math.min(290, options.length * 38 + 14);
    const spaceBelow = window.innerHeight - rect.bottom;
    const openUp = spaceBelow < estHeight + 12 && rect.top > estHeight + 12;
    const width = Math.max(rect.width, 196);
    const left = Math.min(rect.left, window.innerWidth - width - 10);
    setPos({
      top: openUp ? rect.top - 6 : rect.bottom + 6,
      left: Math.max(10, left),
      width,
      openUp,
    });
  };

  useLayoutEffect(() => {
    if (open) updatePos();
  }, [open, options.length]);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      const t = e.target as Node;
      if (
        triggerRef.current?.contains(t) ||
        menuRef.current?.contains(t)
      ) {
        return;
      }
      setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    const onScroll = (e: Event) => {
      if (menuRef.current?.contains(e.target as Node)) return;
      setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    window.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", onScroll);
    return () => {
      document.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("resize", onScroll);
    };
  }, [open]);

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        onClick={() => setOpen((v) => !v)}
        className={`inp flex items-center justify-between gap-2 text-left cursor-pointer transition-colors hover:border-[var(--bd-strong)] ${
          compact ? "!py-1.5 !px-2.5 text-[12.5px]" : "!py-2 !px-3 text-[13.5px]"
        } ${open ? "!border-[var(--acc)]" : ""} ${className}`}
      >
        <span className="truncate font-medium">
          {current ? current.label : value || placeholder}
        </span>
        <ChevronDown
          size={compact ? 14 : 15}
          className={`mut flex-none transition-transform duration-200 ${
            open ? "rotate-180" : ""
          }`}
        />
      </button>

      {open &&
        createPortal(
          <div
            ref={menuRef}
            className="fixed z-[100] rounded-xl p-1.5 overflow-auto scroll menu-pop"
            style={{
              top: pos.top,
              left: pos.left,
              width: pos.width,
              maxHeight: 290,
              transform: pos.openUp ? "translateY(-100%)" : undefined,
              background: "var(--menu)",
              border: "1px solid var(--bd-strong)",
              boxShadow: "0 16px 40px rgba(0, 0, 0, 0.42)",
              backdropFilter: "blur(28px)",
              WebkitBackdropFilter: "blur(28px)",
              color: "var(--fg)",
            }}
          >
            {options.map((opt) => {
              const selected = opt.value === value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => {
                    onChange(opt.value);
                    setOpen(false);
                  }}
                  className="w-full flex items-center justify-between gap-2.5 px-2.5 py-2 rounded-lg text-left text-[13px] cursor-pointer transition-colors"
                  style={{
                    background: selected
                      ? "color-mix(in srgb, var(--acc) 18%, transparent)"
                      : "transparent",
                    color: "var(--fg)",
                  }}
                  onMouseEnter={(e) => {
                    if (!selected) {
                      e.currentTarget.style.background =
                        "color-mix(in srgb, var(--fg) 7%, transparent)";
                    }
                  }}
                  onMouseLeave={(e) => {
                    if (!selected) {
                      e.currentTarget.style.background = "transparent";
                    }
                  }}
                >
                  <span className="truncate flex items-center gap-2 min-w-0">
                    <span className="w-4 flex-none flex items-center justify-center">
                      {selected && (
                        <Check
                          size={14}
                          strokeWidth={2.4}
                          style={{ color: "var(--acc)" }}
                        />
                      )}
                    </span>
                    <span className={`truncate ${selected ? "font-medium" : ""}`}>
                      {opt.label}
                    </span>
                  </span>
                  {opt.meta && (
                    <span
                      className="font-mono tabular-nums text-[12px] flex-none"
                      style={{ color: opt.metaColor || "var(--mut)" }}
                    >
                      {opt.meta}
                    </span>
                  )}
                </button>
              );
            })}
          </div>,
          document.body
        )}
    </>
  );
}
