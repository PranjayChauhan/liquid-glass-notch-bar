import { useCallback, useEffect, useRef, useState } from "react";
import useEmblaCarousel from "embla-carousel-react";
import { EmojiPicker } from "frimousse";
import {
  Check,
  ExternalLink,
  Moon,
  Music2,
  RefreshCw,
  Search,
  SlidersHorizontal,
  Sparkles,
  Sun,
  SunMoon,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";

import { cn } from "../../lib/cn";
import {
  ipc,
  type AppConfig,
  type CodingAgent,
  type MediaState,
  type SystemStatus,
  type ThemeState,
} from "../../types/ipc";
import { MusicPage } from "./MusicPage";
import { QuickToolsPage } from "./QuickToolsPage";
import type { ExpandedSubPanel, NotchPage } from "./useNotchState";
import { VibeCodingPage } from "./VibeCodingPage";

export interface ExpandedCardProps {
  system: SystemStatus;
  media: MediaState;
  agents: CodingAgent[];
  theme: ThemeState;
  config: AppConfig;
  isDarkGlass: boolean;
  activePage: NotchPage;
  onPageChange: (page: NotchPage) => void;
  subPanel: ExpandedSubPanel;
  onSubPanelChange: (panel: ExpandedSubPanel) => void;
  onConfigChange: (next: AppConfig) => void;
}

const PAGE_TABS: Array<{ id: NotchPage; label: string }> = [
  { id: 0, label: "Music" },
  { id: 1, label: "Vibe Coding" },
  { id: 2, label: "Quick Tools" },
];

function TabIcon({ id }: { id: NotchPage }) {
  if (id === 0) return <Music2 className="h-2.5 w-2.5" />;
  if (id === 1) return <Sparkles className="h-2.5 w-2.5" />;
  return <SlidersHorizontal className="h-2.5 w-2.5" />;
}

const WHEEL_COOLDOWN_MS = 280;

interface GlassToggleRowProps {
  label: string;
  description?: string;
  checked: boolean;
  accentHex: string;
  isDarkGlass: boolean;
  onToggle: () => void;
}

function GlassToggleRow({
  label,
  description,
  checked,
  accentHex,
  isDarkGlass,
  onToggle,
}: GlassToggleRowProps) {
  return (
    <button
      type="button"
      onClick={onToggle}
      role="switch"
      aria-checked={checked}
      className={cn(
        "flex w-full items-center justify-between gap-2 rounded-xl px-2 py-1.5 text-left transition-colors cursor-pointer",
        isDarkGlass ? "hover:bg-white/[0.07]" : "hover:bg-slate-900/[0.04]",
      )}
    >
      <div className="min-w-0">
        <div className="text-[11.5px] font-medium leading-tight text-[var(--glass-text)]">
          {label}
        </div>
        {description && (
          <div className="truncate text-[10px] text-[var(--glass-text-muted)]">
            {description}
          </div>
        )}
      </div>
      <span
        className={cn(
          "relative inline-flex h-[18px] w-[32px] shrink-0 items-center rounded-full p-[2px] transition-colors",
          !checked && (isDarkGlass ? "bg-white/18" : "bg-slate-900/18"),
        )}
        style={checked ? { backgroundColor: accentHex } : undefined}
      >
        <motion.span
          layout
          transition={{ type: "spring", stiffness: 560, damping: 34 }}
          className={cn(
            "h-[14px] w-[14px] rounded-full bg-white shadow-xs",
            checked ? "ml-auto" : "ml-0",
          )}
        />
      </span>
    </button>
  );
}

/**
 * Hover-expanded sliding card powered by embla-carousel-react:
 * - Supports trackpad two-finger horizontal swipe, mouse wheel scroll, pointer drag,
 *   AND clickable subtle top pill tabs / indicator dots.
 * - Hosts inline light-frosted Frimousse Emoji Picker and Background Tray & Settings drawer.
 */
export function ExpandedCard({
  system,
  media,
  agents,
  theme,
  config,
  isDarkGlass,
  activePage,
  onPageChange,
  subPanel,
  onSubPanelChange,
  onConfigChange,
}: ExpandedCardProps) {
  const [emblaRef, emblaApi] = useEmblaCarousel({
    startIndex: activePage,
    align: "start",
    containScroll: "trimSnaps",
    dragFree: false,
    duration: 20,
  });

  const lastWheelNavRef = useRef<number>(0);
  const [copiedEmoji, setCopiedEmoji] = useState<string | null>(null);
  const [syncingPins, setSyncingPins] = useState(false);
  const copiedTimerRef = useRef<number | null>(null);

  // Keep Embla synced when activePage changes programmatically (Smart Context First or Tab click)
  useEffect(() => {
    if (!emblaApi) return;
    if (emblaApi.selectedScrollSnap() !== activePage) {
      emblaApi.scrollTo(activePage);
    }
  }, [emblaApi, activePage]);

  // Listen for user swipe/drag selection changes from Embla
  useEffect(() => {
    if (!emblaApi) return;
    const handleSelect = () => {
      const idx = emblaApi.selectedScrollSnap();
      if (idx === 0 || idx === 1 || idx === 2) {
        onPageChange(idx);
        if (idx !== 2 && subPanel !== "none") {
          onSubPanelChange("none");
        }
      }
    };
    emblaApi.on("select", handleSelect);
    return () => {
      emblaApi.off("select", handleSelect);
    };
  }, [emblaApi, onPageChange, subPanel, onSubPanelChange]);

  useEffect(() => {
    return () => {
      if (copiedTimerRef.current !== null) {
        window.clearTimeout(copiedTimerRef.current);
      }
    };
  }, []);

  const handleSelectTab = useCallback(
    (page: NotchPage) => {
      onPageChange(page);
      if (page !== 2 && subPanel !== "none") {
        onSubPanelChange("none");
      }
      emblaApi?.scrollTo(page);
    },
    [emblaApi, onPageChange, subPanel, onSubPanelChange],
  );

  // Trackpad two-finger horizontal swipe & mouse wheel paging over the carousel
  const handleCarouselWheel = useCallback(
    (event: React.WheelEvent<HTMLDivElement>) => {
      if (!emblaApi) return;

      const absX = Math.abs(event.deltaX);
      const absY = Math.abs(event.deltaY);

      // Respect vertical scrolling inside scrollable children (e.g. agent list)
      if (absY > absX) {
        const scrollable = (event.target as HTMLElement | null)?.closest<HTMLElement>(
          '[data-notch-scroll-vertical="true"]',
        );
        if (scrollable && scrollable.scrollHeight > scrollable.clientHeight + 2) {
          return;
        }
      }

      const delta = absX >= absY ? event.deltaX : event.deltaY;
      if (Math.abs(delta) < 12) return;

      const now = Date.now();
      if (now - lastWheelNavRef.current < WHEEL_COOLDOWN_MS) {
        return;
      }

      if (delta > 0 && emblaApi.canScrollNext()) {
        lastWheelNavRef.current = now;
        emblaApi.scrollNext();
      } else if (delta < 0 && emblaApi.canScrollPrev()) {
        lastWheelNavRef.current = now;
        emblaApi.scrollPrev();
      }
    },
    [emblaApi],
  );

  const handleEmojiSelect = useCallback((emoji: string) => {
    void navigator.clipboard?.writeText(emoji).catch(() => {});
    setCopiedEmoji(emoji);
    if (copiedTimerRef.current !== null) {
      window.clearTimeout(copiedTimerRef.current);
    }
    copiedTimerRef.current = window.setTimeout(() => {
      copiedTimerRef.current = null;
      setCopiedEmoji(null);
    }, 1500);
  }, []);

  const applyConfigPatch = useCallback(
    async (patch: Partial<AppConfig>) => {
      const next: AppConfig = { ...config, ...patch };
      onConfigChange(next);
      try {
        const persisted = await ipc.updateConfig(next);
        onConfigChange(persisted);
      } catch {
        // Optimistic update already applied
      }
    },
    [config, onConfigChange],
  );

  const accentHex = theme.accentHex || "#0078D4";

  return (
    <div className="flex h-full w-full flex-col select-none">
      {/* Top Pill Tabs + Indicator Dots */}
      <div className="flex items-center justify-between px-3.5 pt-2.5 pb-1">
        <div
          className={cn(
            "inline-flex items-center gap-0.5 rounded-full border p-[2.5px]",
            isDarkGlass
              ? "border-white/10 bg-white/[0.06]"
              : "border-white/80 bg-white/55 shadow-[inset_0_1px_0_rgba(255,255,255,0.85)]",
          )}
          role="tablist"
          aria-label="Notch pages"
        >
          {PAGE_TABS.map((tab) => {
            const isActive = activePage === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                role="tab"
                aria-selected={isActive}
                onClick={() => handleSelectTab(tab.id)}
                className={cn(
                  "relative rounded-full px-2.5 py-[3.5px] text-[11px] font-medium leading-none transition-colors cursor-pointer",
                  isActive
                    ? "text-[var(--glass-text)]"
                    : "text-[var(--glass-text-muted)] hover:text-[var(--glass-text)]",
                )}
              >
                {isActive && (
                  <motion.span
                    layoutId="notch-active-tab"
                    transition={{ type: "spring", stiffness: 520, damping: 36 }}
                    className={cn(
                      "absolute inset-0 rounded-full",
                      isDarkGlass
                        ? "bg-white/16 shadow-xs"
                        : "bg-white/92 shadow-[0_1px_4px_rgba(15,23,42,0.08)]",
                    )}
                  />
                )}
                <span className="relative z-10 inline-flex items-center gap-1">
                  <TabIcon id={tab.id} />
                  {tab.label}
                </span>
              </button>
            );
          })}
        </div>

        {/* Subtle clickable page indicator dots + 1-click Light/Dark Glass switch */}
        <div
          className="flex items-center gap-2 pr-0.5"
          aria-label="Page indicators"
        >
          <div className="flex items-center gap-1">
            {PAGE_TABS.map((tab) => {
              const isActive = activePage === tab.id;
              return (
                <button
                  key={`dot-${tab.id}`}
                  type="button"
                  onClick={() => handleSelectTab(tab.id)}
                  aria-label={`Go to ${tab.label}`}
                  className="p-0.5 cursor-pointer"
                >
                  <motion.span
                    animate={{
                      width: isActive ? 14 : 5,
                      opacity: isActive ? 0.92 : 0.3,
                    }}
                    transition={{ type: "spring", stiffness: 500, damping: 34 }}
                    className="block h-[5px] rounded-full"
                    style={{
                      backgroundColor: isActive
                        ? accentHex
                        : "var(--glass-text)",
                    }}
                  />
                </button>
              );
            })}
          </div>

          <button
            type="button"
            onClick={() =>
              void applyConfigPatch({
                glassMode:
                  config.glassMode === "light-locked"
                    ? "auto-windows"
                    : "light-locked",
              })
            }
            aria-label={
              isDarkGlass ? "Switch to Light Frosted Glass" : "Match Windows Dark Glass"
            }
            title={
              isDarkGlass ? "Switch to Light Frosted Glass" : "Match Windows Theme"
            }
            className={cn(
              "flex h-6 w-6 items-center justify-center rounded-full border transition-colors cursor-pointer",
              isDarkGlass
                ? "border-white/12 bg-white/[0.08] text-amber-300 hover:bg-white/[0.15]"
                : "border-white/85 bg-white/75 text-slate-600 hover:bg-white shadow-2xs",
            )}
          >
            {isDarkGlass ? (
              <Sun className="h-3 w-3" />
            ) : (
              <Moon className="h-3 w-3" />
            )}
          </button>
        </div>
      </div>

      {/* Horizontal Sliding Carousel Viewport (Embla) */}
      <div
        ref={emblaRef}
        onWheel={handleCarouselWheel}
        className="w-full overflow-hidden touch-pan-y"
      >
        <div className="flex">
          <div className="min-w-0 shrink-0 grow-0 basis-full">
            <MusicPage media={media} theme={theme} isDarkGlass={isDarkGlass} />
          </div>
          <div className="min-w-0 shrink-0 grow-0 basis-full">
            <VibeCodingPage agents={agents} isDarkGlass={isDarkGlass} />
          </div>
          <div className="min-w-0 shrink-0 grow-0 basis-full">
            <QuickToolsPage
              system={system}
              theme={theme}
              isDarkGlass={isDarkGlass}
              subPanel={subPanel}
              onToggleSubPanel={onSubPanelChange}
            />
          </div>
        </div>
      </div>

      {/* Inline Expandable Sub-Panel: Frimousse Emoji Picker OR Background Tray & Settings */}
      <AnimatePresence initial={false} mode="wait">
        {subPanel === "emoji" && (
          <motion.div
            key="subpanel-emoji"
            initial={{ opacity: 0, y: -6, filter: "blur(3px)" }}
            animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
            exit={{ opacity: 0, y: -6, filter: "blur(3px)" }}
            transition={{ duration: 0.16, ease: "easeOut" }}
            className="mx-3 mb-2.5 flex h-[132px] flex-col overflow-hidden rounded-2xl border px-2.5 py-2"
            style={{
              borderColor: isDarkGlass
                ? "rgba(255,255,255,0.12)"
                : "rgba(255,255,255,0.85)",
              backgroundColor: isDarkGlass
                ? "rgba(15, 23, 42, 0.45)"
                : "rgba(255, 255, 255, 0.72)",
            }}
            onPointerDown={(e) => e.stopPropagation()}
          >
            <EmojiPicker.Root
              columns={10}
              onEmojiSelect={({ emoji }) => handleEmojiSelect(emoji)}
              className="flex h-full w-full flex-col gap-1.5"
            >
              {/* Search Header + Copied Toast + Close */}
              <div className="flex items-center gap-1.5">
                <div
                  className={cn(
                    "flex flex-1 items-center gap-1.5 rounded-xl border px-2 py-1",
                    isDarkGlass
                      ? "border-white/10 bg-white/[0.07]"
                      : "border-slate-900/10 bg-white/80",
                  )}
                >
                  <Search className="h-3 w-3 shrink-0 text-[var(--glass-text-muted)]" />
                  <EmojiPicker.Search
                    placeholder="Search emoji..."
                    className="w-full bg-transparent text-[11px] text-[var(--glass-text)] placeholder:text-[var(--glass-text-muted)] focus:outline-none"
                  />
                </div>

                <AnimatePresence>
                  {copiedEmoji && (
                    <motion.span
                      initial={{ opacity: 0, scale: 0.85 }}
                      animate={{ opacity: 1, scale: 1 }}
                      exit={{ opacity: 0, scale: 0.85 }}
                      className="inline-flex shrink-0 items-center gap-1 rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10.5px] font-semibold text-emerald-600 dark:text-emerald-400"
                    >
                      <Check className="h-3 w-3" />
                      Copied {copiedEmoji}
                    </motion.span>
                  )}
                </AnimatePresence>

                <button
                  type="button"
                  onClick={() => onSubPanelChange("none")}
                  aria-label="Close emoji picker"
                  className={cn(
                    "flex h-6 w-6 shrink-0 items-center justify-center rounded-lg transition-colors cursor-pointer",
                    isDarkGlass
                      ? "text-white/70 hover:bg-white/10"
                      : "text-slate-500 hover:bg-slate-900/[0.06]",
                  )}
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>

              {/* Scrollable Frimousse Emoji Grid */}
              <EmojiPicker.Viewport
                data-notch-scroll-vertical="true"
                className="relative flex-1 overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
              >
                <EmojiPicker.Loading className="flex h-full items-center justify-center text-[11px] text-[var(--glass-text-muted)]">
                  Loading emojis…
                </EmojiPicker.Loading>
                <EmojiPicker.Empty className="flex h-full items-center justify-center text-[11px] text-[var(--glass-text-muted)]">
                  No matching emoji
                </EmojiPicker.Empty>
                <EmojiPicker.List
                  className="select-none pb-1"
                  components={{
                    CategoryHeader: ({ category, ...props }) => (
                      <div
                        {...props}
                        className={cn(
                          "sticky top-0 z-10 px-1 py-0.5 text-[9.5px] font-semibold uppercase tracking-[0.04em] backdrop-blur-md",
                          isDarkGlass
                            ? "bg-slate-900/75 text-white/60"
                            : "bg-white/80 text-slate-500",
                        )}
                      >
                        {category.label}
                      </div>
                    ),
                    Row: ({ children, ...props }) => (
                      <div {...props} className="grid grid-cols-10 gap-0.5">
                        {children}
                      </div>
                    ),
                    Emoji: ({ emoji, ...props }) => (
                      <button
                        {...props}
                        type="button"
                        className={cn(
                          "flex h-7 w-full items-center justify-center rounded-lg text-[16px] transition-transform cursor-pointer active:scale-90",
                          emoji.isActive
                            ? isDarkGlass
                              ? "bg-white/15 scale-110"
                              : "bg-slate-900/[0.08] scale-110"
                            : "hover:bg-slate-900/[0.06]",
                        )}
                      >
                        {emoji.emoji}
                      </button>
                    ),
                  }}
                />
              </EmojiPicker.Viewport>
            </EmojiPicker.Root>
          </motion.div>
        )}

        {subPanel === "settings" && (
          <motion.div
            key="subpanel-settings"
            initial={{ opacity: 0, y: -6, filter: "blur(3px)" }}
            animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
            exit={{ opacity: 0, y: -6, filter: "blur(3px)" }}
            transition={{ duration: 0.16, ease: "easeOut" }}
            className="mx-3 mb-2.5 flex h-[132px] flex-col justify-between overflow-hidden rounded-2xl border px-2.5 py-2"
            style={{
              borderColor: isDarkGlass
                ? "rgba(255,255,255,0.12)"
                : "rgba(255,255,255,0.85)",
              backgroundColor: isDarkGlass
                ? "rgba(15, 23, 42, 0.45)"
                : "rgba(255, 255, 255, 0.72)",
            }}
            onPointerDown={(e) => e.stopPropagation()}
          >
            {/* Header + Open System Tray button */}
            <div className="flex items-center justify-between gap-2 px-1">
              <div className="flex items-center gap-1.5">
                <SunMoon className="h-3.5 w-3.5 text-[var(--glass-text-muted)]" />
                <span className="text-[11px] font-semibold text-[var(--glass-text)]">
                  Tray &amp; Glass Settings
                </span>
              </div>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => {
                    setSyncingPins(true);
                    void ipc.syncWindowsTaskbarPins().finally(() => {
                      window.setTimeout(() => setSyncingPins(false), 500);
                    });
                  }}
                  className={cn(
                    "inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[10px] font-medium transition-colors cursor-pointer",
                    isDarkGlass
                      ? "border-white/12 bg-white/10 text-white/90 hover:bg-white/18"
                      : "border-white/90 bg-white/85 text-slate-700 hover:bg-white shadow-2xs",
                  )}
                  title="Re-import pinned apps from Windows 11 taskbar"
                >
                  <RefreshCw className={cn("h-2.5 w-2.5", syncingPins && "animate-spin")} />
                  <span>Sync Pins</span>
                </button>
                <button
                  type="button"
                  onClick={() => void ipc.openSystemTray()}
                  className={cn(
                    "inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[10px] font-medium transition-colors cursor-pointer",
                    isDarkGlass
                      ? "border-white/12 bg-white/10 text-white/90 hover:bg-white/18"
                      : "border-white/90 bg-white/85 text-slate-700 hover:bg-white shadow-2xs",
                  )}
                >
                  <span>Tray</span>
                  <ExternalLink className="h-2.5 w-2.5" />
                </button>
              </div>
            </div>

            {/* 2x2 Compact Toggles Grid */}
            <div className="grid grid-cols-2 gap-x-1.5 gap-y-0.5">
              <GlassToggleRow
                label={
                  config.glassMode === "light-locked"
                    ? "Light Glass"
                    : "Auto Dark"
                }
                description={
                  config.glassMode === "light-locked"
                    ? "Locked bright"
                    : "Follows Windows"
                }
                checked={config.glassMode === "auto-windows"}
                accentHex={accentHex}
                isDarkGlass={isDarkGlass}
                onToggle={() =>
                  void applyConfigPatch({
                    glassMode:
                      config.glassMode === "light-locked"
                        ? "auto-windows"
                        : "light-locked",
                  })
                }
              />

              <GlassToggleRow
                label="Hide Taskbar"
                description="Native bottom bar"
                checked={config.hideNativeTaskbar}
                accentHex={accentHex}
                isDarkGlass={isDarkGlass}
                onToggle={() =>
                  void applyConfigPatch({
                    hideNativeTaskbar: !config.hideNativeTaskbar,
                  })
                }
              />

              <GlassToggleRow
                label="Start Button"
                description="Far-left wing"
                checked={config.showStartButton}
                accentHex={accentHex}
                isDarkGlass={isDarkGlass}
                onToggle={() =>
                  void applyConfigPatch({
                    showStartButton: !config.showStartButton,
                  })
                }
              />

              <GlassToggleRow
                label="2s Finish Glow"
                description="Agent rim pulse"
                checked={config.finishGlowEnabled}
                accentHex={accentHex}
                isDarkGlass={isDarkGlass}
                onToggle={() =>
                  void applyConfigPatch({
                    finishGlowEnabled: !config.finishGlowEnabled,
                  })
                }
              />
            </div>

            {/* Tiny hint bar */}
            <div className="flex items-center justify-between px-1 text-[9.5px] text-[var(--glass-text-muted)] opacity-75">
              <span className="inline-flex items-center gap-1">
                <Sparkles className="h-2.5 w-2.5" />
                {config.glassMode === "light-locked"
                  ? "Light Frosted Liquid Glass active"
                  : theme.isDark
                    ? "Smoked Dark Frosted Glass active"
                    : "Auto Light Frosted Glass active"}
              </span>
              <span>Esc to close</span>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

export default ExpandedCard;
