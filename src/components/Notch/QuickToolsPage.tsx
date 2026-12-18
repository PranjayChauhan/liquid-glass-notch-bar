import { useCallback, useEffect, useRef, useState } from "react";
import {
  Bell,
  Bluetooth,
  Mic,
  MicOff,
  Settings2,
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
 * Apple Control Center & NotchNook-inspired borderless tonal Quick Tools grid:
 * - Row 1: Wi-Fi & Bluetooth sculpted pill tiles with circular accent icon wells
 * - Row 2: Tactile Liquid Glass Capsule Volume Slider
 * - Row 3: Mic Mute, Battery Status Pill, Emoji Picker, Notification Center, Settings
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

  const tonalSurface = isDarkGlass
    ? "bg-white/[0.06] hover:bg-white/[0.105] text-white"
    : "bg-slate-900/[0.045] hover:bg-slate-900/[0.08] text-slate-800";

  const tonalActive = isDarkGlass
    ? "bg-white/[0.10] hover:bg-white/[0.14] text-white"
    : "bg-white/90 hover:bg-white text-slate-900 shadow-[0_2px_10px_rgba(15,23,42,0.06)]";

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
    <div className="flex h-[168px] w-full flex-col justify-between gap-2 px-3.5 pt-1.5 pb-3">
      {/* Row 1: Connectivity Tiles (borderless tonal pills) */}
      <div className="grid grid-cols-2 gap-2">
        <motion.button
          type="button"
          whileTap={{ scale: 0.97 }}
          transition={{ type: "spring", stiffness: 520, damping: 34 }}
          onClick={() => void ipc.openWifiSettings()}
          className={cn(
            "flex items-center gap-2.5 rounded-[16px] px-3 py-2 text-left transition-colors cursor-pointer",
            system.wifiConnected ? tonalActive : tonalSurface,
          )}
          title="Open Wi-Fi settings"
        >
          <span
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full transition-colors"
            style={{
              backgroundColor: system.wifiConnected
                ? accentHex
                : isDarkGlass
                  ? "rgba(255,255,255,0.09)"
                  : "rgba(15,23,42,0.08)",
              color: system.wifiConnected ? "#ffffff" : undefined,
            }}
          >
            <WifiBarsIcon
              bars={system.wifiBars}
              connected={system.wifiConnected}
              className="h-[13px] w-[16px]"
            />
          </span>
          <div className="min-w-0 flex-1">
            <div className="text-[12px] font-semibold leading-tight">Wi-Fi</div>
            <div className="truncate text-[10.5px] text-[var(--glass-text-muted)]">
              {system.wifiConnected
                ? system.wifiSsid || "Connected"
                : "Disconnected"}
            </div>
          </div>
        </motion.button>

        <motion.button
          type="button"
          whileTap={{ scale: 0.97 }}
          transition={{ type: "spring", stiffness: 520, damping: 34 }}
          onClick={() => void ipc.toggleBluetooth()}
          className={cn(
            "flex items-center gap-2.5 rounded-[16px] px-3 py-2 text-left transition-colors cursor-pointer",
            system.bluetoothEnabled ? tonalActive : tonalSurface,
          )}
          aria-pressed={system.bluetoothEnabled}
          title="Toggle Bluetooth"
        >
          <span
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full transition-colors"
            style={{
              backgroundColor: system.bluetoothEnabled
                ? accentHex
                : isDarkGlass
                  ? "rgba(255,255,255,0.09)"
                  : "rgba(15,23,42,0.08)",
              color: system.bluetoothEnabled ? "#ffffff" : undefined,
            }}
          >
            <Bluetooth className="h-[15px] w-[15px]" />
          </span>
          <div className="min-w-0 flex-1">
            <div className="text-[12px] font-semibold leading-tight">
              Bluetooth
            </div>
            <div className="truncate text-[10.5px] text-[var(--glass-text-muted)]">
              {system.bluetoothEnabled ? "On" : "Off"}
            </div>
          </div>
        </motion.button>
      </div>

      {/* Row 2: Apple Control Center Liquid Glass Capsule Volume Bar */}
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
          "relative flex h-[40px] items-center justify-between overflow-hidden rounded-[14px] px-2.5 select-none cursor-ew-resize",
          isDarkGlass
            ? "bg-white/[0.065]"
            : "bg-slate-900/[0.055]",
        )}
      >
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
                ? "rgba(148, 163, 184, 0.20)"
                : "rgba(148, 163, 184, 0.25)"
              : isDarkGlass
                ? `linear-gradient(90deg, color-mix(in srgb, ${accentHex} 52%, rgba(255,255,255,0.06)) 0%, color-mix(in srgb, ${accentHex} 78%, rgba(255,255,255,0.16)) 100%)`
                : `linear-gradient(90deg, color-mix(in srgb, ${accentHex} 28%, rgba(255,255,255,0.65)) 0%, color-mix(in srgb, ${accentHex} 46%, rgba(255,255,255,0.75)) 100%)`,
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
                : "text-slate-800 hover:bg-slate-900/[0.07]",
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

      {/* Row 3: Sculpted Quick Action Dock */}
      <div className="flex items-center justify-between gap-2">
        <motion.button
          type="button"
          whileTap={{ scale: 0.92 }}
          onClick={() => void ipc.toggleMicMute()}
          aria-pressed={system.micMuted}
          aria-label={system.micMuted ? "Unmute microphone" : "Mute microphone"}
          title={system.micMuted ? "Microphone Muted" : "Microphone Live"}
          className={cn(
            "flex h-9 w-9 shrink-0 items-center justify-center rounded-[12px] transition-colors cursor-pointer",
            system.micMuted
              ? "bg-rose-500/18 text-rose-400"
              : tonalSurface,
          )}
        >
          {system.micMuted ? (
            <MicOff className="h-[15px] w-[15px]" />
          ) : (
            <Mic className="h-[15px] w-[15px]" />
          )}
        </motion.button>

        <div
          className={cn(
            "flex h-9 flex-1 items-center justify-center gap-2 rounded-[12px] px-2.5",
            isDarkGlass
              ? "bg-white/[0.06] text-white"
              : "bg-slate-900/[0.045] text-slate-800",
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
          <span className="text-[12px] font-semibold tabular-nums">
            {system.batteryPresent ? `${system.batteryPercent}%` : "AC"}
          </span>
          {system.batteryPresent && system.batteryCharging && (
            <span className="text-[10.5px] font-medium text-emerald-500">
              Charging
            </span>
          )}
        </div>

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
            "flex h-9 w-9 shrink-0 items-center justify-center rounded-[12px] transition-colors cursor-pointer",
            subPanel === "emoji" ? tonalActive : tonalSurface,
          )}
        >
          <Smile className="h-[16px] w-[16px]" />
        </motion.button>

        <motion.button
          type="button"
          whileTap={{ scale: 0.92 }}
          onClick={() => void ipc.openNotificationCenter()}
          aria-label="Open Notification Center"
          title="Notification Center"
          className={cn(
            "flex h-9 w-9 shrink-0 items-center justify-center rounded-[12px] transition-colors cursor-pointer",
            tonalSurface,
          )}
        >
          <Bell className="h-[15px] w-[15px]" />
        </motion.button>

        <motion.button
          type="button"
          whileTap={{ scale: 0.92 }}
          onClick={() =>
            onToggleSubPanel(subPanel === "settings" ? "none" : "settings")
          }
          aria-expanded={subPanel === "settings"}
          aria-label="Settings and system tray"
          title="Settings & Tray"
          className={cn(
            "flex h-9 w-9 shrink-0 items-center justify-center rounded-[12px] transition-colors cursor-pointer",
            subPanel === "settings" ? tonalActive : tonalSurface,
          )}
        >
          <Settings2 className="h-[15px] w-[15px]" />
        </motion.button>
      </div>
    </div>
  );
}

export default QuickToolsPage;
