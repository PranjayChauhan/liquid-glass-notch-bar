import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type MouseEvent,
  type ReactNode,
} from "react";
import {
  AnimatePresence,
  motion,
  useMotionValueEvent,
  useSpring,
  useTransform,
} from "motion/react";

import {
  ipc,
  type AppConfig,
  type AppItem,
  type AppsState,
  type HitRect,
  type ThemeState,
  type Wing,
} from "../../types/ipc";
import { cn } from "../../lib/cn";
import { AppContextMenu } from "./AppContextMenu";
import { AppIcon } from "./AppIcon";
import { StartButton } from "./StartButton";

export const TOP_BAR_HEIGHT = 48;
const TOP_BRIDGE_Y = 3.5;
const SCOOP_FLARE = 22;

export interface TopBarProps {
  apps: AppsState;
  config: AppConfig;
  theme: ThemeState;
  cutoutWidth: number;
  onAppsChange?: (next: AppsState) => void;
  onContextMenuRectChange?: (rect: HitRect | null) => void;
  children?: ReactNode;
  className?: string;
}

const CUTOUT_SPRING = {
  stiffness: 480,
  damping: 36,
  mass: 0.85,
};

const DIVIDER_SPRING = {
  type: "spring" as const,
  stiffness: 500,
  damping: 34,
  mass: 0.75,
};

/**
 * Builds the closed SVG silhouette path for the single connected 48px TopBar
 * with a smooth, anti-aliased inward-curved concave scoop in the dead center.
 */
function buildTopBarFillPath(width: number, cutoutWidth: number): string {
  const w = Math.max(320, width);
  const h = TOP_BAR_HEIGHT;
  const cx = w / 2;
  const r = Math.max(82, Math.min(cutoutWidth / 2, w * 0.36));
  const flare = SCOOP_FLARE;
  const topY = TOP_BRIDGE_Y;
  const midY = (topY + h) / 2;

  const rxOut = cx + r + flare;
  const rxIn = cx + r - flare;
  const lxOut = cx - r - flare;
  const lxIn = cx - r + flare;

  return [
    `M 0 0`,
    `L ${w.toFixed(2)} 0`,
    `L ${w.toFixed(2)} ${h}`,
    `L ${rxOut.toFixed(2)} ${h}`,
    `C ${(cx + r + 9).toFixed(2)} ${h} ${(cx + r + 2).toFixed(2)} ${(midY + 13).toFixed(2)} ${(cx + r).toFixed(2)} ${midY.toFixed(2)}`,
    `C ${(cx + r - 2).toFixed(2)} ${(midY - 13).toFixed(2)} ${(cx + r - 9).toFixed(2)} ${topY} ${rxIn.toFixed(2)} ${topY}`,
    `L ${lxIn.toFixed(2)} ${topY}`,
    `C ${(cx - r + 9).toFixed(2)} ${topY} ${(cx - r + 2).toFixed(2)} ${(midY - 13).toFixed(2)} ${(cx - r).toFixed(2)} ${midY.toFixed(2)}`,
    `C ${(cx - r - 2).toFixed(2)} ${(midY + 13).toFixed(2)} ${(cx - r - 9).toFixed(2)} ${h} ${lxOut.toFixed(2)} ${h}`,
    `L 0 ${h}`,
    `Z`,
  ].join(" ");
}

/**
 * Builds the open specular rim stroke path tracing the bottom edge and the
 * smooth inward-curved concave cutout (inset slightly so strokes stay sharp).
 */
