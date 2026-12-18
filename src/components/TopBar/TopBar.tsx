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

export const TOP_BAR_HEIGHT = 32;
const TOP_BRIDGE_Y = 1.5;
const SCOOP_FLARE = 14;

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
 * Builds the closed SVG silhouette path for the single connected 40px TopBar
 * with a smooth, anti-aliased inward-curved concave scoop in the dead center.
 */
function buildTopBarFillPath(width: number, cutoutWidth: number): string {
  const w = Math.max(320, width);
  const h = TOP_BAR_HEIGHT;
  const cx = w / 2;
  const r = Math.max(64, Math.min(cutoutWidth / 2, w * 0.36));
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
    `C ${(cx + r + 6.5).toFixed(2)} ${h} ${(cx + r + 1.5).toFixed(2)} ${(midY + 8.2).toFixed(2)} ${(cx + r).toFixed(2)} ${midY.toFixed(2)}`,
    `C ${(cx + r - 1.5).toFixed(2)} ${(midY - 8.2).toFixed(2)} ${(cx + r - 6.5).toFixed(2)} ${topY} ${rxIn.toFixed(2)} ${topY}`,
    `L ${lxIn.toFixed(2)} ${topY}`,
    `C ${(cx - r + 6.5).toFixed(2)} ${topY} ${(cx - r + 1.5).toFixed(2)} ${(midY - 8.2).toFixed(2)} ${(cx - r).toFixed(2)} ${midY.toFixed(2)}`,
    `C ${(cx - r - 1.5).toFixed(2)} ${(midY + 8.2).toFixed(2)} ${(cx - r - 6.5).toFixed(2)} ${h} ${lxOut.toFixed(2)} ${h}`,
    `L 0 ${h}`,
    `Z`,
  ].join(" ");
}

/**
 * Builds the open specular rim stroke path tracing the bottom edge and the
 * smooth inward-curved concave cutout.
 */
function buildTopBarRimPath(width: number, cutoutWidth: number): string {
  const w = Math.max(320, width);
  const yBot = TOP_BAR_HEIGHT - 0.65;
  const yTop = TOP_BRIDGE_Y + 0.5;
  const cx = w / 2;
  const r = Math.max(64, Math.min(cutoutWidth / 2, w * 0.36));
  const flare = SCOOP_FLARE;
  const midY = (yTop + yBot) / 2;

  const rxOut = cx + r + flare;
  const rxIn = cx + r - flare;
  const lxOut = cx - r - flare;
  const lxIn = cx - r + flare;

  return [
    `M 0 ${yBot.toFixed(2)}`,
    `L ${lxOut.toFixed(2)} ${yBot.toFixed(2)}`,
    `C ${(cx - r - 6.5).toFixed(2)} ${yBot.toFixed(2)} ${(cx - r - 1.5).toFixed(2)} ${(midY + 8.2).toFixed(2)} ${(cx - r).toFixed(2)} ${midY.toFixed(2)}`,
    `C ${(cx - r + 1.5).toFixed(2)} ${(midY - 8.2).toFixed(2)} ${(cx - r + 6.5).toFixed(2)} ${yTop.toFixed(2)} ${lxIn.toFixed(2)} ${yTop.toFixed(2)}`,
    `L ${rxIn.toFixed(2)} ${yTop.toFixed(2)}`,
    `C ${(cx + r - 6.5).toFixed(2)} ${yTop.toFixed(2)} ${(cx + r - 1.5).toFixed(2)} ${(midY - 8.2).toFixed(2)} ${(cx + r).toFixed(2)} ${midY.toFixed(2)}`,
    `C ${(cx + r + 1.5).toFixed(2)} ${(midY + 8.2).toFixed(2)} ${(cx + r + 6.5).toFixed(2)} ${yBot.toFixed(2)} ${rxOut.toFixed(2)} ${yBot.toFixed(2)}`,
    `L ${w.toFixed(2)} ${yBot.toFixed(2)}`,
  ].join(" ");
}

interface ContextMenuState {
  app: AppItem;
  anchorX: number;
}

