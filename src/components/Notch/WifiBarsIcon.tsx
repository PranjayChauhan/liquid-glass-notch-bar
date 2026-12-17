import { cn } from "../../lib/cn";

export interface WifiBarsIconProps {
  /** Strictly up to 3 signal bars (0..3) */
  bars: 0 | 1 | 2 | 3;
  connected: boolean;
  className?: string;
}

/**
 * Crisp custom SVG Wi-Fi glyph with strictly 3 concentric signal bars.
 * Missing bars render with subtle muted opacity; disconnected renders a clean slash.
 */
export function WifiBarsIcon({
  bars,
  connected,
  className,
}: WifiBarsIconProps) {
  const activeBars = connected ? Math.max(0, Math.min(3, bars)) : 0;

  return (
    <svg
      viewBox="0 0 18 14"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={cn("h-[13px] w-[16px] shrink-0", className)}
      aria-label={
        connected ? `Wi-Fi connected, ${activeBars} of 3 bars` : "Wi-Fi disconnected"
      }
      role="img"
    >
      {/* Bar 3 (Outer arc) */}
      <path
        d="M1.8 4.9C5.9 1.3 12.1 1.3 16.2 4.9"
        stroke="currentColor"
        strokeWidth="1.65"
        strokeLinecap="round"
        opacity={activeBars >= 3 ? 0.96 : 0.22}
      />
      {/* Bar 2 (Middle arc) */}
      <path
        d="M4.5 7.9C7.1 5.6 10.9 5.6 13.5 7.9"
        stroke="currentColor"
        strokeWidth="1.65"
        strokeLinecap="round"
        opacity={activeBars >= 2 ? 0.96 : 0.22}
      />
      {/* Bar 1 (Innermost signal dot / bar) */}
      <path
        d="M7.3 10.9C8.25 10.05 9.75 10.05 10.7 10.9"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="round"
        opacity={activeBars >= 1 ? 0.96 : 0.22}
      />
      <circle
        cx="9"
        cy="12.2"
        r="0.9"
        fill="currentColor"
        opacity={activeBars >= 1 ? 0.96 : 0.22}
      />

      {/* Disconnected diagonal slash */}
      {!connected && (
        <path
          d="M2.6 12.4L15.4 1.6"
          stroke="currentColor"
          strokeWidth="1.5"
          strokeLinecap="round"
          opacity={0.78}
        />
      )}
    </svg>
  );
}

export default WifiBarsIcon;
