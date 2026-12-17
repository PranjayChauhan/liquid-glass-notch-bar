import { Music2 } from "lucide-react";
import { motion } from "motion/react";

import type { MediaState, ThemeState } from "../../types/ipc";
import { BreathingEqualizer } from "./BreathingEqualizer";

export interface PeekMusicViewProps {
  media: MediaState;
  theme: ThemeState;
}

/**
 * Single-Task Auto-Peek (Music Only):
 * Compact rounded album art + ambient breathing glow + truncated track title + fluid waveform bars.
 */
export function PeekMusicView({ media, theme }: PeekMusicViewProps) {
  const accentColor = media.dominantColorHex || theme.accentHex || "#38bdf8";

  return (
    <div className="relative flex h-full w-full items-center justify-between gap-2 px-2 text-[var(--glass-text)]">
      {/* Subtle inner dominant-color ambient edge wash inside the glass capsule */}
      <span
        aria-hidden="true"
        className="pointer-events-none absolute inset-y-0 left-0 w-24 opacity-25 blur-md"
        style={{
          background: `radial-gradient(circle at 16% 50%, ${accentColor}, transparent 72%)`,
        }}
      />

      {/* Compact album artwork with breathing aura */}
      <div className="relative flex h-[22px] w-[22px] shrink-0 items-center justify-center">
        <motion.span
          aria-hidden="true"
          className="pointer-events-none absolute -inset-1 rounded-lg blur-[6px]"
          style={{ backgroundColor: accentColor }}
          animate={{ opacity: [0.24, 0.5, 0.24], scale: [0.92, 1.08, 0.92] }}
          transition={{ duration: 2.6, repeat: Infinity, ease: "easeInOut" }}
        />

        {media.albumArtDataUrl ? (
          <img
            src={media.albumArtDataUrl}
            alt={media.title || "Album artwork"}
            className="relative h-[22px] w-[22px] rounded-[6px] object-cover ring-1 ring-white/40 shadow-sm"
            draggable={false}
          />
        ) : (
          <div
            className="relative flex h-[22px] w-[22px] items-center justify-center rounded-[6px] ring-1 ring-white/40 shadow-sm"
            style={{
              background: `linear-gradient(135deg, ${accentColor}dd 0%, ${accentColor}66 55%, rgba(15,23,42,0.75) 100%)`,
            }}
          >
            <Music2 className="h-3 w-3 text-white drop-shadow-xs" />
          </div>
        )}
      </div>

      {/* Ultra-clean track title with gentle edge fade mask */}
      <div
        className="relative min-w-0 flex-1 overflow-hidden text-left"
        style={{
          maskImage: "linear-gradient(to right, black 82%, transparent 100%)",
          WebkitMaskImage: "linear-gradient(to right, black 82%, transparent 100%)",
        }}
      >
        <p className="truncate text-[11.5px] font-medium leading-snug tracking-[-0.01em]">
          {media.title || "Now Playing"}
        </p>
      </div>

      {/* Breathing equalizer bars */}
      <BreathingEqualizer
        playing={media.playing}
        accentHex={accentColor}
        size="sm"
        className="relative mr-0.5"
      />
    </div>
  );
}

export default PeekMusicView;
