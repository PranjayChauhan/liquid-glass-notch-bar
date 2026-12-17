import { useCallback, useEffect, useRef, useState } from "react";
import {
  Bell,
  Bluetooth,
  ChevronUp,
  Mic,
  MicOff,
  Smile,
  Volume1,
  Volume2,
  VolumeX,
} from "lucide-react";
import { motion } from "motion/react";

import { cn } from "../../lib/cn";
import { ipc, type SystemStatus, type ThemeState } from "../../types/ipc";
import { BatteryIcon } from "./BatteryIcon";
import type { ExpandedSubPanel } from "./useNotchState";
import { WifiBarsIcon } from "./WifiBarsIcon";

export interface QuickToolsPageProps {
  system: SystemStatus;
  theme: ThemeState;
  isDarkGlass: boolean;
  subPanel: ExpandedSubPanel;
  onToggleSubPanel: (panel: ExpandedSubPanel) => void;
}

/**
 * FluentFlyout-inspired spacious light-frosted bento grid for System & Quick Tools:
 * - Row 1: Wi-Fi tile + Bluetooth interactive toggle tile
 * - Row 2: Volume mute button + smooth accent range slider + live %
 * - Row 3: Mic mute, Battery detail pill (with % here!), Emoji picker trigger,
 *          Notification Center, and expandable chevron (^) for Background Tray & Settings
 */
