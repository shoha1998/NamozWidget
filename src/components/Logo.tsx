// Brand mark: gold crescent with an emerald four-point star (same as the app icon).
export function Logo({ size = 22 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 1024 1024" aria-hidden="true">
      <defs>
        <linearGradient id="lg-gold" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#f6e2a6" />
          <stop offset="0.5" stopColor="#d9b45a" />
          <stop offset="1" stopColor="#a87f2c" />
        </linearGradient>
        <mask id="lg-cres">
          <rect width="1024" height="1024" fill="black" />
          <circle cx="470" cy="540" r="330" fill="white" />
          <circle cx="600" cy="450" r="282" fill="black" />
        </mask>
      </defs>
      <rect width="1024" height="1024" fill="url(#lg-gold)" mask="url(#lg-cres)" />
      <path d="M720 250 L748 334 L832 362 L748 390 L720 474 L692 390 L608 362 L692 334 Z" fill="#34d399" />
    </svg>
  );
}
