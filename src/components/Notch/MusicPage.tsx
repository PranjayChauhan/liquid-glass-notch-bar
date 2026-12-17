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

export function MusicPage({ media, theme, isDarkGlass }: MusicPageProps) {
  const accentColor = media.dominantColorHex || theme.accentHex || "#38bdf8";

  if (!media.hasSession) {
    return (
      <div className="flex h-[166px] w-full flex-col items-center justify-center gap-2.5 px-4 text-center">
        <div
          className={cn(
            "flex h-12 w-12 items-center justify-center rounded-2xl border",
            isDarkGlass
              ? "border-white/10 bg-white/6 text-white/50"
              : "border-white/70 bg-white/55 text-slate-500 shadow-xs",
          )}
        >
          <Disc3 className="h-6 w-6 opacity-75" />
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
            "mt-0.5 inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-[11.5px] font-medium transition-colors cursor-pointer",
            isDarkGlass
              ? "border-white/12 bg-white/10 text-white hover:bg-white/16"
              : "border-white/80 bg-white/75 text-slate-800 hover:bg-white/95 shadow-xs",
          )}
        >
          <Play className="h-3 w-3 fill-current" />
          Resume media
        </motion.button>
      </div>
    );
  }

  return (
    <div className="flex h-[166px] w-full flex-col justify-between px-4 py-2.5">
      {/* Top section: Album cover + metadata + equalizer */}
      <div className="flex items-center gap-3.5">
        <div className="relative h-[74px] w-[74px] shrink-0">
          {/* Dominant-color breathing aura */}
          <motion.div
            aria-hidden="true"
            className="pointer-events-none absolute -inset-2 rounded-[22px] blur-lg"
            style={{ backgroundColor: accentColor }}
            animate={
              media.playing
                ? { opacity: [0.22, 0.44, 0.22], scale: [0.95, 1.05, 0.95] }
                : { opacity: 0.14, scale: 0.96 }
            }
            transition={{ duration: 2.8, repeat: Infinity, ease: "easeInOut" }}
          />

          {media.albumArtDataUrl ? (
            <img
              src={media.albumArtDataUrl}
              alt={media.title || "Album art"}
              className="relative h-[74px] w-[74px] rounded-[18px] object-cover ring-1 ring-white/55 shadow-md"
              draggable={false}
            />
          ) : (
            <div
              className="relative flex h-[74px] w-[74px] items-center justify-center rounded-[18px] ring-1 ring-white/50 shadow-md"
              style={{
                background: `linear-gradient(135deg, ${accentColor}ee 0%, ${accentColor}88 52%, rgba(15, 23, 42, 0.82) 100%)`,
              }}
            >
              <Music2 className="h-7 w-7 text-white/95 drop-shadow-sm" />
            </div>
          )}
        </div>

        <div className="min-w-0 flex-1 space-y-1">
          <div className="flex items-center justify-between gap-2">
            {media.sourceApp ? (
              <span
                className={cn(
                  "inline-flex items-center rounded-full border px-2 py-[2px] text-[10px] font-medium tracking-[0.02em]",
                  isDarkGlass
                    ? "border-white/10 bg-white/8 text-white/75"
                    : "border-white/80 bg-white/65 text-slate-600",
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

          <h3 className="truncate text-[14px] font-semibold leading-snug tracking-[-0.015em] text-[var(--glass-text)]">
            {media.title || "Unknown Track"}
          </h3>
          <p className="truncate text-[12px] text-[var(--glass-text-muted)]">
            {media.artist || "Unknown Artist"}
          </p>
        </div>
      </div>

      {/* Bottom section: Crisp tactile transport controls */}
      <div
        className={cn(
          "flex items-center justify-center gap-3 rounded-2xl border px-3 py-1.5",
          isDarkGlass
            ? "border-white/10 bg-white/[0.05]"
            : "border-white/75 bg-white/50 shadow-[inset_0_1px_0_rgba(255,255,255,0.85)]",
        )}
      >
        <motion.button
          type="button"
          whileHover={{ scale: 1.07 }}
          whileTap={{ scale: 0.9 }}
          transition={{ type: "spring", stiffness: 520, damping: 30 }}
          onClick={() => void ipc.mediaPrevious()}
          aria-label="Previous track"
          className={cn(
            "flex h-9 w-9 items-center justify-center rounded-full transition-colors cursor-pointer",
            isDarkGlass
              ? "text-white/85 hover:bg-white/12"
              : "text-slate-700 hover:bg-slate-900/[0.06]",
          )}
        >
          <SkipBack className="h-[17px] w-[17px] fill-current" />
        </motion.button>

        <motion.button
          type="button"
          whileHover={{ scale: 1.06 }}
          whileTap={{ scale: 0.91 }}
          transition={{ type: "spring", stiffness: 520, damping: 30 }}
          onClick={() => void ipc.mediaPlayPause()}
          aria-label={media.playing ? "Pause" : "Play"}
          className="flex h-10 w-10 items-center justify-center rounded-full text-white shadow-sm cursor-pointer"
          style={{
            background: `linear-gradient(145deg, ${accentColor}, color-mix(in srgb, ${accentColor} 72%, #0f172a))`,
            boxShadow: `0 6px 16px -4px ${accentColor}66`,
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
          whileHover={{ scale: 1.07 }}
          whileTap={{ scale: 0.9 }}
          transition={{ type: "spring", stiffness: 520, damping: 30 }}
          onClick={() => void ipc.mediaNext()}
          aria-label="Next track"
          className={cn(
            "flex h-9 w-9 items-center justify-center rounded-full transition-colors cursor-pointer",
            isDarkGlass
              ? "text-white/85 hover:bg-white/12"
              : "text-slate-700 hover:bg-slate-900/[0.06]",
          )}
        >
          <SkipForward className="h-[17px] w-[17px] fill-current" />
        </motion.button>
      </div>
    </div>
  );
}

export default MusicPage;
