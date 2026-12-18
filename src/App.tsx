import { useCallback, useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  CheckCircle2,
  Code2,
  Eye,
  EyeOff,
  Layers,
  Moon,
  Music,
  SlidersHorizontal,
  Sparkles,
  Sun,
  TriangleAlert,
  X,
} from "lucide-react";

import { Notch, type NotchProps } from "./components/Notch";
import { TOP_BAR_HEIGHT, TopBar } from "./components/TopBar";
import { cn } from "./lib/cn";
import {
  IPC_EVENTS,
  ipc,
  isTauriRuntime,
  listenIpcEvent,
  mockStore,
  type AgentAlertPayload,
  type AppConfig,
  type AppsState,
  type CodingAgent,
  type HitRect,
  type MediaState,
  type SystemStatus,
  type ThemeState,
} from "./types/ipc";

const DEFAULT_CUTOUT_WIDTH = 200;
const DEFAULT_PILL_WIDTH = 176;
const EXPANDED_CARD_HIT_WIDTH = 440;

const EMPTY_APPS: AppsState = {
  leftPinned: [],
  rightPinned: [],
  unpinnedRunning: [],
};

const DEFAULT_SYSTEM: SystemStatus = {
  wifiConnected: false,
  wifiSsid: "",
  wifiBars: 0,
  bluetoothEnabled: false,
  batteryPercent: 100,
  batteryCharging: false,
  batteryPresent: false,
  volumePercent: 50,
  volumeMuted: false,
  micMuted: false,
  fullscreenActive: false,
};

const DEFAULT_THEME: ThemeState = {
  isDark: false,
  accentHex: "#0078D4",
  accentRgb: [0, 120, 212],
  glassMode: "light-locked",
};

const EMPTY_MEDIA: MediaState = {
  playing: false,
  hasSession: false,
  title: "",
  artist: "",
};

const DEFAULT_CONFIG: AppConfig = {
  glassMode: "light-locked",
  hideNativeTaskbar: true,
  showStartButton: true,
  finishGlowEnabled: true,
  leftPinned: [],
  rightPinned: [],
};

const FULLSCREEN_SPRING = {
  type: "spring" as const,
  stiffness: 460,
  damping: 36,
  mass: 0.85,
};

const DRAWER_SPRING = {
  type: "spring" as const,
  stiffness: 500,
  damping: 36,
  mass: 0.8,
};

/**
 * Browser-only discreet preview drawer for testing all Notch & TopBar states.
 * Never rendered inside the real Tauri Windows desktop runtime.
 */