/**
 * Full-width connected 40px Liquid Glass Top Bar with a spring-animated inward-curved
 * concave center cutout (`Sync & Drop`), Start button on far-left, mirror-symmetrical
 * Left/Right pinned wings hugging the center cutout, frosted divider, and running unpinned apps.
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
    typeof window !== "undefined" ? window.innerWidth : 1536,
  );
  const barWidthRef = useRef(barWidth);
  barWidthRef.current = barWidth;

  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);

  // Emil Kowalski physical spring driving cutout width & mirrored Left/Right wing spacing
  const smoothCutoutWidth = useSpring(cutoutWidth, CUTOUT_SPRING);
  const leftWingRightPos = useTransform(
    smoothCutoutWidth,
    (latest) => Math.round(barWidth / 2 + latest / 2 + 18),
  );
  const rightWingLeftPos = useTransform(
    smoothCutoutWidth,
    (latest) => Math.round(barWidth / 2 + latest / 2 + 18),
  );

  useEffect(() => {
    smoothCutoutWidth.set(cutoutWidth);
  }, [cutoutWidth, smoothCutoutWidth]);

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

  useLayoutEffect(() => {
    applyCutoutGeometry(barWidth, smoothCutoutWidth.get());
  }, [applyCutoutGeometry, barWidth, smoothCutoutWidth]);

  useMotionValueEvent(smoothCutoutWidth, "change", (latest) => {
    applyCutoutGeometry(barWidthRef.current, latest);
  });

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
      y: TOP_BAR_HEIGHT,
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

  const leftEdgeStart = config.showStartButton ? 52 : 12;

  return (
    <header
      ref={headerRef}
      data-glass-theme={isDarkGlass ? "dark" : "light"}
      data-cutout-width={Math.round(cutoutWidth)}
      className={cn(
        "relative h-[32px] w-full overflow-visible select-none",
        className,
      )}
    >
      {/* Layer 0: Soft curved ambient drop-shadow */}
      <svg
        width={barWidth}
        height={TOP_BAR_HEIGHT + 20}
        viewBox={`0 0 ${barWidth} ${TOP_BAR_HEIGHT + 20}`}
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
              dy="4"
              stdDeviation="6"
              floodColor={
                isDarkGlass ? "rgba(0, 0, 0, 0.52)" : "rgba(15, 23, 42, 0.14)"
              }
            />
          </filter>
        </defs>
        <path
          ref={shadowPathRef}
          fill={isDarkGlass ? "rgba(10, 12, 18, 0.28)" : "rgba(255, 255, 255, 0.20)"}
        />
      </svg>

      {/* Layer 1: Clipped Frosted Liquid Glass Surface */}
      <div
        ref={backdropRef}
        aria-hidden="true"
        className="liquid-glass-bar-fill pointer-events-auto absolute top-0 left-0 z-10 h-[32px] w-full"
      />

      {/* Layer 2: Crisp Anti-Aliased Liquid Glass Fresnel Rim Tracing Top, Bottom & Concave Scoop */}
      <svg
        width={barWidth}
        height={TOP_BAR_HEIGHT}
        viewBox={`0 0 ${barWidth} ${TOP_BAR_HEIGHT}`}
        aria-hidden="true"
        className="pointer-events-none absolute top-0 left-0 z-20"
      >
        <defs>
          <linearGradient id="liquid-rim-gradient" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stopColor={isDarkGlass ? "rgba(255,255,255,0.16)" : "rgba(255,255,255,0.72)"} />
            <stop offset="32%" stopColor={isDarkGlass ? "rgba(255,255,255,0.26)" : "rgba(255,255,255,0.88)"} />
            <stop offset="50%" stopColor={isDarkGlass ? "rgba(255,255,255,0.48)" : "rgba(255,255,255,0.98)"} />
            <stop offset="68%" stopColor={isDarkGlass ? "rgba(255,255,255,0.26)" : "rgba(255,255,255,0.88)"} />
            <stop offset="100%" stopColor={isDarkGlass ? "rgba(255,255,255,0.16)" : "rgba(255,255,255,0.72)"} />
          </linearGradient>
          <linearGradient id="liquid-top-specular" x1="0%" y1="0%" x2="100%" y2="0%">
            <stop offset="0%" stopColor={isDarkGlass ? "rgba(255,255,255,0.18)" : "rgba(255,255,255,0.75)"} />
            <stop offset="50%" stopColor={isDarkGlass ? "rgba(255,255,255,0.52)" : "rgba(255,255,255,1.0)"} />
            <stop offset="100%" stopColor={isDarkGlass ? "rgba(255,255,255,0.18)" : "rgba(255,255,255,0.75)"} />
          </linearGradient>
        </defs>
        <line
          x1="0"
          y1="0.5"
          x2={barWidth}
          y2="0.5"
          stroke="url(#liquid-top-specular)"
          strokeWidth="1"
        />
        <path
          ref={outerRimPathRef}
          fill="none"
          stroke="var(--glass-rim-outer)"
          strokeWidth="1.5"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <path
          ref={innerRimPathRef}
          fill="none"
          stroke="url(#liquid-rim-gradient)"
          strokeWidth="1.1"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </svg>

      {/* Layer 3A-Start: Far-Left Windows Start Button */}
      {config.showStartButton && (
        <div className="pointer-events-auto absolute top-0 left-2 z-30 flex h-[32px] items-center gap-1.5">
          <StartButton />
          <span
            aria-hidden="true"
            className="glass-wing-divider shrink-0 opacity-70"
          />
        </div>
      )}

      {/* Layer 3A: Left Pinned Wing (mirrored right-aligned toward center cutout) */}
      <motion.div
        style={{
          left: leftEdgeStart,
          right: leftWingRightPos,
        }}
        className="pointer-events-auto absolute top-0 z-30 flex h-[32px] items-center justify-end overflow-x-auto overflow-y-visible [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        <nav
          aria-label="Left Pinned Applications"
          className="flex shrink-0 items-center gap-[3px]"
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
      </motion.div>

      {/* Layer 3B: Center Dynamic Island Notch Slot */}
      <div className="pointer-events-none absolute top-[3px] left-1/2 z-40 flex -translate-x-1/2 justify-center overflow-visible">
        <div className="pointer-events-auto">{children}</div>
      </div>

      {/* Layer 3C: Right Wing (mirrored left-aligned outward from center cutout) */}
      <motion.div
        style={{
          left: rightWingLeftPos,
          right: 10,
        }}
        className="pointer-events-auto absolute top-0 z-30 flex h-[32px] items-center justify-start gap-[3px] overflow-x-auto overflow-y-visible [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
      >
        <nav
          aria-label="Right Pinned Applications"
          className="flex shrink-0 items-center gap-[3px]"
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
              className="glass-wing-divider mx-1 shrink-0"
            />
          )}
        </AnimatePresence>

        <nav
          aria-label="Running Unpinned Applications"
          className="flex shrink-0 items-center gap-[3px]"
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
