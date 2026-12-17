import { useEffect, useRef } from "react";
import type { BgEffect } from "../types";

interface AmbientBgProps {
  effect: BgEffect;
  isLight: boolean;
}

export function AmbientBg({ effect, isLight }: AmbientBgProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    if (effect !== "snow" && effect !== "stars") return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let raf = 0;
    let w = (canvas.width = window.innerWidth);
    let h = (canvas.height = window.innerHeight);

    const onResize = () => {
      w = canvas.width = window.innerWidth;
      h = canvas.height = window.innerHeight;
    };
    window.addEventListener("resize", onResize);

    const count = effect === "snow" ? 58 : 70;
    const particles = Array.from({ length: count }, () => ({
      x: Math.random() * w,
      y: Math.random() * h,
      r: effect === "snow" ? 1.1 + Math.random() * 2.4 : 0.8 + Math.random() * 1.6,
      vy: effect === "snow" ? 0.35 + Math.random() * 0.85 : -(0.08 + Math.random() * 0.22),
      vx: effect === "snow" ? (Math.random() - 0.5) * 0.35 : (Math.random() - 0.5) * 0.12,
      phase: Math.random() * Math.PI * 2,
      alpha: effect === "snow" ? 0.22 + Math.random() * 0.45 : 0.18 + Math.random() * 0.55,
    }));

    const draw = (t: number) => {
      if (!document.hidden) {
        ctx.clearRect(0, 0, w, h);
        for (const p of particles) {
          if (effect === "snow") {
            p.y += p.vy;
            p.x += p.vx + Math.sin(t * 0.0008 + p.phase) * 0.28;
            if (p.y > h + 8) {
              p.y = -8;
              p.x = Math.random() * w;
            }
            if (p.x > w + 8) p.x = -8;
            if (p.x < -8) p.x = w + 8;

            ctx.beginPath();
            ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
            ctx.fillStyle = isLight
              ? `rgba(110, 139, 255, ${(p.alpha * 0.6).toFixed(3)})`
              : `rgba(235, 244, 255, ${p.alpha.toFixed(3)})`;
            ctx.fill();
          } else {
            // Stars / stardust
            p.y += p.vy;
            p.x += p.vx;
            if (p.y < -6) {
              p.y = h + 6;
              p.x = Math.random() * w;
            }
            const twinkle = 0.45 + 0.55 * Math.sin(t * 0.002 + p.phase);
            ctx.beginPath();
            ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
            ctx.fillStyle = isLight
              ? `rgba(99, 102, 241, ${(p.alpha * twinkle * 0.55).toFixed(3)})`
              : `rgba(215, 226, 255, ${(p.alpha * twinkle).toFixed(3)})`;
            ctx.fill();
          }
        }
      }
      raf = requestAnimationFrame(draw);
    };

    raf = requestAnimationFrame(draw);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("resize", onResize);
    };
  }, [effect, isLight]);

  if (effect === "none") return null;

  if (effect === "aurora") {
    return (
      <div className="ambient-layer" aria-hidden="true">
        <div className="aurora-orb aurora-orb-1" />
        <div className="aurora-orb aurora-orb-2" />
      </div>
    );
  }

  return (
    <div className="ambient-layer" aria-hidden="true">
      <div className="ambient-tint" />
      <canvas ref={canvasRef} className="w-full h-full block" />
    </div>
  );
}