export function QuickToolsPage({
  system,
  theme,
  isDarkGlass,
  subPanel,
  onToggleSubPanel,
}: QuickToolsPageProps) {
  const [localVolume, setLocalVolume] = useState(system.volumePercent);
  const [isDraggingVolume, setIsDraggingVolume] = useState(false);
  const capsuleRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!isDraggingVolume) {
      setLocalVolume(system.volumePercent);
    }
  }, [system.volumePercent, isDraggingVolume]);

  const displayedVolume = system.volumeMuted ? 0 : localVolume;
  const accentHex = theme.accentHex || "#0078D4";

  const tileBase = isDarkGlass
    ? "border-white/10 bg-white/[0.06] hover:bg-white/[0.11] text-white"
    : "border-white/80 bg-white/60 hover:bg-white/85 text-slate-800 shadow-[inset_0_1px_0_rgba(255,255,255,0.88)]";

  const tileActive = isDarkGlass
    ? "border-white/20 bg-white/[0.14] text-white"
    : "border-white/90 bg-white/88 text-slate-900 shadow-[inset_0_1px_0_rgba(255,255,255,0.95),0_2px_8px_rgba(15,23,42,0.06)]";

  const handleVolumeChange = useCallback((value: number) => {
    const clamped = Math.max(0, Math.min(100, Math.round(value)));
    setLocalVolume(clamped);
    void ipc.setVolume(clamped);
  }, []);

  const updateVolumeFromPointer = useCallback(
    (clientX: number) => {
      const el = capsuleRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      if (rect.width <= 0) return;
      const ratio = (clientX - rect.left) / rect.width;
      handleVolumeChange(ratio * 100);
    },
    [handleVolumeChange],
  );

  return (
    <div className="flex h-[166px] w-full flex-col justify-between gap-2 px-3.5 py-2">
      {/* Row 1: Wi-Fi & Bluetooth Bento Tiles */}
      <div className="grid grid-cols-2 gap-2">
        {/* Wi-Fi Tile */}
        <motion.button
          type="button"
          whileTap={{ scale: 0.97 }}
          transition={{ type: "spring", stiffness: 520, damping: 34 }}
          onClick={() => void ipc.openWifiSettings()}
          className={cn(
            "flex items-center gap-2.5 rounded-2xl border px-3 py-2 text-left transition-colors cursor-pointer",
            system.wifiConnected ? tileActive : tileBase,
          )}
          title="Open Wi-Fi settings"
        >
          <span
            className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl transition-colors"
            style={{
              backgroundColor: system.wifiConnected
                ? `color-mix(in srgb, ${accentHex} 18%, transparent)`
                : isDarkGlass
                  ? "rgba(255,255,255,0.08)"
                  : "rgba(15,23,42,0.06)",
              color: system.wifiConnected ? accentHex : undefined,
            }}
          >
            <WifiBarsIcon
              bars={system.wifiBars}
              connected={system.wifiConnected}
              className="h-[13px] w-[16px]"
            />
          </span>
          <div className="min-w-0 flex-1">
            <div className="text-[11.5px] font-semibold leading-tight">
              Wi-Fi
            </div>
            <div className="truncate text-[10.5px] text-[var(--glass-text-muted)]">
              {system.wifiConnected
                ? system.wifiSsid || "Connected"
                : "Disconnected"}
            </div>
          </div>
        </motion.button>

        {/* Bluetooth Tile */}
        <motion.button
          type="button"
          whileTap={{ scale: 0.97 }}
          transition={{ type: "spring", stiffness: 520, damping: 34 }}
          onClick={() => void ipc.toggleBluetooth()}
          className={cn(
            "flex items-center gap-2.5 rounded-2xl border px-3 py-2 text-left transition-colors cursor-pointer",
            system.bluetoothEnabled ? tileActive : tileBase,
          )}
          aria-pressed={system.bluetoothEnabled}
          title="Toggle Bluetooth"
        >
          <span
            className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl transition-colors"
            style={{
              backgroundColor: system.bluetoothEnabled
                ? `color-mix(in srgb, ${accentHex} 18%, transparent)`
                : isDarkGlass
                  ? "rgba(255,255,255,0.08)"
                  : "rgba(15,23,42,0.06)",
              color: system.bluetoothEnabled ? accentHex : undefined,
            }}
          >
            <Bluetooth className="h-[15px] w-[15px]" />
          </span>
          <div className="min-w-0 flex-1">
            <div className="text-[11.5px] font-semibold leading-tight">
              Bluetooth
            </div>
            <div className="truncate text-[10.5px] text-[var(--glass-text-muted)]">
              {system.bluetoothEnabled ? "On" : "Off"}
            </div>
          </div>
        </motion.button>
      </div>

      {/* Row 2: Tactile Liquid Glass Capsule Volume Slider (Apple Control Center aesthetic) */}
      <div
        ref={capsuleRef}
        role="slider"
        aria-label="Master Volume"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={displayedVolume}
        tabIndex={0}
        onKeyDown={(e) => {
          if (e.key === "ArrowRight" || e.key === "ArrowUp") {
            e.preventDefault();
            handleVolumeChange(displayedVolume + 5);
          } else if (e.key === "ArrowLeft" || e.key === "ArrowDown") {
            e.preventDefault();
            handleVolumeChange(displayedVolume - 5);
          }
        }}
        onPointerDown={(e) => {
          e.stopPropagation();
          if ((e.target as HTMLElement).closest("button")) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          setIsDraggingVolume(true);
          updateVolumeFromPointer(e.clientX);
        }}
        onPointerMove={(e) => {
          if (!isDraggingVolume) return;
          updateVolumeFromPointer(e.clientX);
        }}
        onPointerUp={() => setIsDraggingVolume(false)}
        onPointerCancel={() => setIsDraggingVolume(false)}
        className={cn(
          "relative flex h-[38px] items-center justify-between overflow-hidden rounded-[14px] border px-2.5 select-none cursor-ew-resize",
          isDarkGlass
            ? "border-white/12 bg-white/[0.07]"
            : "border-white/85 bg-white/62 shadow-[inset_0_1px_0_rgba(255,255,255,0.90)]",
        )}
      >
        {/* Liquid Glass Fill */}
        <motion.div
          aria-hidden="true"
          animate={{ width: `${displayedVolume}%` }}
          transition={
            isDraggingVolume
              ? { duration: 0 }
              : { type: "spring", stiffness: 520, damping: 38 }
          }
          className="pointer-events-none absolute inset-y-0 left-0 rounded-r-xl"
          style={{
            background: system.volumeMuted
              ? isDarkGlass
                ? "rgba(148, 163, 184, 0.22)"
                : "rgba(148, 163, 184, 0.26)"
              : isDarkGlass
                ? `linear-gradient(90deg, color-mix(in srgb, ${accentHex} 45%, rgba(255,255,255,0.08)) 0%, color-mix(in srgb, ${accentHex} 64%, rgba(255,255,255,0.16)) 100%)`
                : `linear-gradient(90deg, color-mix(in srgb, ${accentHex} 24%, rgba(255,255,255,0.65)) 0%, color-mix(in srgb, ${accentHex} 38%, rgba(255,255,255,0.75)) 100%)`,
            boxShadow:
              displayedVolume > 2 && !system.volumeMuted
                ? `inset -1px 0 0 rgba(255,255,255,0.45), inset 0 1px 0 rgba(255,255,255,0.35)`
                : undefined,
          }}
        />

        <motion.button
          type="button"
          whileTap={{ scale: 0.88 }}
          onClick={() => void ipc.toggleMute()}
          aria-label={system.volumeMuted ? "Unmute volume" : "Mute volume"}
          className={cn(
            "relative z-10 flex h-7 w-7 shrink-0 items-center justify-center rounded-lg transition-colors cursor-pointer",
            system.volumeMuted
              ? "bg-rose-500/20 text-rose-500"
              : isDarkGlass
                ? "text-white/95 hover:bg-white/12"
                : "text-slate-800 hover:bg-slate-900/[0.06]",
          )}
        >
          {system.volumeMuted || displayedVolume === 0 ? (
            <VolumeX className="h-4 w-4" />
          ) : displayedVolume < 45 ? (
            <Volume1 className="h-4 w-4" />
          ) : (
            <Volume2 className="h-4 w-4" />
          )}
        </motion.button>

        <span className="relative z-10 pr-1 text-[11.5px] font-semibold tabular-nums text-[var(--glass-text)]">
          {displayedVolume}%
        </span>
      </div>

      {/* Row 3: Quick Actions Row */}
      <div className="flex items-center justify-between gap-1.5">
        {/* Mic Mute Toggle */}
        <motion.button
          type="button"
          whileTap={{ scale: 0.92 }}
          onClick={() => void ipc.toggleMicMute()}
          aria-pressed={system.micMuted}
          aria-label={system.micMuted ? "Unmute microphone" : "Mute microphone"}
          title={system.micMuted ? "Microphone Muted" : "Microphone Live"}
          className={cn(
            "flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border transition-colors cursor-pointer",
            system.micMuted
              ? "border-rose-400/40 bg-rose-500/15 text-rose-600 dark:text-rose-400"
              : tileBase,
          )}
        >
          {system.micMuted ? (
            <MicOff className="h-[15px] w-[15px]" />
          ) : (
            <Mic className="h-[15px] w-[15px]" />
          )}
        </motion.button>

        {/* Battery Detail Pill (shows percentage here inside Quick Tools!) */}
        <div
          className={cn(
            "flex h-9 flex-1 items-center justify-center gap-2 rounded-xl border px-2.5",
            isDarkGlass
              ? "border-white/10 bg-white/[0.06] text-white"
              : "border-white/80 bg-white/60 text-slate-800 shadow-[inset_0_1px_0_rgba(255,255,255,0.85)]",
          )}
          title={
            system.batteryPresent
              ? `Battery ${system.batteryPercent}%${system.batteryCharging ? " (Charging)" : ""}`
              : "AC Power"
          }
        >
          <BatteryIcon
            percent={system.batteryPresent ? system.batteryPercent : 100}
            charging={system.batteryPresent ? system.batteryCharging : true}
          />
          <span className="text-[11.5px] font-semibold tabular-nums">
            {system.batteryPresent ? `${system.batteryPercent}%` : "AC"}
          </span>
          {system.batteryPresent && system.batteryCharging && (
            <span className="text-[10px] font-medium text-emerald-600 dark:text-emerald-400">
              Charging
            </span>
          )}
        </div>

        {/* Emoji Picker Button (Frimousse) */}
        <motion.button
          type="button"
          whileTap={{ scale: 0.92 }}
          onClick={() =>
            onToggleSubPanel(subPanel === "emoji" ? "none" : "emoji")
          }
          aria-expanded={subPanel === "emoji"}
          aria-label="Emoji picker"
          title="Emoji Picker"
          className={cn(
            "flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border transition-colors cursor-pointer",
            subPanel === "emoji" ? tileActive : tileBase,
          )}
          style={
            subPanel === "emoji"
              ? {
                  borderColor: `color-mix(in srgb, ${accentHex} 50%, transparent)`,
                  color: accentHex,
                }
              : undefined
          }
        >
          <Smile className="h-[16px] w-[16px]" />
        </motion.button>

        {/* Notification Center Button */}
        <motion.button
          type="button"
          whileTap={{ scale: 0.92 }}
          onClick={() => void ipc.openNotificationCenter()}
          aria-label="Open Notification Center"
          title="Notification Center"
          className={cn(
            "flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border transition-colors cursor-pointer",
            tileBase,
          )}
        >
          <Bell className="h-[15px] w-[15px]" />
        </motion.button>

        {/* Expandable Chevron (^) for Background Tray & Settings */}
        <motion.button
          type="button"
          whileTap={{ scale: 0.92 }}
          onClick={() =>
            onToggleSubPanel(subPanel === "settings" ? "none" : "settings")
          }
          aria-expanded={subPanel === "settings"}
          aria-label="Background tray and settings"
          title="Background Tray & Settings"
          className={cn(
            "flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border transition-colors cursor-pointer",
            subPanel === "settings" ? tileActive : tileBase,
          )}
          style={
            subPanel === "settings"
              ? {
                  borderColor: `color-mix(in srgb, ${accentHex} 50%, transparent)`,
                  color: accentHex,
                }
              : undefined
          }
        >
          <motion.span
            animate={{ rotate: subPanel === "settings" ? 180 : 0 }}
            transition={{ type: "spring", stiffness: 480, damping: 32 }}
            className="inline-flex items-center justify-center"
          >
            <ChevronUp className="h-[16px] w-[16px]" />
          </motion.span>
        </motion.button>
      </div>
    </div>
  );
}

export default QuickToolsPage;
