import { useState, type MouseEvent } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  AppWindow,
  Code2,
  Compass,
  FileText,
  Folder,
  Globe,
  Music2,
  Terminal,
} from "lucide-react";

import type { AppItem } from "../../types/ipc";
import { cn } from "../../lib/cn";

export interface AppIconProps {
  app: AppItem;
  onLaunch: (app: AppItem) => void;
  onContextMenu: (event: MouseEvent<HTMLButtonElement>, app: AppItem) => void;
  className?: string;
}

const ICON_SPRING = {
  type: "spring" as const,
  stiffness: 500,
  damping: 34,
  mass: 0.75,
};

const TOOLTIP_SPRING = {
  type: "spring" as const,
  stiffness: 540,
  damping: 36,
  mass: 0.7,
};

/**
 * Crisp frosted fallback app badges for well-known apps when native
 * HICON data URLs are not provided (e.g., in browser preview mode).
 */
function FallbackAppGlyph({ app }: { app: AppItem }) {
  const key = `${app.id} ${app.name} ${app.exePath}`.toLowerCase();

  if (key.includes("explorer")) {
    return (
      <span className="flex h-[24px] w-[24px] items-center justify-center rounded-[7px] bg-gradient-to-br from-amber-300 via-amber-400 to-orange-400 text-amber-950 shadow-[0_2px_6px_rgba(245,158,11,0.34),inset_0_1px_0_rgba(255,255,255,0.65)]">
        <Folder className="h-[14px] w-[14px] stroke-[2.2]" />
      </span>
    );
  }

  if (key.includes("chrome")) {
    return (
      <span className="flex h-[24px] w-[24px] items-center justify-center rounded-[7px] bg-gradient-to-br from-sky-400 via-blue-500 to-indigo-500 text-white shadow-[0_2px_6px_rgba(59,130,246,0.34),inset_0_1px_0_rgba(255,255,255,0.55)]">
        <Globe className="h-[14px] w-[14px] stroke-[2.1]" />
      </span>
    );
  }

  if (key.includes("edge") || key.includes("browser")) {
    return (
      <span className="flex h-[24px] w-[24px] items-center justify-center rounded-[7px] bg-gradient-to-br from-cyan-400 via-sky-500 to-blue-600 text-white shadow-[0_2px_6px_rgba(14,165,233,0.34),inset_0_1px_0_rgba(255,255,255,0.55)]">
        <Compass className="h-[14px] w-[14px] stroke-[2.1]" />
      </span>
    );
  }

  if (key.includes("terminal") || key.includes("wt.exe") || key.includes("powershell")) {
    return (
      <span className="flex h-[24px] w-[24px] items-center justify-center rounded-[7px] bg-gradient-to-br from-slate-700 via-slate-800 to-slate-950 text-sky-300 shadow-[0_2px_6px_rgba(15,23,42,0.34),inset_0_1px_0_rgba(255,255,255,0.28)]">
        <Terminal className="h-[13.5px] w-[13.5px] stroke-[2.2]" />
      </span>
    );
  }

  if (key.includes("vscode") || key.includes("code.exe") || key.includes("vs code")) {
    return (
      <span className="flex h-[24px] w-[24px] items-center justify-center rounded-[7px] bg-gradient-to-br from-sky-400 via-blue-500 to-blue-600 text-white shadow-[0_2px_6px_rgba(37,99,235,0.34),inset_0_1px_0_rgba(255,255,255,0.55)]">
        <Code2 className="h-[14px] w-[14px] stroke-[2.2]" />
      </span>
    );
  }

  if (key.includes("spotify")) {
    return (
      <span className="flex h-[24px] w-[24px] items-center justify-center rounded-[7px] bg-gradient-to-br from-emerald-400 via-emerald-500 to-green-600 text-white shadow-[0_2px_6px_rgba(16,185,129,0.34),inset_0_1px_0_rgba(255,255,255,0.52)]">
        <Music2 className="h-[13.5px] w-[13.5px] stroke-[2.2]" />
      </span>
    );
  }

  if (key.includes("notepad")) {
    return (
      <span className="flex h-[24px] w-[24px] items-center justify-center rounded-[7px] bg-gradient-to-br from-teal-300 via-cyan-400 to-sky-500 text-white shadow-[0_2px_6px_rgba(6,182,212,0.30),inset_0_1px_0_rgba(255,255,255,0.60)]">
        <FileText className="h-[13.5px] w-[13.5px] stroke-[2.2]" />
      </span>
    );
  }

  const monogram = app.name.trim().slice(0, 1).toUpperCase();
  return (
    <span className="flex h-[24px] w-[24px] items-center justify-center rounded-[7px] bg-gradient-to-br from-slate-200/90 to-slate-300/80 text-[11px] font-semibold text-slate-800 shadow-[0_2px_5px_rgba(15,23,42,0.16),inset_0_1px_0_rgba(255,255,255,0.75)]">
      {monogram || <AppWindow className="h-[13.5px] w-[13.5px]" />}
    </span>
  );
}

