import { AnimatePresence, motion } from "motion/react";

import { cn } from "../../lib/cn";
import type {
  AgentAlertPayload,
  AppConfig,
  CodingAgent,
  MediaState,
  SystemStatus,
  ThemeState,
} from "../../types/ipc";
import { ExpandedCard } from "./ExpandedCard";
import { PeekCodingView } from "./PeekCodingView";
import { PeekMusicView } from "./PeekMusicView";
import { RestModeView } from "./RestModeView";
import {
  EXPANDED_CARD_WIDTH_PX,
  useNotchState,
} from "./useNotchState";

export interface NotchProps {
  system: SystemStatus;
  media: MediaState;
  agents: CodingAgent[];
  theme: ThemeState;
  config: AppConfig;
  latestAlert: AgentAlertPayload | null;
  onCutoutWidthChange: (widthPx: number, pillWidthPx?: number) => void;
  onExpandedChange: (expanded: boolean, cardHeightPx: number) => void;
  onConfigChange: (next: AppConfig) => void;
}

const CAPSULE_SPRING = {
  type: "spring" as const,
  stiffness: 460,
  damping: 35,
  mass: 0.85,
};

const DROP_CARD_SPRING = {
  type: "spring" as const,
  stiffness: 470,
  damping: 34,
  mass: 0.82,
};

const CONTENT_TRANSITION = {
  duration: 0.16,
  ease: [0.22, 1, 0.36, 1] as const,
};

const COLLAPSED_HEIGHT_PX = 26;

