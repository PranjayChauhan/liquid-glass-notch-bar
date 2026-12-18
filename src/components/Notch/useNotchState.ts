import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type {
  AgentAlertPayload,
  AppConfig,
  CodingAgent,
  MediaState,
} from "../../types/ipc";

export type NotchBaseMode = "rest" | "peek-music" | "peek-coding";
export type NotchMode = NotchBaseMode | "expanded";
export type NotchPage = 0 | 1 | 2;
export type GlowSeverity = "done" | "needs_input" | null;
export type ExpandedSubPanel = "none" | "emoji" | "settings";

export const HOVER_OPEN_DELAY_MS = 90;
export const HOVER_CLOSE_DELAY_MS = 260;
export const SUBPANEL_CLOSE_DELAY_MS = 380;
export const ALERT_GLOW_DURATION_MS = 2000;

export const CUTOUT_BREATHING_MARGIN_PX = 24;

export const PILL_WIDTHS: Record<NotchBaseMode, number> = {
  rest: 176,
  "peek-music": 254,
  "peek-coding": 244,
};

export const EXPANDED_CARD_WIDTH_PX = 420;
export const EXPANDED_CARD_BASE_HEIGHT_PX = 216;
export const EXPANDED_CARD_REPORTED_HEIGHT_PX = 244;
export const EXPANDED_CARD_SUBPANEL_HEIGHT_PX = 242;
export const EXPANDED_CARD_SUBPANEL_REPORTED_HEIGHT_PX = 270;

/**
 * Music is considered live/active only when there is an active media session
 * that is actively playing.
 */
export function isMusicActivityActive(media: MediaState): boolean {
  return Boolean(media.hasSession && media.playing);
}

/**
 * Returns coding agents currently working or awaiting user input.
 */
export function getActiveCodingAgents(agents: CodingAgent[]): CodingAgent[] {
  return agents.filter(
    (agent) => agent.status === "working" || agent.status === "needs_input",
  );
}

/**
 * Core Mode Rule (collapsed state):
 * - 2+ tasks running simultaneously (music AND coding) -> ALWAYS calm "rest"
 * - Music only -> "peek-music"
 * - Coding only -> "peek-coding"
 * - Neither -> "rest"
 */
export function resolveBaseMode(
  media: MediaState,
  agents: CodingAgent[],
): NotchBaseMode {
  const musicActive = isMusicActivityActive(media);
  const codingActive = getActiveCodingAgents(agents).length > 0;

  if (musicActive && codingActive) {
    return "rest";
  }
  if (musicActive) {
    return "peek-music";
  }
  if (codingActive) {
    return "peek-coding";
  }
  return "rest";
}

/**
 * Full mode resolver including hover/pinned expansion.
 */
export function resolveNotchMode(
  media: MediaState,
  agents: CodingAgent[],
  expanded: boolean,
): NotchMode {
  if (expanded) {
    return "expanded";
  }
  return resolveBaseMode(media, agents);
}

/**
 * Smart Context First page selection when opening into expanded mode:
 * - Music only -> page 0 (Music)
 * - Coding only -> page 1 (Vibe Coding)
 * - Both running OR neither running -> page 2 (Quick Tools)
 */
export function resolveSmartDefaultPage(
  media: MediaState,
  agents: CodingAgent[],
): NotchPage {
  const musicActive = isMusicActivityActive(media);
  const codingActive = getActiveCodingAgents(agents).length > 0;

  if (musicActive && !codingActive) {
    return 0;
  }
  if (!musicActive && codingActive) {
    return 1;
  }
  return 2;
}

export function getPillWidthForMode(mode: NotchBaseMode): number {
  return PILL_WIDTHS[mode];
}

export function getCutoutWidthForMode(mode: NotchBaseMode): number {
  return PILL_WIDTHS[mode] + CUTOUT_BREATHING_MARGIN_PX;
}

/**
 * Determines whether an incoming agent alert should trigger the subtle 2-second
 * specular rim glow (without forcing the notch out of Rest Mode).
 */
export function resolveAlertGlow(
  latestAlert: AgentAlertPayload | null,
  finishGlowEnabled: boolean,
): GlowSeverity {
  if (!finishGlowEnabled || !latestAlert) {
    return null;
  }
  if (latestAlert.severity === "done" || latestAlert.severity === "needs_input") {
    return latestAlert.severity;
  }
  return null;
}

