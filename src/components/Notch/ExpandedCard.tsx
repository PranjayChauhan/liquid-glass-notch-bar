import { useCallback, useEffect, useRef, useState } from "react";
import useEmblaCarousel from "embla-carousel-react";
import { EmojiPicker } from "frimousse";
import {
  ArrowLeft,
  Check,
  ExternalLink,
  Moon,
  Music2,
  RefreshCw,
  Search,
  SlidersHorizontal,
  Sparkles,
  Sun,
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
  if (id === 0) return <Music2 className="h-3 w-3" />;
  if (id === 1) return <Sparkles className="h-3 w-3" />;
  return <SlidersHorizontal className="h-3 w-3" />;
}

const WHEEL_COOLDOWN_MS = 280;

interface GlassToggleTileProps {
  label: string;
  checked: boolean;
  accentHex: string;
  isDarkGlass: boolean;
  onToggle: () => void;
}

function GlassToggleTile({
  label,
  checked,
  accentHex,
  isDarkGlass,
  onToggle,
}: GlassToggleTileProps) {
  return (
    <button
      type="button"
      onClick={onToggle}
      role="switch"
      aria-checked={checked}
      className={cn(
        "flex w-full items-center justify-between gap-2 rounded-[14px] px-3 py-2.5 text-left transition-colors cursor-pointer",
        isDarkGlass
          ? "bg-white/[0.06] hover:bg-white/[0.10]"
          : "bg-slate-900/[0.045] hover:bg-slate-900/[0.08]",
      )}
    >
      <span className="truncate text-[12px] font-medium text-[var(--glass-text)]">
        {label}
      </span>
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
 * Reconsidered NotchNook / Alcove expanded card:
 * - Ultra-clean centered pill switcher (no redundant dots cluttering the chrome)
 * - In-place crossfade views for Emoji Picker & Settings (never bolts a tall box underneath!)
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
    duration: 18,
  });

  const lastWheelNavRef = useRef<number>(0);
  const [copiedEmoji, setCopiedEmoji] = useState<string | null>(null);
  const [syncingPins, setSyncingPins] = useState(false);
  const copiedTimerRef = useRef<number | null>(null);

  useEffect(() => {
    if (!emblaApi) return;
    if (emblaApi.selectedScrollSnap() !== activePage) {
      emblaApi.scrollTo(activePage);
    }
  }, [emblaApi, activePage]);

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
      if (subPanel !== "none") {
        onSubPanelChange("none");
      }
      emblaApi?.scrollTo(page);
    },
    [emblaApi, onPageChange, subPanel, onSubPanelChange],
  );

  const handleCarouselWheel = useCallback(
    (event: React.WheelEvent<HTMLDivElement>) => {
      if (!emblaApi) return;

      const absX = Math.abs(event.deltaX);
      const absY = Math.abs(event.deltaY);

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
    }, 1400);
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
      {/* Ultra-clean centered header */}
      <div className="relative flex items-center justify-center px-3.5 pt-2.5 pb-1.5">
        {subPanel !== "none" ? (
          <div className="flex w-full items-center justify-between">
            <button
              type="button"
              onClick={() => onSubPanelChange("none")}
              className={cn(
                "inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11.5px] font-medium transition-colors cursor-pointer",
                isDarkGlass
                  ? "bg-white/[0.08] text-white/90 hover:bg-white/[0.14]"
                  : "bg-slate-900/[0.06] text-slate-800 hover:bg-slate-900/[0.10]",
              )}
            >
              <ArrowLeft className="h-3 w-3" />
              <span>Back</span>
            </button>

            <span className="text-[12px] font-semibold text-[var(--glass-text)]">
              {subPanel === "emoji" ? "Emoji" : "Settings"}
            </span>

            <div className="w-14" />
          </div>
        ) : (
          <>
            <div
              className={cn(
                "inline-flex items-center gap-0.5 rounded-full p-[3px]",
                isDarkGlass
                  ? "bg-white/[0.065]"
                  : "bg-slate-900/[0.055]",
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
                      "relative rounded-full px-3 py-[5px] text-[11.5px] font-medium leading-none transition-colors cursor-pointer",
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
                            ? "bg-white/[0.14] shadow-xs"
                            : "bg-white shadow-[0_1px_5px_rgba(15,23,42,0.09)]",
                        )}
                      />
                    )}
                    <span className="relative z-10 inline-flex items-center gap-1.5">
                      <TabIcon id={tab.id} />
                      {tab.label}
                    </span>
                  </button>
                );
              })}
            </div>

            {/* Discreet far-right theme toggle */}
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
                isDarkGlass ? "Switch to Light Glass" : "Match Windows Theme"
              }
              title={
                isDarkGlass ? "Switch to Light Glass" : "Match Windows Theme"
              }
              className={cn(
                "absolute right-3.5 flex h-7 w-7 items-center justify-center rounded-full transition-colors cursor-pointer",
                isDarkGlass
                  ? "text-white/55 hover:bg-white/[0.09] hover:text-amber-300"
                  : "text-slate-500 hover:bg-slate-900/[0.06] hover:text-slate-900",
              )}
            >
              {isDarkGlass ? (
                <Sun className="h-3.5 w-3.5" />
              ) : (
                <Moon className="h-3.5 w-3.5" />
              )}
            </button>
          </>
        )}
      </div>

      {/* Main Content Area: Carousel OR Clean In-Place Sub-View */}
      <AnimatePresence mode="wait" initial={false}>
        {subPanel === "none" && (
          <motion.div
            key="main-carousel"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.14 }}
            ref={emblaRef}
            onWheel={handleCarouselWheel}
            className="w-full flex-1 overflow-hidden touch-pan-y"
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
          </motion.div>
        )}

        {subPanel === "emoji" && (
          <motion.div
            key="subpanel-emoji"
            initial={{ opacity: 0, y: 4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 4 }}
            transition={{ duration: 0.14 }}
            className="flex flex-1 flex-col overflow-hidden px-3.5 pt-1 pb-3"
            onPointerDown={(e) => e.stopPropagation()}
          >
            <EmojiPicker.Root
              columns={10}
              onEmojiSelect={({ emoji }) => handleEmojiSelect(emoji)}
              className="flex h-full w-full flex-col gap-2"
            >
              <div className="flex items-center gap-2">
                <div
                  className={cn(
                    "flex flex-1 items-center gap-2 rounded-[12px] px-2.5 py-1.5",
                    isDarkGlass
                      ? "bg-white/[0.07]"
                      : "bg-slate-900/[0.055]",
                  )}
                >
                  <Search className="h-3.5 w-3.5 shrink-0 text-[var(--glass-text-muted)]" />
                  <EmojiPicker.Search
                    placeholder="Search emoji..."
                    className="w-full bg-transparent text-[11.5px] text-[var(--glass-text)] placeholder:text-[var(--glass-text-muted)] focus:outline-none"
                  />
                </div>

                <AnimatePresence>
                  {copiedEmoji && (
                    <motion.span
                      initial={{ opacity: 0, scale: 0.85 }}
                      animate={{ opacity: 1, scale: 1 }}
                      exit={{ opacity: 0, scale: 0.85 }}
                      className="inline-flex shrink-0 items-center gap-1 rounded-full bg-emerald-500/18 px-2.5 py-1 text-[11px] font-semibold text-emerald-400"
                    >
                      <Check className="h-3 w-3" />
                      Copied {copiedEmoji}
                    </motion.span>
                  )}
                </AnimatePresence>
              </div>

              <EmojiPicker.Viewport
                data-notch-scroll-vertical="true"
                className="relative flex-1 overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
              >
                <EmojiPicker.Loading className="flex h-full items-center justify-center text-[11.5px] text-[var(--glass-text-muted)]">
                  Loading emojis…
                </EmojiPicker.Loading>
                <EmojiPicker.Empty className="flex h-full items-center justify-center text-[11.5px] text-[var(--glass-text-muted)]">
                  No matching emoji
                </EmojiPicker.Empty>
                <EmojiPicker.List
                  className="select-none pb-1"
                  components={{
                    CategoryHeader: ({ category, ...props }) => (
                      <div
                        {...props}
                        className={cn(
                          "sticky top-0 z-10 px-1 py-1 text-[10px] font-semibold uppercase tracking-[0.04em]",
                          isDarkGlass
                            ? "bg-[#0d1018]/95 text-white/55"
                            : "bg-[#f4f7fd]/95 text-slate-500",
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
                            : isDarkGlass
                              ? "hover:bg-white/[0.08]"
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
            initial={{ opacity: 0, y: 4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 4 }}
            transition={{ duration: 0.14 }}
            className="flex flex-1 flex-col justify-between gap-2.5 px-3.5 pt-1 pb-3"
            onPointerDown={(e) => e.stopPropagation()}
          >
            <div className="grid grid-cols-2 gap-2">
              <GlassToggleTile
                label="Auto Theme"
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

              <GlassToggleTile
                label="Hide Taskbar"
                checked={config.hideNativeTaskbar}
                accentHex={accentHex}
                isDarkGlass={isDarkGlass}
                onToggle={() =>
                  void applyConfigPatch({
                    hideNativeTaskbar: !config.hideNativeTaskbar,
                  })
                }
              />

              <GlassToggleTile
                label="Start Button"
                checked={config.showStartButton}
                accentHex={accentHex}
                isDarkGlass={isDarkGlass}
                onToggle={() =>
                  void applyConfigPatch({
                    showStartButton: !config.showStartButton,
                  })
                }
              />

              <GlassToggleTile
                label="Finish Glow"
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

            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                onClick={() => {
                  setSyncingPins(true);
                  void ipc.syncWindowsTaskbarPins().finally(() => {
                    window.setTimeout(() => setSyncingPins(false), 500);
                  });
                }}
                className={cn(
                  "flex items-center justify-center gap-1.5 rounded-[12px] py-2 text-[11.5px] font-medium transition-colors cursor-pointer",
                  isDarkGlass
                    ? "bg-white/[0.08] text-white/90 hover:bg-white/[0.14]"
                    : "bg-slate-900/[0.06] text-slate-800 hover:bg-slate-900/[0.10]",
                )}
              >
                <RefreshCw className={cn("h-3 w-3", syncingPins && "animate-spin")} />
                <span>Sync Win11 Pins</span>
              </button>

              <button
                type="button"
                onClick={() => void ipc.openSystemTray()}
                className={cn(
                  "flex items-center justify-center gap-1.5 rounded-[12px] py-2 text-[11.5px] font-medium transition-colors cursor-pointer",
                  isDarkGlass
                    ? "bg-white/[0.08] text-white/90 hover:bg-white/[0.14]"
                    : "bg-slate-900/[0.06] text-slate-800 hover:bg-slate-900/[0.10]",
                )}
              >
                <span>System Tray</span>
                <ExternalLink className="h-3 w-3" />
              </button>
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

export default ExpandedCard;
