import { motion } from "motion/react";

import { cn } from "../../lib/cn";

export interface BreathingEqualizerProps {
  playing: boolean;
  accentHex?: string;
  size?: "sm" | "md";
  className?: string;
}

const BAR_SPECS = [
  { keyframes: [0.28, 0.88, 0.42, 0.96, 0.34, 0.28], duration: 1.25, delay: 0 },
  { keyframes: [0.52, 0.24, 1.0, 0.38, 0.84, 0.52], duration: 1.08, delay: 0.14 },
  { keyframes: [0.34, 0.95, 0.3, 0.78, 0.46, 0.34], duration: 1.32, delay: 0.28 },
  { keyframes: [0.62, 0.32, 0.86, 0.26, 0.74, 0.62], duration: 1.15, delay: 0.08 },
] as const;

/**
 * WhisperNotch / boring.notch inspired breathing waveform equalizer.
 * Gently breathes with ambient color glow while playing and settles into calm
 * micro-pills when paused.
 */
export function BreathingEqualizer({
  playing,
  accentHex,
  size = "sm",
  className,
}: BreathingEqualizerProps) {
  const heightPx = size === "sm" ? 14 : 20;
  const barWidthClass = size === "sm" ? "w-[2.5px]" : "w-[3px]";
  const color = accentHex || "var(--win-accent, var(--accent-hex, #0078d4))";

  return (
    <div
      className={cn(
        "relative flex items-center gap-[2.5px] shrink-0",
        className,
      )}
      style={{ height: heightPx }}
      aria-hidden="true"
    >
      {/* Subtle breathing ambient glow behind waveform */}
      {playing && (
        <motion.span
          className="pointer-events-none absolute -inset-x-1.5 -inset-y-1 rounded-full blur-[6px]"
          style={{ backgroundColor: color }}
          animate={{ opacity: [0.14, 0.34, 0.14], scale: [0.92, 1.08, 0.92] }}
          transition={{
            duration: 2.4,
            repeat: Infinity,
            ease: "easeInOut",
          }}
        />
      )}

      {BAR_SPECS.map((bar, idx) => (
        <motion.span
          key={idx}
          className={cn(
            "relative block h-full origin-center rounded-full",
            barWidthClass,
          )}
          style={{
            backgroundColor: color,
            boxShadow: playing ? `0 0 6px ${color}55` : "none",
          }}
          animate={
            playing
              ? {
                  scaleY: [...bar.keyframes],
                  opacity: [0.76, 1, 0.82, 1, 0.78, 0.76],
                }
              : {
                  scaleY: 0.24,
                  opacity: 0.42,
                }
          }
          transition={
            playing
              ? {
                  duration: bar.duration,
                  delay: bar.delay,
                  repeat: Infinity,
                  ease: "easeInOut",
                }
              : {
                  type: "spring",
                  stiffness: 420,
                  damping: 32,
                }
          }
        />
      ))}
    </div>
  );
}

export default BreathingEqualizer;
