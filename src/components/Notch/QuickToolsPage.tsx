import { useEffect, useState } from "react";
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

  const handleVolumeChange = (value: number) => {
    const clamped = Math.max(0, Math.min(100, Math.round(value)));
    setLocalVolume(clamped);
    void ipc.setVolume(clamped);
  };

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

      {/* Row 2: Volume Slider Row */}
      <div
        className={cn(
          "flex items-center gap-2.5 rounded-2xl border px-3 py-2",
          isDarkGlass
            ? "border-white/10 bg-white/[0.06]"
            : "border-white/80 bg-white/60 shadow-[inset_0_1px_0_rgba(255,255,255,0.85)]",
        )}
        onPointerDown={(e) => e.stopPropagation()}
      >
        <motion.button
          type="button"
          whileTap={{ scale: 0.88 }}
          onClick={() => void ipc.toggleMute()}
          aria-label={system.volumeMuted ? "Unmute volume" : "Mute volume"}
          className={cn(
            "flex h-6 w-6 shrink-0 items-center justify-center rounded-lg transition-colors cursor-pointer",
            system.volumeMuted
              ? "bg-rose-500/15 text-rose-500"
              : isDarkGlass
                ? "text-white/85 hover:bg-white/10"
                : "text-slate-700 hover:bg-slate-900/[0.06]",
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

        {/* Smooth Accent-Colored Range Slider */}
        <div className="relative flex flex-1 items-center">
          <input
            type="range"
            min={0}
            max={100}
            value={displayedVolume}
            aria-label="Master Volume"
            onPointerDown={() => setIsDraggingVolume(true)}
            onPointerUp={() => setIsDraggingVolume(false)}
            onBlur={() => setIsDraggingVolume(false)}
            onChange={(e) => handleVolumeChange(Number(e.target.value))}
            className="liquid-glass-slider w-full"
            style={{
              background: `linear-gradient(to right, ${
                system.volumeMuted ? "rgba(148, 163, 184, 0.55)" : accentHex
              } 0%, ${
                system.volumeMuted ? "rgba(148, 163, 184, 0.55)" : accentHex
              } ${displayedVolume}%, ${
                isDarkGlass ? "rgba(255, 255, 255, 0.14)" : "rgba(15, 23, 42, 0.10)"
              } ${displayedVolume}%, ${
                isDarkGlass ? "rgba(255, 255, 255, 0.14)" : "rgba(15, 23, 42, 0.10)"
              } 100%)`,
            }}
          />
        </div>

        <span className="w-8 shrink-0 text-right text-[11px] font-semibold tabular-nums text-[var(--glass-text-muted)]">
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