function buildTopBarRimPath(width: number, cutoutWidth: number): string {
  const w = Math.max(320, width);
  const yBot = TOP_BAR_HEIGHT - 0.75;
  const yTop = TOP_BRIDGE_Y + 0.5;
  const cx = w / 2;
  const r = Math.max(82, Math.min(cutoutWidth / 2, w * 0.36));
  const flare = SCOOP_FLARE;
  const midY = (yTop + yBot) / 2;

  const rxOut = cx + r + flare;
  const rxIn = cx + r - flare;
  const lxOut = cx - r - flare;
  const lxIn = cx - r + flare;

  return [
    `M 0 ${yBot.toFixed(2)}`,
    `L ${lxOut.toFixed(2)} ${yBot.toFixed(2)}`,
    `C ${(cx - r - 9).toFixed(2)} ${yBot.toFixed(2)} ${(cx - r - 2).toFixed(2)} ${(midY + 13).toFixed(2)} ${(cx - r).toFixed(2)} ${midY.toFixed(2)}`,
    `C ${(cx - r + 2).toFixed(2)} ${(midY - 13).toFixed(2)} ${(cx - r + 9).toFixed(2)} ${yTop.toFixed(2)} ${lxIn.toFixed(2)} ${yTop.toFixed(2)}`,
    `L ${rxIn.toFixed(2)} ${yTop.toFixed(2)}`,
    `C ${(cx + r - 9).toFixed(2)} ${yTop.toFixed(2)} ${(cx + r - 2).toFixed(2)} ${(midY - 13).toFixed(2)} ${(cx + r).toFixed(2)} ${midY.toFixed(2)}`,
    `C ${(cx + r + 2).toFixed(2)} ${(midY + 13).toFixed(2)} ${(cx + r + 9).toFixed(2)} ${yBot.toFixed(2)} ${rxOut.toFixed(2)} ${yBot.toFixed(2)}`,
    `L ${w.toFixed(2)} ${yBot.toFixed(2)}`,
  ].join(" ");
}

interface ContextMenuState {
  app: AppItem;
  anchorX: number;
}

/**
 * Full-width connected Liquid Glass Top Bar with a spring-animated inward-curved
 * concave center cutout (`Sync & Drop`), Start button, Left/Right pinned wings,
 * frosted glass divider, and animated unpinned running apps.
 */
