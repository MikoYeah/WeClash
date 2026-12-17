export function WeClashLogo({ size = 36 }: { size?: number }) {
  const uid = `weclash-${size}`;
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 128 128"
      className="flex-none"
      style={{ filter: "drop-shadow(0 6px 16px rgba(91,124,255,.32))" }}
    >
      <defs>
        <linearGradient id={`${uid}-bg`} x1="16" y1="8" x2="112" y2="120" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#1b1f3b" />
          <stop offset="50%" stopColor="#121426" />
          <stop offset="100%" stopColor="#0b0d18" />
        </linearGradient>
        <radialGradient id={`${uid}-tl`} cx="28%" cy="22%" r="60%">
          <stop offset="0%" stopColor="#56ccf2" stopOpacity="0.34" />
          <stop offset="55%" stopColor="#6e8bff" stopOpacity="0.10" />
          <stop offset="100%" stopColor="#6e8bff" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={`${uid}-br`} cx="80%" cy="82%" r="58%">
          <stop offset="0%" stopColor="#a855f7" stopOpacity="0.32" />
          <stop offset="55%" stopColor="#7c3aed" stopOpacity="0.08" />
          <stop offset="100%" stopColor="#7c3aed" stopOpacity="0" />
        </radialGradient>
        <linearGradient id={`${uid}-rim`} x1="64" y1="2" x2="64" y2="126" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#ffffff" stopOpacity="0.28" />
          <stop offset="35%" stopColor="#ffffff" stopOpacity="0.06" />
          <stop offset="100%" stopColor="#ffffff" stopOpacity="0.02" />
        </linearGradient>
        <linearGradient id={`${uid}-wl`} x1="64" y1="22" x2="32" y2="98" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#e0f7ff" />
          <stop offset="38%" stopColor="#60d5ff" />
          <stop offset="100%" stopColor="#5b7cff" />
        </linearGradient>
        <linearGradient id={`${uid}-wr`} x1="64" y1="22" x2="98" y2="98" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#ffffff" />
          <stop offset="32%" stopColor="#a5b4fc" />
          <stop offset="100%" stopColor="#a855f7" />
        </linearGradient>
        <linearGradient id={`${uid}-core`} x1="64" y1="68" x2="64" y2="98" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#ffffff" />
          <stop offset="55%" stopColor="#7dd3fc" />
          <stop offset="100%" stopColor="#818cf8" />
        </linearGradient>
      </defs>
      <rect x="4" y="4" width="120" height="120" rx="28" fill={`url(#${uid}-bg)`} />
      <rect x="4" y="4" width="120" height="120" rx="28" fill={`url(#${uid}-tl)`} />
      <rect x="4" y="4" width="120" height="120" rx="28" fill={`url(#${uid}-br)`} />
      <circle cx="64" cy="64" r="44" fill="none" stroke="#ffffff" strokeOpacity="0.06" strokeWidth="1.2" />
      <rect x="4.75" y="4.75" width="118.5" height="118.5" rx="27.25" fill="none" stroke={`url(#${uid}-rim)`} strokeWidth="1.5" />
      <path d="M64 23 L29 96 C28.2 97.6 29.4 99 31.1 99 L46.2 99 C47.6 99 48.8 98.2 49.4 96.9 L64 63 Z" fill={`url(#${uid}-wl)`} />
      <path d="M64 23 L99 96 C99.8 97.6 98.6 99 96.9 99 L81.8 99 C80.4 99 79.2 98.2 78.6 96.9 L64 63 Z" fill={`url(#${uid}-wr)`} />
      <path d="M64 23 L64 63" stroke="#ffffff" strokeOpacity="0.45" strokeWidth="1" />
      <path d="M64 71 L74.5 85.5 L64 98 L53.5 85.5 Z" fill={`url(#${uid}-core)`} />
    </svg>
  );
}