function BrowserPreviewDrawer({
  isDarkGlass,
  fullscreenActive,
  theme,
  config,
  onConfigChange,
}: {
  isDarkGlass: boolean;
  fullscreenActive: boolean;
  theme: ThemeState;
  config: AppConfig;
  onConfigChange: (next: AppConfig) => void;
}) {
  const [open, setOpen] = useState(false);

  const setMusicPlaying = useCallback(async (shouldPlay: boolean) => {
    const current = await ipc.getMediaState();
    if (current.playing !== shouldPlay) {
      await ipc.mediaPlayPause();
    }
  }, []);

  const handleRestMode = async () => {
    await setMusicPlaying(false);
    await ipc.simulateAgentState("antigravity", "idle", "Waiting for next task");
    await ipc.simulateAgentState("opencode", "idle", "Ready for next workspace command");
  };

  const handleMusicOnlyPeek = async () => {
    await setMusicPlaying(true);
    await ipc.simulateAgentState("antigravity", "idle", "Waiting for next task");
    await ipc.simulateAgentState("opencode", "idle", "Ready for next workspace command");
  };

  const handleCodingOnlyPeek = async () => {
    await setMusicPlaying(false);
    await ipc.simulateAgentState(
      "antigravity",
      "working",
      "Refactoring Win32 acrylic glass backdrop & hit-testing",
    );
    await ipc.simulateAgentState("opencode", "idle", "Ready for next workspace command");
  };

  const handleMultiTaskRest = async () => {
    await setMusicPlaying(true);
    await ipc.simulateAgentState(
      "antigravity",
      "working",
      "Refactoring Win32 acrylic glass backdrop & hit-testing",
    );
    await ipc.simulateAgentState(
      "opencode",
      "working",
      "Running Vitest & Rust IPC verification suite",
    );
  };

  const handleTriggerFinishGlow = async () => {
    await ipc.simulateAgentState(
      "antigravity",
      "done",
      "Build & verification suite passed",
    );
  };

  const handleTriggerNeedsInputGlow = async () => {
    await ipc.simulateAgentState(
      "opencode",
      "needs_input",
      "Approve database migration plan",
    );
  };

  const handleToggleGlassTheme = async () => {
    const nextDark = !isDarkGlass;
    const nextGlassMode = nextDark ? "auto-windows" : "light-locked";
    const nextConfig: AppConfig = {
      ...config,
      glassMode: nextGlassMode,
    };
    const saved = await ipc.updateConfig(nextConfig);
    onConfigChange(saved);
    mockStore.emit(IPC_EVENTS.THEME_UPDATED, {
      ...theme,
      isDark: nextDark,
      glassMode: nextGlassMode,
    });
  };

  const handleToggleFullscreen = () => {
    mockStore.setFullscreenPreview(!fullscreenActive);
  };

  const actionBtnClass = cn(
    "glass-focus-ring flex w-full cursor-pointer items-center gap-2 rounded-[10px] px-2.5 py-1.5 text-left text-[11.5px] font-medium",
    "text-[var(--glass-text)] transition-colors duration-150",
    "hover:bg-[var(--glass-hover)] active:bg-[var(--glass-active)]",
  );

  return (
    <div className="pointer-events-auto fixed right-4 bottom-4 z-50 flex flex-col items-end gap-2">
      <AnimatePresence>
        {open && (
          <motion.section
            aria-label="Preview Controls"
            initial={{ opacity: 0, y: 10, scale: 0.95 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 8, scale: 0.96 }}
            transition={DRAWER_SPRING}
            className="liquid-glass-menu w-[244px] rounded-[16px] p-2.5"
          >
            <div className="mb-1.5 flex items-center justify-between px-1.5">
              <span className="text-[11px] font-semibold tracking-[0.02em] text-[var(--glass-text-secondary)] uppercase">
                Preview Controls
              </span>
              <button
                type="button"
                aria-label="Close Preview Controls"
                onClick={() => setOpen(false)}
                className="flex h-5 w-5 cursor-pointer items-center justify-center rounded-md text-[var(--glass-text-muted)] transition-colors hover:bg-[var(--glass-hover)] hover:text-[var(--glass-text)]"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>

            <div className="mb-1.5 h-[1px] bg-[var(--glass-divider)] opacity-70" />

            <div className="flex flex-col gap-0.5">
              <button
                type="button"
                data-preview-action="rest"
                onClick={() => void handleRestMode()}
                className={actionBtnClass}
              >
                <Sparkles className="h-3.5 w-3.5 text-sky-500" />
                <span>Rest Mode</span>
              </button>

              <button
                type="button"
                data-preview-action="peek-music"
                onClick={() => void handleMusicOnlyPeek()}
                className={actionBtnClass}
              >
                <Music className="h-3.5 w-3.5 text-emerald-500" />
                <span>Music-Only Auto-Peek</span>
              </button>

              <button
                type="button"
                data-preview-action="peek-coding"
                onClick={() => void handleCodingOnlyPeek()}
                className={actionBtnClass}
              >
                <Code2 className="h-3.5 w-3.5 text-indigo-500" />
                <span>Vibe-Coding-Only Peek</span>
              </button>

              <button
                type="button"
                data-preview-action="multi-task"
                onClick={() => void handleMultiTaskRest()}
                className={actionBtnClass}
              >
                <Layers className="h-3.5 w-3.5 text-violet-500" />
                <span>2+ Tasks (Calm Rest)</span>
              </button>

              <div className="my-1 h-[1px] bg-[var(--glass-divider)] opacity-60" />

              <button
                type="button"
                data-preview-action="alert-done"
                onClick={() => void handleTriggerFinishGlow()}
                className={actionBtnClass}
              >
                <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />
                <span>Trigger 2s Finish Glow</span>
              </button>

              <button
                type="button"
                data-preview-action="alert-needs-input"
                onClick={() => void handleTriggerNeedsInputGlow()}
                className={actionBtnClass}
              >
                <TriangleAlert className="h-3.5 w-3.5 text-amber-500" />
                <span>Trigger Needs-Input Glow</span>
              </button>

              <div className="my-1 h-[1px] bg-[var(--glass-divider)] opacity-60" />

              <button
                type="button"
                data-preview-action="toggle-theme"
                onClick={() => void handleToggleGlassTheme()}
                className={actionBtnClass}
              >
                {isDarkGlass ? (
                  <Sun className="h-3.5 w-3.5 text-amber-400" />
                ) : (
                  <Moon className="h-3.5 w-3.5 text-slate-600" />
                )}
                <span>
                  {isDarkGlass ? "Switch to Light Glass" : "Switch to Dark Glass"}
                </span>
              </button>

              <button
                type="button"
                data-preview-action="toggle-fullscreen"
                onClick={handleToggleFullscreen}
                className={actionBtnClass}
              >
                {fullscreenActive ? (
                  <Eye className="h-3.5 w-3.5 text-sky-500" />
                ) : (
                  <EyeOff className="h-3.5 w-3.5 text-slate-500" />
                )}
                <span>
                  {fullscreenActive ? "Exit Fullscreen Glide" : "Toggle Fullscreen Glide"}
                </span>
              </button>
            </div>
          </motion.section>
        )}
      </AnimatePresence>

      <motion.button
        type="button"
        data-preview-toggle="true"
        aria-expanded={open}
        onClick={() => setOpen((prev) => !prev)}
        whileHover={{ scale: 1.04, y: -1 }}
        whileTap={{ scale: 0.96 }}
        transition={DRAWER_SPRING}
        className="liquid-glass-pill glass-focus-ring flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1.5 text-[11.5px] font-medium text-[var(--glass-text)]"
      >
        <SlidersHorizontal className="h-3.5 w-3.5 text-[var(--win-accent)]" />
        <span>Preview</span>
      </motion.button>
    </div>
  );
}

