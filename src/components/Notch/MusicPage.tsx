import { Disc3, Music2, Pause, Play, SkipBack, SkipForward } from "lucide-react";
import { motion } from "motion/react";

import { cn } from "../../lib/cn";
import { ipc, type MediaState, type ThemeState } from "../../types/ipc";
import { BreathingEqualizer } from "./BreathingEqualizer";

export interface MusicPageProps {
  media: MediaState;
  theme: ThemeState;
  isDarkGlass: boolean;
}

/**
 * boring.notch & Alcove-inspired expanded Music card:
 * Soft dominant-color ambient wash, 76px squircle artwork, crisp typography,
 * and borderless floating transport controls.
 */
export function MusicPage({ media, theme, isDarkGlass }: MusicPageProps) {
  const accentColor = media.dominantColorHex || theme.accentHex || "#38bdf8";

  if (!media.hasSession) {
    return (
      <div className="flex h-[168px] w-full flex-col items-center justify-center gap-2.5 px-5 text-center">
        <div
          className={cn(
            "flex h-11 w-11 items-center justify-center rounded-2xl",
            isDarkGlass
              ? "bg-white/[0.06] text-white/45"
              : "bg-slate-900/[0.05] text-slate-400",
          )}
        >
          <Disc3 className="h-5 w-5" />
        </div>
        <div className="space-y-0.5">
          <p className="text-[13px] font-semibold text-[var(--glass-text)]">
            Nothing playing
          </p>
          <p className="text-[11.5px] text-[var(--glass-text-muted)]">
            Start Spotify, YouTube, or any media app to control it here.
          </p>
        </div>
        <motion.button
          type="button"
          whileTap={{ scale: 0.94 }}
          onClick={() => void ipc.mediaPlayPause()}
          className={cn(
            "mt-0.5 inline-flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-[11.5px] font-medium transition-colors cursor-pointer",
            isDarkGlass
              ? "bg-white/[0.09] text-white hover:bg-white/[0.15]"
              : "bg-slate-900/[0.06] text-slate-800 hover:bg-slate-900/[0.11]",
          )}
        >
          <Play className="h-3 w-3 fill-current" />
          Resume media
        </motion.button>
      </div>
    );
  }

  return (
    <div className="relative flex h-[168px] w-full flex-col justify-between overflow-hidden px-4 pt-2 pb-3.5">
      {/* Subtle album-art dominant color wash */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -top-10 -left-8 h-44 w-56 rounded-full opacity-20 blur-3xl"
        style={{ backgroundColor: accentColor }}
      />

      {/* Top row: Artwork + track info + equalizer */}
      <div className="relative flex items-center gap-3.5">
        <div className="relative h-[74px] w-[74px] shrink-0">
          {media.albumArtDataUrl ? (
            <img
              src={media.albumArtDataUrl}
              alt={media.title || "Album art"}
              className="h-[74px] w-[74px] rounded-[16px] object-cover ring-1 ring-white/25 shadow-[0_8px_22px_rgba(0,0,0,0.28)]"
              draggable={false}
            />
          ) : (
            <div
              className="flex h-[74px] w-[74px] items-center justify-center rounded-[16px] ring-1 ring-white/25 shadow-[0_8px_22px_rgba(0,0,0,0.24)]"
              style={{
                background: `linear-gradient(135deg, ${accentColor}ee 0%, ${accentColor}88 55%, rgba(15, 23, 42, 0.85) 100%)`,
              }}
            >
              <Music2 className="h-7 w-7 text-white/95" />
            </div>
          )}
        </div>

        <div className="min-w-0 flex-1 space-y-1">
          <div className="flex items-center justify-between gap-2">
            {media.sourceApp ? (
              <span
                className={cn(
                  "inline-flex items-center rounded-full px-2 py-[2px] text-[10px] font-medium tracking-[0.01em]",
                  isDarkGlass
                    ? "bg-white/[0.08] text-white/70"
                    : "bg-slate-900/[0.06] text-slate-600",
                )}
              >
                {media.sourceApp}
              </span>
            ) : (
              <span />
            )}
            <BreathingEqualizer
              playing={media.playing}
              accentHex={accentColor}
              size="md"
            />
          </div>

          <h3 className="truncate text-[14.5px] font-semibold leading-snug tracking-[-0.015em] text-[var(--glass-text)]">
            {media.title || "Unknown Track"}
          </h3>
          <p className="truncate text-[12px] text-[var(--glass-text-muted)]">
            {media.artist || "Unknown Artist"}
          </p>
        </div>
      </div>

      {/* Bottom row: Borderless centered Apple-style transport controls */}
      <div className="relative flex items-center justify-center gap-5 pt-1">
        <motion.button
          type="button"
          whileHover={{ scale: 1.09 }}
          whileTap={{ scale: 0.9 }}
          transition={{ type: "spring", stiffness: 520, damping: 30 }}
          onClick={() => void ipc.mediaPrevious()}
          aria-label="Previous track"
          className={cn(
            "flex h-9 w-9 items-center justify-center rounded-full transition-colors cursor-pointer",
            isDarkGlass
              ? "text-white/80 hover:bg-white/[0.10] hover:text-white"
              : "text-slate-700 hover:bg-slate-900/[0.07] hover:text-slate-950",
          )}
        >
          <SkipBack className="h-[18px] w-[18px] fill-current" />
        </motion.button>

        <motion.button
          type="button"
          whileHover={{ scale: 1.06 }}
          whileTap={{ scale: 0.92 }}
          transition={{ type: "spring", stiffness: 520, damping: 30 }}
          onClick={() => void ipc.mediaPlayPause()}
          aria-label={media.playing ? "Pause" : "Play"}
          className="flex h-11 w-11 items-center justify-center rounded-full text-white cursor-pointer"
          style={{
            background: `linear-gradient(145deg, ${accentColor}, color-mix(in srgb, ${accentColor} 72%, #0f172a))`,
            boxShadow: `0 8px 20px -4px ${accentColor}77, inset 0 1px 0 rgba(255,255,255,0.35)`,
          }}
        >
          {media.playing ? (
            <Pause className="h-[18px] w-[18px] fill-current" />
          ) : (
            <Play className="ml-0.5 h-[18px] w-[18px] fill-current" />
          )}
        </motion.button>

        <motion.button
          type="button"
          whileHover={{ scale: 1.09 }}
          whileTap={{ scale: 0.9 }}
          transition={{ type: "spring", stiffness: 520, damping: 30 }}
          onClick={() => void ipc.mediaNext()}
          aria-label="Next track"
          className={cn(
            "flex h-9 w-9 items-center justify-center rounded-full transition-colors cursor-pointer",
            isDarkGlass
              ? "text-white/80 hover:bg-white/[0.10] hover:text-white"
              : "text-slate-700 hover:bg-slate-900/[0.07] hover:text-slate-950",
          )}
        >
          <SkipForward className="h-[18px] w-[18px] fill-current" />
        </motion.button>
      </div>
    </div>
  );
}

export default MusicPage;
