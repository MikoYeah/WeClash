import { useCallback, useEffect, useRef, useState } from "react";

interface OverlayScrollbarProps {
  scrollRef: React.RefObject<HTMLElement | null>;
  watchKey?: string;
}

/**
 * Custom macOS-style floating overlay scrollbar for the main content viewport.
 * Avoids WKWebView's ::-webkit-scrollbar repaint bugs: completely invisible at rest,
 * smoothly fades in on scroll or right-edge hover, and supports drag-to-scroll.
 */
export function OverlayScrollbar({ scrollRef, watchKey }: OverlayScrollbarProps) {
  const [metrics, setMetrics] = useState({
    hasOverflow: false,
    top: 0,
    height: 40,
  });
  const [scrolling, setScrolling] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [dragging, setDragging] = useState(false);
  const hideTimer = useRef<number | null>(null);
  const dragState = useRef<{ startY: number; startScrollTop: number; ratio: number } | null>(null);

  const measure = useCallback(() => {
    const el = scrollRef.current;
    if (!el) return;
    const { scrollTop, scrollHeight, clientHeight } = el;
    const pad = 10;
    const trackH = Math.max(0, clientHeight - pad * 2);
    if (scrollHeight <= clientHeight + 2 || trackH <= 20) {
      setMetrics((prev) => (prev.hasOverflow ? { hasOverflow: false, top: 0, height: 40 } : prev));
      return;
    }
    const thumbH = Math.max(38, Math.min(trackH * 0.85, (clientHeight / scrollHeight) * trackH));
    const maxScroll = scrollHeight - clientHeight;
    const maxThumbTop = trackH - thumbH;
    const top = pad + (maxScroll > 0 ? (scrollTop / maxScroll) * maxThumbTop : 0);
    setMetrics({ hasOverflow: true, top, height: thumbH });
  }, [scrollRef]);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;

    measure();

    const onScroll = () => {
      measure();
      setScrolling(true);
      if (hideTimer.current) window.clearTimeout(hideTimer.current);
      hideTimer.current = window.setTimeout(() => setScrolling(false), 900);
    };

    el.addEventListener("scroll", onScroll, { passive: true });
    const ro = new ResizeObserver(() => measure());
    ro.observe(el);
    if (el.firstElementChild) ro.observe(el.firstElementChild);
    const mo = new MutationObserver(() => requestAnimationFrame(measure));
    mo.observe(el, { childList: true, subtree: true });

    return () => {
      el.removeEventListener("scroll", onScroll);
      ro.disconnect();
      mo.disconnect();
      if (hideTimer.current) window.clearTimeout(hideTimer.current);
    };
  }, [measure, scrollRef, watchKey]);

  const onThumbMouseDown = (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    const el = scrollRef.current;
    if (!el) return;
    const pad = 10;
    const trackH = Math.max(1, el.clientHeight - pad * 2);
    const maxThumbTop = Math.max(1, trackH - metrics.height);
    const maxScroll = Math.max(1, el.scrollHeight - el.clientHeight);
    dragState.current = {
      startY: e.clientY,
      startScrollTop: el.scrollTop,
      ratio: maxScroll / maxThumbTop,
    };
    setDragging(true);

    const onMove = (ev: MouseEvent) => {
      if (!dragState.current || !scrollRef.current) return;
      const dy = ev.clientY - dragState.current.startY;
      scrollRef.current.scrollTop = dragState.current.startScrollTop + dy * dragState.current.ratio;
    };
    const onUp = () => {
      dragState.current = null;
      setDragging(false);
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const onTrackClick = (e: React.MouseEvent<HTMLDivElement>) => {
    if (e.target !== e.currentTarget) return;
    const el = scrollRef.current;
    if (!el) return;
    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height));
    el.scrollTo({
      top: ratio * (el.scrollHeight - el.clientHeight),
      behavior: "smooth",
    });
  };

  if (!metrics.hasOverflow) return null;

  const visible = scrolling || hovered || dragging;
  const active = hovered || dragging;

  return (
    <div
      className="overlay-scroll-rail"
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      onMouseDown={onTrackClick}
      aria-hidden="true"
    >
      <div
        className={`overlay-scroll-thumb ${visible ? "is-visible" : ""} ${
          active ? "is-active" : ""
        }`}
        style={{
          transform: `translate3d(0, ${metrics.top}px, 0)`,
          height: `${metrics.height}px`,
        }}
        onMouseDown={onThumbMouseDown}
      />
    </div>
  );
}