export interface UseNotchStateOptions {
  media: MediaState;
  agents: CodingAgent[];
  config: AppConfig;
  latestAlert: AgentAlertPayload | null;
  onCutoutWidthChange: (widthPx: number, pillWidthPx?: number) => void;
  onExpandedChange: (expanded: boolean, cardHeightPx: number) => void;
}

export interface UseNotchStateResult {
  mode: NotchMode;
  baseMode: NotchBaseMode;
  expanded: boolean;
  isMusicActive: boolean;
  isCodingActive: boolean;
  activeAgents: CodingAgent[];
  activePage: NotchPage;
  setActivePage: (page: NotchPage) => void;
  subPanel: ExpandedSubPanel;
  setSubPanel: (panel: ExpandedSubPanel) => void;
  glowSeverity: GlowSeverity;
  glowKey: number;
  pillWidthPx: number;
  cutoutWidthPx: number;
  expandedHeightPx: number;
  handlePointerEnter: () => void;
  handlePointerLeave: () => void;
  toggleExpandedByClick: () => void;
  collapseImmediately: () => void;
}

export function useNotchState({
  media,
  agents,
  config,
  latestAlert,
  onCutoutWidthChange,
  onExpandedChange,
}: UseNotchStateOptions): UseNotchStateResult {
  const isMusicActive = isMusicActivityActive(media);
  const activeAgents = useMemo(() => getActiveCodingAgents(agents), [agents]);
  const isCodingActive = activeAgents.length > 0;
  const baseMode = useMemo(
    () => resolveBaseMode(media, agents),
    [media, agents],
  );

  const [expanded, setExpanded] = useState(false);
  const [activePage, setActivePage] = useState<NotchPage>(() =>
    resolveSmartDefaultPage(media, agents),
  );
  const [subPanel, setSubPanel] = useState<ExpandedSubPanel>("none");
  const [frozenCutoutWidth, setFrozenCutoutWidth] = useState<number | null>(null);
  const [glowSeverity, setGlowSeverity] = useState<GlowSeverity>(null);
  const [glowKey, setGlowKey] = useState(0);

  const openTimerRef = useRef<number | null>(null);
  const closeTimerRef = useRef<number | null>(null);
  const glowTimerRef = useRef<number | null>(null);
  const lastAlertTimestampRef = useRef<number | null>(null);

  const mediaRef = useRef(media);
  const agentsRef = useRef(agents);
  const baseModeRef = useRef(baseMode);
  const subPanelRef = useRef(subPanel);

  mediaRef.current = media;
  agentsRef.current = agents;
  baseModeRef.current = baseMode;
  subPanelRef.current = subPanel;

  const clearHoverTimers = useCallback(() => {
    if (openTimerRef.current !== null) {
      window.clearTimeout(openTimerRef.current);
      openTimerRef.current = null;
    }
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }
  }, []);

  const openExpanded = useCallback(() => {
    clearHoverTimers();
    setExpanded((wasExpanded) => {
      if (!wasExpanded) {
        setFrozenCutoutWidth(getCutoutWidthForMode(baseModeRef.current));
        setActivePage(
          resolveSmartDefaultPage(mediaRef.current, agentsRef.current),
        );
      }
      return true;
    });
  }, [clearHoverTimers]);

  const collapseImmediately = useCallback(() => {
    clearHoverTimers();
    setExpanded(false);
    setSubPanel("none");
    setFrozenCutoutWidth(null);
  }, [clearHoverTimers]);

  const handlePointerEnter = useCallback(() => {
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }
    if (expanded) {
      return;
    }
    if (openTimerRef.current === null) {
      openTimerRef.current = window.setTimeout(() => {
        openTimerRef.current = null;
        openExpanded();
      }, HOVER_OPEN_DELAY_MS);
    }
  }, [expanded, openExpanded]);

  const handlePointerLeave = useCallback(() => {
    if (openTimerRef.current !== null) {
      window.clearTimeout(openTimerRef.current);
      openTimerRef.current = null;
    }
    if (!expanded) {
      return;
    }
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
    }
    const delay =
      subPanelRef.current !== "none"
        ? SUBPANEL_CLOSE_DELAY_MS
        : HOVER_CLOSE_DELAY_MS;
    closeTimerRef.current = window.setTimeout(() => {
      closeTimerRef.current = null;
      setExpanded(false);
      setSubPanel("none");
      setFrozenCutoutWidth(null);
    }, delay);
  }, [expanded]);

  const toggleExpandedByClick = useCallback(() => {
    if (expanded) {
      collapseImmediately();
    } else {
      openExpanded();
    }
  }, [expanded, collapseImmediately, openExpanded]);

  // Collapse on Escape for clean keyboard UX
  useEffect(() => {
    if (!expanded) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        if (subPanelRef.current !== "none") {
          setSubPanel("none");
        } else {
          collapseImmediately();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [expanded, collapseImmediately]);

  // Clear timers on unmount
  useEffect(() => {
    return () => {
      clearHoverTimers();
      if (glowTimerRef.current !== null) {
        window.clearTimeout(glowTimerRef.current);
      }
    };
  }, [clearHoverTimers]);

  // Subtle 2-second finish / needs-input rim glow without disturbing Rest Mode
  useEffect(() => {
    const resolved = resolveAlertGlow(latestAlert, config.finishGlowEnabled);
    if (!resolved || !latestAlert) {
      if (!config.finishGlowEnabled) {
        setGlowSeverity(null);
      }
      return;
    }
    if (lastAlertTimestampRef.current === latestAlert.timestampMs) {
      return;
    }
    lastAlertTimestampRef.current = latestAlert.timestampMs;

    setGlowSeverity(resolved);
    setGlowKey((prev) => prev + 1);

    if (glowTimerRef.current !== null) {
      window.clearTimeout(glowTimerRef.current);
    }
    glowTimerRef.current = window.setTimeout(() => {
      glowTimerRef.current = null;
      setGlowSeverity(null);
    }, ALERT_GLOW_DURATION_MS);
  }, [latestAlert, config.finishGlowEnabled]);

  const mode = resolveNotchMode(media, agents, expanded);

  // Sync & Drop: while expanded, keep both the top bar cutout and pill calm at their pre-hover widths
  const cutoutWidthPx =
    expanded && frozenCutoutWidth !== null
      ? frozenCutoutWidth
      : getCutoutWidthForMode(baseMode);

  const pillWidthPx =
    expanded && frozenCutoutWidth !== null
      ? frozenCutoutWidth - CUTOUT_BREATHING_MARGIN_PX
      : getPillWidthForMode(baseMode);

  const expandedHeightPx =
    subPanel !== "none"
      ? EXPANDED_CARD_SUBPANEL_HEIGHT_PX
      : EXPANDED_CARD_BASE_HEIGHT_PX;

  const reportedCardHeightPx =
    subPanel !== "none"
      ? EXPANDED_CARD_SUBPANEL_REPORTED_HEIGHT_PX
      : EXPANDED_CARD_REPORTED_HEIGHT_PX;

  // Report cutout & pill width changes to TopBar and Win32 GDI region clipper
  const lastReportedCutoutRef = useRef<{ cutout: number; pill: number } | null>(null);
  useEffect(() => {
    const prev = lastReportedCutoutRef.current;
    if (!prev || prev.cutout !== cutoutWidthPx || prev.pill !== pillWidthPx) {
      lastReportedCutoutRef.current = { cutout: cutoutWidthPx, pill: pillWidthPx };
      onCutoutWidthChange(cutoutWidthPx, pillWidthPx);
    }
  }, [cutoutWidthPx, pillWidthPx, onCutoutWidthChange]);

  // Report expanded state & height changes to App / Tauri window bounds
  const lastExpandedReportRef = useRef<{ expanded: boolean; height: number } | null>(
    null,
  );
  useEffect(() => {
    const nextHeight = expanded ? reportedCardHeightPx : 0;
    const prev = lastExpandedReportRef.current;
    if (!prev || prev.expanded !== expanded || prev.height !== nextHeight) {
      lastExpandedReportRef.current = { expanded, height: nextHeight };
      onExpandedChange(expanded, nextHeight);
    }
  }, [expanded, reportedCardHeightPx, onExpandedChange]);

  return {
    mode,
    baseMode,
    expanded,
    isMusicActive,
    isCodingActive,
    activeAgents,
    activePage,
    setActivePage,
    subPanel,
    setSubPanel,
    glowSeverity,
    glowKey,
    pillWidthPx,
    cutoutWidthPx,
    expandedHeightPx,
    handlePointerEnter,
    handlePointerLeave,
    toggleExpandedByClick,
    collapseImmediately,
  };
}