/**
 * Single taskbar application icon with tactile hover lift, accent active dot,
 * floating glass tooltip, left-click launch/focus, and right-click menu.
 */
export function AppIcon({
  app,
  onLaunch,
  onContextMenu,
  className,
}: AppIconProps) {
  const [hovered, setHovered] = useState(false);

  return (
    <motion.div
      layout
      initial={{ opacity: 0, scale: 0.78, width: 0 }}
      animate={{ opacity: 1, scale: 1, width: "auto" }}
      exit={{ opacity: 0, scale: 0.78, width: 0 }}
      transition={ICON_SPRING}
      className={cn("relative flex items-center justify-center", className)}
    >
      <motion.button
        type="button"
        aria-label={app.name}
        data-app-id={app.id}
        data-app-focused={app.focused ? "true" : "false"}
        data-app-running={app.running ? "true" : "false"}
        onClick={() => onLaunch(app)}
        onContextMenu={(e) => onContextMenu(e, app)}
        onMouseEnter={() => setHovered(true)}
        onMouseLeave={() => setHovered(false)}
        whileHover={{ scale: 1.14, y: -1.5 }}
        whileTap={{ scale: 0.92, y: 0 }}
        transition={ICON_SPRING}
        className={cn(
          "glass-focus-ring group relative flex h-[28px] w-[28px] cursor-pointer items-center justify-center rounded-[8px]",
          "transition-colors duration-150",
          app.focused
            ? "bg-[var(--glass-hover)] shadow-[inset_0_1px_0_rgba(255,255,255,0.34),inset_0_-0.5px_0_rgba(255,255,255,0.12),0_0_0_1px_var(--glass-border-subtle)]"
            : "hover:bg-[var(--glass-hover)] hover:shadow-[inset_0_1px_0_rgba(255,255,255,0.24)] active:bg-[var(--glass-active)]",
        )}
      >
        {/* Subtle tactile bloom on hover */}
        <span
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 rounded-[9px] opacity-0 transition-opacity duration-200 group-hover:opacity-100"
          style={{
            background:
              "radial-gradient(circle at 50% 25%, rgba(var(--win-accent-rgb), 0.16), transparent 72%)",
          }}
        />

        {/* Icon image or frosted fallback glyph */}
        <span className="relative z-10 flex items-center justify-center">
          {app.iconDataUrl ? (
            <img
              src={app.iconDataUrl}
              alt=""
              draggable={false}
              className="h-[19px] w-[19px] rounded-[4px] object-contain drop-shadow-[0_1px_2px_rgba(15,23,42,0.22)]"
            />
          ) : (
            <FallbackAppGlyph app={app} />
          )}
        </span>

        {/* Tiny glowing Windows-accent active indicator dot beneath running apps */}
        <AnimatePresence>
          {app.running && (
            <motion.span
              aria-hidden="true"
              initial={{ opacity: 0, scaleX: 0.4 }}
              animate={{
                opacity: 1,
                scaleX: 1,
                width: app.focused ? 12 : 4,
              }}
              exit={{ opacity: 0, scaleX: 0.2 }}
              transition={ICON_SPRING}
              className="pointer-events-none absolute bottom-[1px] left-1/2 h-[2px] -translate-x-1/2 rounded-full"
              style={{
                backgroundColor: "var(--win-accent)",
                boxShadow: app.focused
                  ? "0 0 9px rgba(var(--win-accent-rgb), 0.72)"
                  : "0 0 6px rgba(var(--win-accent-rgb), 0.45)",
                opacity: app.focused ? 1 : 0.78,
              }}
            />
          )}
        </AnimatePresence>
      </motion.button>

      {/* Sleek floating glass tooltip below bar */}
      <AnimatePresence>
        {hovered && (
          <motion.div
            initial={{ opacity: 0, y: -4, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -3, scale: 0.97 }}
            transition={TOOLTIP_SPRING}
            className="liquid-glass-tooltip pointer-events-none absolute top-[34px] left-1/2 z-50 -translate-x-1/2 whitespace-nowrap rounded-lg px-2.5 py-1 text-[11px] font-medium tracking-[-0.01em]"
          >
            {app.name}
          </motion.div>
        )}
      </AnimatePresence>
    </motion.div>
  );
}

export default AppIcon;
