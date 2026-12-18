import { useEffect, useRef } from "react";
import { motion } from "motion/react";
import { ArrowLeftToLine, ArrowRightToLine, Pin, PinOff, X } from "lucide-react";

import type { AppItem, Wing } from "../../types/ipc";
import { cn } from "../../lib/cn";

export interface AppContextMenuProps {
  app: AppItem;
  anchorX: number;
  viewportWidth: number;
  onPinToWing: (app: AppItem, wing: Wing) => void;
  onUnpin: (app: AppItem) => void;
  onCloseWindow: (app: AppItem) => void;
  onDismiss: () => void;
}

const MENU_WIDTH = 204;

const MENU_SPRING = {
  type: "spring" as const,
  stiffness: 520,
  damping: 36,
  mass: 0.78,
};

/**
 * Sleek frosted Liquid Glass right-click context menu for TopBar app icons.
 */
export function AppContextMenu({
  app,
  anchorX,
  viewportWidth,
  onPinToWing,
  onUnpin,
  onCloseWindow,
  onDismiss,
}: AppContextMenuProps) {
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handlePointerDown = (e: PointerEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        onDismiss();
      }
    };
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onDismiss();
      }
    };

    window.addEventListener("pointerdown", handlePointerDown);
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("pointerdown", handlePointerDown);
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [onDismiss]);

  const clampedLeft = Math.max(
    10,
    Math.min(anchorX - MENU_WIDTH / 2, viewportWidth - MENU_WIDTH - 10),
  );

  const itemClass = cn(
    "glass-focus-ring flex w-full cursor-pointer items-center gap-2.5 rounded-[9px] px-2.5 py-1.5 text-left text-[12px] font-medium",
    "text-[var(--glass-text)] transition-colors duration-150",
    "hover:bg-[var(--glass-hover)] active:bg-[var(--glass-active)]",
  );

  return (
    <motion.div
      ref={menuRef}
      role="menu"
      aria-label={`${app.name} options`}
      initial={{ opacity: 0, y: -6, scale: 0.96 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      exit={{ opacity: 0, y: -4, scale: 0.97 }}
      transition={MENU_SPRING}
      style={{ left: clampedLeft, top: 38, width: MENU_WIDTH }}
      className="liquid-glass-menu pointer-events-auto fixed z-50 rounded-[14px] p-1.5"
    >
      {/* Header */}
      <div className="mb-1 flex items-center justify-between px-2.5 py-1">
        <span className="truncate text-[11px] font-semibold tracking-[-0.01em] text-[var(--glass-text-secondary)]">
          {app.name}
        </span>
        {app.running && (
          <span
            className="ml-2 h-1.5 w-1.5 shrink-0 rounded-full"
            style={{
              backgroundColor: "var(--win-accent)",
              boxShadow: "0 0 6px rgba(var(--win-accent-rgb), 0.7)",
            }}
          />
        )}
      </div>

      <div className="mb-1 h-[1px] w-full bg-[var(--glass-divider)] opacity-70" />

      {/* Pin / Wing Controls */}
      {!app.pinned ? (
        <>
          <button
            type="button"
            role="menuitem"
            className={itemClass}
            onClick={() => {
              onPinToWing(app, "left");
              onDismiss();
            }}
          >
            <Pin className="h-3.5 w-3.5 text-[var(--glass-text-muted)]" />
            <span>Pin to Left Wing</span>
          </button>
          <button
            type="button"
            role="menuitem"
            className={itemClass}
            onClick={() => {
              onPinToWing(app, "right");
              onDismiss();
            }}
          >
            <Pin className="h-3.5 w-3.5 text-[var(--glass-text-muted)]" />
            <span>Pin to Right Wing</span>
          </button>
        </>
      ) : (
        <>
          {app.wing === "right" ? (
            <button
              type="button"
              role="menuitem"
              className={itemClass}
              onClick={() => {
                onPinToWing(app, "left");
                onDismiss();
              }}
            >
              <ArrowLeftToLine className="h-3.5 w-3.5 text-[var(--glass-text-muted)]" />
              <span>Move to Left Wing</span>
            </button>
          ) : (
            <button
              type="button"
              role="menuitem"
              className={itemClass}
              onClick={() => {
                onPinToWing(app, "right");
                onDismiss();
              }}
            >
              <ArrowRightToLine className="h-3.5 w-3.5 text-[var(--glass-text-muted)]" />
              <span>Move to Right Wing</span>
            </button>
          )}
          <button
            type="button"
            role="menuitem"
            className={itemClass}
            onClick={() => {
              onUnpin(app);
              onDismiss();
            }}
          >
            <PinOff className="h-3.5 w-3.5 text-[var(--glass-text-muted)]" />
            <span>Unpin</span>
          </button>
        </>
      )}

      {/* Close Window (only if running with valid hwnd) */}
      {app.running && app.hwnd !== undefined && (
        <>
          <div className="my-1 h-[1px] w-full bg-[var(--glass-divider)] opacity-70" />
          <button
            type="button"
            role="menuitem"
            className={cn(
              itemClass,
              "text-rose-500 hover:bg-rose-500/12 active:bg-rose-500/18",
            )}
            onClick={() => {
              onCloseWindow(app);
              onDismiss();
            }}
          >
            <X className="h-3.5 w-3.5" />
            <span>Close Window</span>
          </button>
        </>
      )}
    </motion.div>
  );
}

export default AppContextMenu;