export function TopBar({
  apps,
  config,
  theme,
  cutoutWidth,
  onAppsChange,
  onContextMenuRectChange,
  children,
  className,
}: TopBarProps) {
  const headerRef = useRef<HTMLElement>(null);
  const backdropRef = useRef<HTMLDivElement>(null);
  const shadowPathRef = useRef<SVGPathElement>(null);
  const outerRimPathRef = useRef<SVGPathElement>(null);
  const innerRimPathRef = useRef<SVGPathElement>(null);

  const [barWidth, setBarWidth] = useState<number>(() =>
    typeof window !== "undefined" ? window.innerWidth : 1440,
  );
  const barWidthRef = useRef(barWidth);
  barWidthRef.current = barWidth;

  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);

  // Emil Kowalski physical spring driving cutout width & synced Right Wing offset
  const smoothCutoutWidth = useSpring(cutoutWidth, CUTOUT_SPRING);
  const rightWingOffsetX = useTransform(
    smoothCutoutWidth,
    (latest) => Math.round(latest / 2) + 30,
  );

  useEffect(() => {
    smoothCutoutWidth.set(cutoutWidth);
  }, [cutoutWidth, smoothCutoutWidth]);

  // Measure header width accurately for pixel-exact SVG paths & CSS clip-path
  useEffect(() => {
    const el = headerRef.current;
    if (!el) return;

    const updateWidth = () => {
      const next = Math.round(el.getBoundingClientRect().width);
      if (next > 0) {
        setBarWidth(next);
      }
    };

    updateWidth();

    if (typeof ResizeObserver !== "undefined") {
      const observer = new ResizeObserver(updateWidth);
      observer.observe(el);
      return () => observer.disconnect();
    }

    window.addEventListener("resize", updateWidth);
    return () => window.removeEventListener("resize", updateWidth);
  }, []);

  const applyCutoutGeometry = useCallback((w: number, cw: number) => {
    const fillPath = buildTopBarFillPath(w, cw);
    const rimPath = buildTopBarRimPath(w, cw);

    if (backdropRef.current) {
      backdropRef.current.style.clipPath = `path("${fillPath}")`;
    }
    if (shadowPathRef.current) {
      shadowPathRef.current.setAttribute("d", fillPath);
    }
    if (outerRimPathRef.current) {
      outerRimPathRef.current.setAttribute("d", rimPath);
    }
    if (innerRimPathRef.current) {
      innerRimPathRef.current.setAttribute("d", rimPath);
    }
  }, []);

  // Synchronously paint geometry before first frame and whenever barWidth changes
  useLayoutEffect(() => {
    applyCutoutGeometry(barWidth, smoothCutoutWidth.get());
  }, [applyCutoutGeometry, barWidth, smoothCutoutWidth]);

  // Update DOM geometry at 60/120fps directly from the spring without React re-renders
  useMotionValueEvent(smoothCutoutWidth, "change", (latest) => {
    applyCutoutGeometry(barWidthRef.current, latest);
  });

  // Notify parent of open context menu hit rect for Tauri click-through bounds
  useEffect(() => {
    if (!onContextMenuRectChange) return;
    if (!contextMenu) {
      onContextMenuRectChange(null);
      return;
    }
    const menuWidth = 204;
    const clampedLeft = Math.max(
      10,
      Math.min(contextMenu.anchorX - menuWidth / 2, barWidth - menuWidth - 10),
    );
    onContextMenuRectChange({
      x: Math.round(clampedLeft - 6),
      y: 48,
      width: menuWidth + 12,
      height: 196,
    });
  }, [barWidth, contextMenu, onContextMenuRectChange]);

  const handleLaunchApp = useCallback((app: AppItem) => {
    void ipc.launchOrFocusApp({
      appId: app.id,
      exePath: app.exePath,
      args: app.args,
      hwnd: app.hwnd,
    });
  }, []);

  const handleOpenContextMenu = useCallback(
    (event: MouseEvent<HTMLButtonElement>, app: AppItem) => {
      event.preventDefault();
      const rect = event.currentTarget.getBoundingClientRect();
      setContextMenu({
        app,
        anchorX: rect.left + rect.width / 2,
      });
    },
    [],
  );

  const handlePinToWing = useCallback(
    async (app: AppItem, wing: Wing) => {
      if (app.pinned && app.wing !== wing) {
        await ipc.unpinApp(app.id);
      }
      const next = await ipc.pinApp({
        id: app.id,
        name: app.name,
        exePath: app.exePath,
        args: app.args,
        iconDataUrl: app.iconDataUrl,
        wing,
      });
      onAppsChange?.(next);
    },
    [onAppsChange],
  );

  const handleUnpin = useCallback(
    async (app: AppItem) => {
      const next = await ipc.unpinApp(app.id);
      onAppsChange?.(next);
    },
    [onAppsChange],
  );

  const handleCloseWindow = useCallback((app: AppItem) => {
    if (app.hwnd !== undefined) {
      void ipc.closeAppWindow(app.hwnd);
    }
  }, []);

  const isDarkGlass =
    config.glassMode === "auto-windows" && theme.isDark === true;

  // Safe max-width bounds so wings never visually overlap the curved cutout
  const leftWingMaxWidth = Math.max(120, Math.floor(barWidth / 2 - cutoutWidth / 2 - 42));
  const rightWingMaxWidth = Math.max(120, Math.floor(barWidth / 2 - cutoutWidth / 2 - 44));

  return (
    <header
      ref={headerRef}
      data-glass-theme={isDarkGlass ? "dark" : "light"}
      data-cutout-width={Math.round(cutoutWidth)}
      className={cn(
        "relative h-[48px] w-full overflow-visible select-none",
        className,
      )}
    >
      {/* Layer 0: Soft curved ambient drop-shadow (sibling behind glass so backdrop-filter stays 100% crisp) */}
      <svg
        width={barWidth}
        height={TOP_BAR_HEIGHT + 24}
        viewBox={`0 0 ${barWidth} ${TOP_BAR_HEIGHT + 24}`}
        aria-hidden="true"
        className="pointer-events-none absolute top-0 left-0 z-0 overflow-visible"
      >
        <defs>
          <filter
            id="liquid-topbar-shadow"
            x="-4%"
            y="-10%"
            width="108%"
            height="190%"
          >
            <feDropShadow
              dx="0"
              dy="6"
              stdDeviation="7"
              floodColor={
                isDarkGlass ? "rgba(0, 0, 0, 0.55)" : "rgba(15, 23, 42, 0.16)"
              }
            />
          </filter>
        </defs>
        <path
          ref={shadowPathRef}
          fill={isDarkGlass ? "rgba(12, 16, 24, 0.35)" : "rgba(255, 255, 255, 0.25)"}
          filter="url(#liquid-topbar-shadow)"
        />
      </svg>

      {/* Layer 1: Clipped Frosted Liquid Glass Surface */}
      <div
        ref={backdropRef}
        aria-hidden="true"
        className="liquid-glass-bar-fill pointer-events-auto absolute top-0 left-0 z-10 h-[48px] w-full"
      />

      {/* Layer 2: Crisp Anti-Aliased Specular Rim Tracing Bottom Edge & Concave Cutout */}
      <svg
        width={barWidth}
        height={TOP_BAR_HEIGHT}
        viewBox={`0 0 ${barWidth} ${TOP_BAR_HEIGHT}`}
        aria-hidden="true"
        className="pointer-events-none absolute top-0 left-0 z-20"
      >
        {/* Top inner specular highlight */}
        <line
          x1="0"
          y1="0.5"
          x2={barWidth}
          y2="0.5"
          stroke="var(--glass-specular-top)"
          strokeWidth="1"
        />
        {/* Subtle outer hairline edge for definition on bright & dark wallpapers */}
        <path
          ref={outerRimPathRef}
          fill="none"
          stroke="var(--glass-rim-outer)"
          strokeWidth="1.5"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        {/* Crisp bright optical glass specular rim along bottom & curved concave scoop */}
        <path
          ref={innerRimPathRef}
          fill="none"
          stroke="var(--glass-rim-stroke)"
          strokeWidth="1.15"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </svg>

      {/* Layer 3A: Far-Left Start Button + Left Pinned Wing (fixed muscle-memory positions) */}
      <div
        style={{ maxWidth: leftWingMaxWidth }}
        className="pointer-events-auto absolute top-0 left-3 z-30 flex h-[48px] items-center gap-1"
      >
        {config.showStartButton && <StartButton />}

        {config.showStartButton && apps.leftPinned.length > 0 && (
          <span
            aria-hidden="true"
            className="glass-wing-divider mx-1 shrink-0 opacity-75"
          />
        )}

        <nav
          aria-label="Left Pinned Applications"
          className="flex items-center gap-1"
        >
          <AnimatePresence initial={false} mode="popLayout">
            {apps.leftPinned.map((app) => (
              <AppIcon
                key={app.id}
                app={app}
                onLaunch={handleLaunchApp}
                onContextMenu={handleOpenContextMenu}
              />
            ))}
          </AnimatePresence>
        </nav>
      </div>

      {/* Layer 3B: Center Dynamic Island Notch Slot (nestled cleanly inside the curved cutout) */}
      <div className="pointer-events-none absolute top-[6px] left-1/2 z-40 flex -translate-x-1/2 justify-center overflow-visible">
        <div className="pointer-events-auto">{children}</div>
      </div>

      {/* Layer 3C: Right Wing (Fixed Pinned Apps -> Frosted Divider -> Animated Unpinned Running Apps) */}
      <motion.div
        style={{ x: rightWingOffsetX, maxWidth: rightWingMaxWidth }}
        className="pointer-events-auto absolute top-0 left-1/2 z-30 flex h-[48px] items-center gap-1"
      >
        <nav
          aria-label="Right Pinned Applications"
          className="flex items-center gap-1"
        >
          <AnimatePresence initial={false} mode="popLayout">
            {apps.rightPinned.map((app) => (
              <AppIcon
                key={app.id}
                app={app}
                onLaunch={handleLaunchApp}
                onContextMenu={handleOpenContextMenu}
              />
            ))}
          </AnimatePresence>
        </nav>

        <AnimatePresence initial={false}>
          {apps.unpinnedRunning.length > 0 && (
            <motion.span
              key="unpinned-wing-divider"
              aria-hidden="true"
              initial={{ opacity: 0, scaleY: 0.4 }}
              animate={{ opacity: 1, scaleY: 1 }}
              exit={{ opacity: 0, scaleY: 0.4 }}
              transition={DIVIDER_SPRING}
              className="glass-wing-divider mx-1.5 shrink-0"
            />
          )}
        </AnimatePresence>

        <nav
          aria-label="Running Unpinned Applications"
          className="flex items-center gap-1"
        >
          <AnimatePresence initial={false} mode="popLayout">
            {apps.unpinnedRunning.map((app) => (
              <AppIcon
                key={app.id}
                app={app}
                onLaunch={handleLaunchApp}
                onContextMenu={handleOpenContextMenu}
              />
            ))}
          </AnimatePresence>
        </nav>
      </motion.div>

      {/* Layer 4: Floating Frosted Right-Click Context Menu */}
      <AnimatePresence>
        {contextMenu && (
          <AppContextMenu
            app={contextMenu.app}
            anchorX={contextMenu.anchorX}
            viewportWidth={barWidth}
            onPinToWing={(app, wing) => {
              void handlePinToWing(app, wing);
            }}
            onUnpin={(app) => {
              void handleUnpin(app);
            }}
            onCloseWindow={handleCloseWindow}
            onDismiss={() => setContextMenu(null)}
          />
        )}
      </AnimatePresence>
    </header>
  );
}

export default TopBar;