export function Notch({
  system,
  media,
  agents,
  theme,
  config,
  latestAlert,
  onCutoutWidthChange,
  onExpandedChange,
  onConfigChange,
}: NotchProps) {
  const {
    mode,
    baseMode,
    expanded,
    activeAgents,
    activePage,
    setActivePage,
    subPanel,
    setSubPanel,
    glowSeverity,
    glowKey,
    pillWidthPx,
    expandedHeightPx,
    handlePointerEnter,
    handlePointerLeave,
    toggleExpandedByClick,
  } = useNotchState({
    media,
    agents,
    config,
    latestAlert,
    onCutoutWidthChange,
    onExpandedChange,
  });

  const isDarkGlass = config.glassMode === "auto-windows" && theme.isDark;

  const glowColor =
    glowSeverity === "needs_input"
      ? "#f59e0b"
      : glowSeverity === "done"
        ? "#10b981"
        : null;

  return (
    <div
      className="relative z-40 flex flex-col items-center pointer-events-auto"
      onPointerEnter={handlePointerEnter}
      onPointerLeave={handlePointerLeave}
      data-notch-mode={mode}
    >
        {/* Sync & Drop Pill: stays calmly nestled inside the 40px TopBar curved cutout */}
      <motion.div
        layout={false}
        animate={{
          width: pillWidthPx,
          height: COLLAPSED_HEIGHT_PX,
          borderRadius: 13,
          scale: expanded ? 0.985 : 1,
        }}
        transition={CAPSULE_SPRING}
        onClick={toggleExpandedByClick}
        className={cn(
          "liquid-glass-pill relative overflow-hidden cursor-pointer will-change-transform",
          expanded &&
            (isDarkGlass
              ? "ring-1 ring-white/25"
              : "ring-1 ring-white/90"),
        )}
        data-notch-pill="true"
      >
        {/* Crisp top specular highlight rim */}
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-x-3 top-0 h-px rounded-full"
          style={{
            background: isDarkGlass
              ? "linear-gradient(90deg, transparent, rgba(255,255,255,0.28), transparent)"
              : "linear-gradient(90deg, transparent, rgba(255,255,255,0.95), transparent)",
          }}
        />

        {/* Subtle 2-second finish / needs-input specular rim glow (does NOT disturb Rest Mode) */}
        <AnimatePresence>
          {glowColor && (
            <motion.div
              key={`rim-glow-${glowKey}`}
              aria-hidden="true"
              initial={{ opacity: 0 }}
              animate={{ opacity: [0, 0.95, 0.65, 0.9, 0] }}
              exit={{ opacity: 0 }}
              transition={{ duration: 2.0, ease: "easeInOut" }}
              className="pointer-events-none absolute inset-0 z-30 rounded-[inherit]"
              style={{
                boxShadow: `inset 0 0 0 1.5px ${glowColor}, inset 0 0 18px ${glowColor}55, 0 0 16px ${glowColor}44`,
              }}
            />
          )}
        </AnimatePresence>

        {/* Pill content with subtle blur-crossfade */}
        <AnimatePresence mode="wait" initial={false}>
          {baseMode === "rest" && (
            <motion.div
              key="pill-rest"
              initial={{ opacity: 0, filter: "blur(4px)", scale: 0.96 }}
              animate={{ opacity: 1, filter: "blur(0px)", scale: 1 }}
              exit={{ opacity: 0, filter: "blur(4px)", scale: 0.96 }}
              transition={CONTENT_TRANSITION}
              className="h-full w-full"
            >
              <RestModeView system={system} />
            </motion.div>
          )}

          {baseMode === "peek-music" && (
            <motion.div
              key="pill-peek-music"
              initial={{ opacity: 0, filter: "blur(4px)", scale: 0.96 }}
              animate={{ opacity: 1, filter: "blur(0px)", scale: 1 }}
              exit={{ opacity: 0, filter: "blur(4px)", scale: 0.96 }}
              transition={CONTENT_TRANSITION}
              className="h-full w-full"
            >
              <PeekMusicView media={media} theme={theme} />
            </motion.div>
          )}

          {baseMode === "peek-coding" && (
            <motion.div
              key="pill-peek-coding"
              initial={{ opacity: 0, filter: "blur(4px)", scale: 0.96 }}
              animate={{ opacity: 1, filter: "blur(0px)", scale: 1 }}
              exit={{ opacity: 0, filter: "blur(4px)", scale: 0.96 }}
              transition={CONTENT_TRANSITION}
              className="h-full w-full"
            >
              <PeekCodingView activeAgents={activeAgents} />
            </motion.div>
          )}
        </AnimatePresence>
      </motion.div>

      {/* Sync & Drop Expanded Floating Card: drops cleanly below the 40px TopBar
          with an invisible pt-[10px] hover bridge (4px pill bottom + 6px clearance = 46px)
          so TopBar wing app icons are NEVER overlapped and mouse travel stays continuous. */}
      <AnimatePresence>
        {expanded && (
          <motion.div
            key="notch-expanded-drop"
            initial={{ opacity: 0, y: -10, scale: 0.94, filter: "blur(6px)" }}
            animate={{ opacity: 1, y: 0, scale: 1, filter: "blur(0px)" }}
            exit={{ opacity: 0, y: -8, scale: 0.95, filter: "blur(4px)" }}
            transition={DROP_CARD_SPRING}
            className="pt-[8px] origin-top"
            data-notch-expanded-card="true"
          >
            <motion.div
              layout={false}
              animate={{
                width: EXPANDED_CARD_WIDTH_PX,
                height: expandedHeightPx,
                borderRadius: 24,
              }}
              transition={CAPSULE_SPRING}
              className="relative overflow-hidden will-change-transform"
              style={{
                background: isDarkGlass
                  ? "radial-gradient(110% 70% at 50% 0%, rgba(255, 255, 255, 0.14) 0%, rgba(255, 255, 255, 0.02) 48%, rgba(255, 255, 255, 0) 70%), linear-gradient(180deg, rgba(16, 20, 32, 0.78) 0%, rgba(10, 13, 22, 0.84) 100%)"
                  : "radial-gradient(110% 70% at 50% 0%, rgba(255, 255, 255, 0.92) 0%, rgba(255, 255, 255, 0.18) 52%, rgba(255, 255, 255, 0) 74%), linear-gradient(180deg, rgba(245, 249, 255, 0.78) 0%, rgba(235, 242, 252, 0.84) 100%)",
                border: isDarkGlass
                  ? "1px solid rgba(255, 255, 255, 0.22)"
                  : "1px solid rgba(255, 255, 255, 0.90)",
                boxShadow: isDarkGlass
                  ? "inset 0 1px 0 rgba(255, 255, 255, 0.34), inset 0 -1px 0 rgba(255, 255, 255, 0.12), inset 1px 0 0 rgba(255, 255, 255, 0.10), inset -1px 0 0 rgba(255, 255, 255, 0.10), 0 0 0 0.5px rgba(0, 0, 0, 0.65), 0 24px 56px -10px rgba(0, 0, 0, 0.68)"
                  : "inset 0 1px 0 rgba(255, 255, 255, 0.98), inset 0 -1px 0 rgba(255, 255, 255, 0.55), 0 0 0 0.5px rgba(15, 23, 42, 0.12), 0 22px 52px -10px rgba(15, 23, 42, 0.20)",
              }}
            >
              {/* Crisp top specular highlight rim on dropped card */}
              <div
                aria-hidden="true"
                className="pointer-events-none absolute inset-x-4 top-0 h-px rounded-full"
                style={{
                  background: isDarkGlass
                    ? "linear-gradient(90deg, transparent, rgba(255,255,255,0.28), transparent)"
                    : "linear-gradient(90deg, transparent, rgba(255,255,255,0.96), transparent)",
                }}
              />

              <ExpandedCard
                system={system}
                media={media}
                agents={agents}
                theme={theme}
                config={config}
                isDarkGlass={isDarkGlass}
                activePage={activePage}
                onPageChange={setActivePage}
                subPanel={subPanel}
                onSubPanelChange={setSubPanel}
                onConfigChange={onConfigChange}
              />
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

export default Notch;
