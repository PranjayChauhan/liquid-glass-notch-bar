import { cn } from "../../lib/cn";

export interface BatteryIconProps {
  percent: number;
  charging: boolean;
  className?: string;
}

/**
 * Clean Apple-style rounded horizontal battery silhouette.
 * Strictly icon-only (NO percentage number) so Rest Mode stays ultra-minimal.
 */
export function BatteryIcon({
  percent,
  charging,
  className,
}: BatteryIconProps) {
  const clamped = Math.max(0, Math.min(100, Math.round(percent)));
  // Inner fill rect max width = 16.5 inside a 21px capsule
  const fillWidth = Math.max(clamped > 0 ? 1.8 : 0, (clamped / 100) * 16.4);

  const fillColor = charging
    ? "#10b981"
    : clamped <= 12
      ? "#ef4444"
      : clamped <= 24
        ? "#f59e0b"
        : "currentColor";

  return (
    <svg
      viewBox="0 0 26 14"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={cn("h-[13px] w-[24px] shrink-0", className)}
      aria-label={`Battery ${clamped}%${charging ? ", charging" : ""}`}
      role="img"
    >
      {/* Rounded outer body */}
      <rect
        x="1"
        y="1.75"
        width="21"
        height="10.5"
        rx="3.2"
        stroke="currentColor"
        strokeOpacity="0.48"
        strokeWidth="1.25"
      />

      {/* Positive terminal nub */}
      <path
        d="M23.5 5.1C24.3 5.35 24.75 6.08 24.75 7C24.75 7.92 24.3 8.65 23.5 8.9V5.1Z"
        fill="currentColor"
        fillOpacity="0.46"
      />

      {/* Proportional charge fill */}
      {fillWidth > 0 && (
        <rect
          x="2.8"
          y="3.5"
          width={fillWidth}
          height="7"
          rx="1.6"
          fill={fillColor}
          fillOpacity={charging || clamped <= 24 ? 0.94 : 0.86}
        />
      )}

      {/* Tiny crisp lightning bolt when charging */}
      {charging && (
        <path
          d="M12.35 2.4L8.9 7.35H11.3L10.65 11.6L14.1 6.65H11.7L12.35 2.4Z"
          fill="#ffffff"
          stroke="rgba(15, 23, 42, 0.35)"
          strokeWidth="0.45"
          strokeLinejoin="round"
        />
      )}
    </svg>
  );
}

export default BatteryIcon;