export function App() {
  const inTauri = isTauriRuntime();

  const [apps, setApps] = useState<AppsState>(EMPTY_APPS);
  const [system, setSystem] = useState<SystemStatus>(DEFAULT_SYSTEM);
  const [theme, setTheme] = useState<ThemeState>(DEFAULT_THEME);
  const [media, setMedia] = useState<MediaState>(EMPTY_MEDIA);
  const [agents, setAgents] = useState<CodingAgent[]>([]);
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [latestAlert, setLatestAlert] = useState<AgentAlertPayload | null>(null);

  const [cutoutWidth, setCutoutWidth] = useState<number>(DEFAULT_CUTOUT_WIDTH);
  const [pillWidth, setPillWidth] = useState<number>(DEFAULT_PILL_WIDTH);
  const [expanded, setExpanded] = useState<boolean>(false);
  const [expandedCardHeight, setExpandedCardHeight] = useState<number>(256);
  const [contextMenuRect, setContextMenuRect] = useState<HitRect | null>(null);
  const [viewportWidth, setViewportWidth] = useState<number>(() =>
    typeof window !== "undefined" ? window.innerWidth : 1920,
  );

  const alertTimeoutRef = useRef<number | null>(null);

  // Track viewport width for accurate Tauri hit-test rects
  useEffect(() => {
    const handleResize = () => {
      setViewportWidth(window.innerWidth);
    };
    window.addEventListener("resize", handleResize);
    return () => window.removeEventListener("resize", handleResize);
  }, []);

  // Bootstrap initial state & subscribe to all 7 IPC events
  useEffect(() => {
    let mounted = true;
    const unlisteners: Array<() => void> = [];

    async function bootstrap() {
      const [
        initialApps,
        initialSystem,
        initialTheme,
        initialMedia,
        initialAgents,
        initialConfig,
      ] = await Promise.all([
        ipc.getAppsState(),
        ipc.getSystemStatus(),
        ipc.getThemeState(),
        ipc.getMediaState(),
        ipc.getCodingAgents(),
        ipc.getConfig(),
      ]);

      if (!mounted) return;
      setApps(initialApps);
      setSystem(initialSystem);
      setTheme(initialTheme);
      setMedia(initialMedia);
      setAgents(initialAgents);
      setConfig(initialConfig);

      const registrations = await Promise.all([
        listenIpcEvent(IPC_EVENTS.APPS_UPDATED, setApps),
        listenIpcEvent(IPC_EVENTS.SYSTEM_UPDATED, setSystem),
        listenIpcEvent(IPC_EVENTS.THEME_UPDATED, (nextTheme) => {
          setTheme(nextTheme);
          setConfig((prev) =>
            prev.glassMode === nextTheme.glassMode
              ? prev
              : { ...prev, glassMode: nextTheme.glassMode },
          );
        }),
        listenIpcEvent(IPC_EVENTS.MEDIA_UPDATED, setMedia),
        listenIpcEvent(IPC_EVENTS.AGENTS_UPDATED, setAgents),
        listenIpcEvent(IPC_EVENTS.AGENT_ALERT, (alert) => {
          setLatestAlert(alert);
          if (alertTimeoutRef.current !== null) {
            window.clearTimeout(alertTimeoutRef.current);
          }
          alertTimeoutRef.current = window.setTimeout(() => {
            setLatestAlert((curr) =>
              curr?.timestampMs === alert.timestampMs ? null : curr,
            );
            alertTimeoutRef.current = null;
          }, 2400);
        }),
        listenIpcEvent(IPC_EVENTS.FULLSCREEN_CHANGED, ({ fullscreenActive }) => {
          setSystem((prev) => ({ ...prev, fullscreenActive }));
        }),
      ]);

      if (!mounted) {
        registrations.forEach((fn) => fn());
      } else {
        unlisteners.push(...registrations);
      }
    }

    void bootstrap();

    return () => {
      mounted = false;
      if (alertTimeoutRef.current !== null) {
        window.clearTimeout(alertTimeoutRef.current);
      }
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  // Derived active glass theme: Dark ONLY when auto-windows AND Windows dark mode
  const isDarkGlass =
    config.glassMode === "auto-windows" && theme.isDark === true;
  const glassThemeAttr = isDarkGlass ? "dark" : "light";
  const accentRgbString = theme.accentRgb.join(", ");

  // Sync theme attribute & live Windows accent CSS variables to :root
  useEffect(() => {
    const root = document.documentElement;
    root.setAttribute("data-glass-theme", glassThemeAttr);
    root.style.setProperty("--win-accent", theme.accentHex);
    root.style.setProperty("--win-accent-rgb", accentRgbString);
    root.style.setProperty("--accent-hex", theme.accentHex);
    root.style.setProperty("--accent-rgb", accentRgbString);
  }, [accentRgbString, glassThemeAttr, theme.accentHex]);

  // Report accurate hit-test rectangles & expanded overlay height to Tauri backend
  useEffect(() => {
    if (system.fullscreenActive) {
      void ipc.setNotchExpandedBounds({
        expanded: false,
        windowHeight: TOP_BAR_HEIGHT,
        hitRects: [],
      });
      return;
    }

    const hitRects: HitRect[] = [
      { x: 0, y: 0, width: viewportWidth, height: TOP_BAR_HEIGHT },
    ];

    let targetHeight = TOP_BAR_HEIGHT;

    if (expanded) {
      const cardHeight = Math.max(200, Math.round(expandedCardHeight));
      const cardX = Math.max(
        0,
        Math.round(viewportWidth / 2 - EXPANDED_CARD_HIT_WIDTH / 2),
      );
      hitRects.push({
        x: cardX,
        y: TOP_BAR_HEIGHT,
        width: Math.min(EXPANDED_CARD_HIT_WIDTH, viewportWidth),
        height: cardHeight,
      });
      targetHeight = Math.max(targetHeight, TOP_BAR_HEIGHT + cardHeight + 24);
    }

    if (contextMenuRect) {
      hitRects.push(contextMenuRect);
      targetHeight = Math.max(
        targetHeight,
        contextMenuRect.y + contextMenuRect.height + 16,
      );
    }

    void ipc.setNotchExpandedBounds({
      expanded: expanded || contextMenuRect !== null,
      windowHeight: targetHeight,
      cutoutWidth,
      pillWidth,
      hitRects,
    });
  }, [
    contextMenuRect,
    cutoutWidth,
    expanded,
    expandedCardHeight,
    pillWidth,
    system.fullscreenActive,
    viewportWidth,
  ]);

  const handleCutoutWidthChange = useCallback(
    (widthPx: number, nextPillWidthPx?: number) => {
      if (Number.isFinite(widthPx) && widthPx > 0) {
        setCutoutWidth(widthPx);
      }
      if (
        nextPillWidthPx !== undefined &&
        Number.isFinite(nextPillWidthPx) &&
        nextPillWidthPx > 0
      ) {
        setPillWidth(nextPillWidthPx);
      }
    },
    [],
  );

  const handleExpandedChange = useCallback(
    (nextExpanded: boolean, cardHeightPx: number) => {
      setExpanded(nextExpanded);
      if (Number.isFinite(cardHeightPx) && cardHeightPx > 0) {
        setExpandedCardHeight(cardHeightPx);
      }
    },
    [],
  );

  const handleConfigChange = useCallback((next: AppConfig) => {
    setConfig(next);
    setTheme((prev) => ({ ...prev, glassMode: next.glassMode }));
  }, []);

  const notchProps: NotchProps = {
    system,
    media,
    agents,
    theme,
    config,
    latestAlert,
    onCutoutWidthChange: handleCutoutWidthChange,
    onExpandedChange: handleExpandedChange,
    onConfigChange: handleConfigChange,
  };

  return (
    <main
      data-glass-theme={glassThemeAttr}
      style={
        {
          "--win-accent": theme.accentHex,
          "--win-accent-rgb": accentRgbString,
          "--accent-hex": theme.accentHex,
          "--accent-rgb": accentRgbString,
        } as React.CSSProperties
      }
      className={cn(
        "relative h-full w-full overflow-hidden",
        inTauri
          ? "pointer-events-none bg-transparent"
          : isDarkGlass
            ? "preview-desktop-wallpaper-dark"
            : "preview-desktop-wallpaper-light",
      )}
    >
      {/* Smooth Fullscreen Glide wrapper for the entire TopBar + Notch */}
      <motion.div
        initial={false}
        animate={{
          y: system.fullscreenActive ? -64 : 0,
          opacity: system.fullscreenActive ? 0 : 1,
        }}
        transition={FULLSCREEN_SPRING}
        className="pointer-events-none relative w-full overflow-visible"
      >
        <TopBar
          apps={apps}
          config={config}
          theme={theme}
          cutoutWidth={cutoutWidth}
          onAppsChange={setApps}
          onContextMenuRectChange={setContextMenuRect}
        >
          <Notch {...notchProps} />
        </TopBar>
      </motion.div>

      {/* Browser Preview Convenience ONLY when running outside Tauri */}
      {!inTauri && (
        <BrowserPreviewDrawer
          isDarkGlass={isDarkGlass}
          fullscreenActive={system.fullscreenActive}
          theme={theme}
          config={config}
          onConfigChange={handleConfigChange}
        />
      )}
    </main>
  );
}

export default App;
