import { describe, expect, it } from "vitest";

import type {
  AgentAlertPayload,
  CodingAgent,
  MediaState,
} from "../../types/ipc";
import {
  CUTOUT_BREATHING_MARGIN_PX,
  PILL_WIDTHS,
  getActiveCodingAgents,
  getCutoutWidthForMode,
  getPillWidthForMode,
  isMusicActivityActive,
  resolveAlertGlow,
  resolveBaseMode,
  resolveNotchMode,
  resolveSmartDefaultPage,
} from "./useNotchState";

const IDLE_MEDIA: MediaState = {
  playing: false,
  hasSession: false,
  title: "",
  artist: "",
};

const PAUSED_MEDIA: MediaState = {
  playing: false,
  hasSession: true,
  title: "Resonance",
  artist: "HOME",
};

const PLAYING_MEDIA: MediaState = {
  playing: true,
  hasSession: true,
  title: "Midnight City",
  artist: "M83",
  dominantColorHex: "#38BDF8",
  sourceApp: "Spotify",
};

const IDLE_AGENT: CodingAgent = {
  id: "opencode",
  name: "OpenCode",
  status: "idle",
  taskSummary: "Waiting for next prompt",
  updatedAtMs: 1_000,
};

const DONE_AGENT: CodingAgent = {
  id: "antigravity",
  name: "Antigravity",
  status: "done",
  taskSummary: "Built top bar layout",
  updatedAtMs: 2_000,
};

const WORKING_AGENT: CodingAgent = {
  id: "antigravity",
  name: "Antigravity",
  status: "working",
  taskSummary: "Refactoring Win32 acrylic glass",
  startedAtMs: 1_000,
  updatedAtMs: 3_000,
};

const NEEDS_INPUT_AGENT: CodingAgent = {
  id: "opencode",
  name: "OpenCode",
  status: "needs_input",
  taskSummary: "Confirm database migration",
  startedAtMs: 1_500,
  updatedAtMs: 3_500,
};

describe("Notch state machine (useNotchState)", () => {
  describe("activity detection helpers", () => {
    it("treats music as active only when hasSession AND playing are both true", () => {
      expect(isMusicActivityActive(IDLE_MEDIA)).toBe(false);
      expect(isMusicActivityActive(PAUSED_MEDIA)).toBe(false);
      expect(
        isMusicActivityActive({ ...IDLE_MEDIA, playing: true, hasSession: false }),
      ).toBe(false);
      expect(isMusicActivityActive(PLAYING_MEDIA)).toBe(true);
    });

    it("filters active coding agents to working and needs_input only", () => {
      const agents = [IDLE_AGENT, DONE_AGENT, WORKING_AGENT, NEEDS_INPUT_AGENT];
      const active = getActiveCodingAgents(agents);
      expect(active.map((a) => a.id)).toEqual(["antigravity", "opencode"]);
    });
  });

  describe("core mode rule (Rest vs Single-Task Auto-Peek vs Multi-Task Rest)", () => {
    it("defaults to rest mode when neither music nor coding is active", () => {
      expect(resolveBaseMode(IDLE_MEDIA, [])).toBe("rest");
      expect(resolveBaseMode(PAUSED_MEDIA, [IDLE_AGENT, DONE_AGENT])).toBe("rest");
    });

    it("enters peek-music when ONLY music is actively playing", () => {
      expect(resolveBaseMode(PLAYING_MEDIA, [])).toBe("peek-music");
      expect(resolveBaseMode(PLAYING_MEDIA, [IDLE_AGENT, DONE_AGENT])).toBe(
        "peek-music",
      );
    });

    it("enters peek-coding when ONLY coding agents are active", () => {
      expect(resolveBaseMode(IDLE_MEDIA, [WORKING_AGENT])).toBe("peek-coding");
      expect(resolveBaseMode(PAUSED_MEDIA, [NEEDS_INPUT_AGENT])).toBe(
        "peek-coding",
      );
      expect(
        resolveBaseMode(IDLE_MEDIA, [WORKING_AGENT, NEEDS_INPUT_AGENT]),
      ).toBe("peek-coding");
    });

    it("MUST stay in calm rest mode when 2+ task types run simultaneously (music + coding)", () => {
      expect(resolveBaseMode(PLAYING_MEDIA, [WORKING_AGENT])).toBe("rest");
      expect(resolveBaseMode(PLAYING_MEDIA, [NEEDS_INPUT_AGENT])).toBe("rest");
      expect(
        resolveBaseMode(PLAYING_MEDIA, [WORKING_AGENT, NEEDS_INPUT_AGENT]),
      ).toBe("rest");
    });

    it("resolves to expanded whenever hovered/expanded is true regardless of background tasks", () => {
      expect(resolveNotchMode(IDLE_MEDIA, [], true)).toBe("expanded");
      expect(resolveNotchMode(PLAYING_MEDIA, [], true)).toBe("expanded");
      expect(resolveNotchMode(IDLE_MEDIA, [WORKING_AGENT], true)).toBe("expanded");
      expect(resolveNotchMode(PLAYING_MEDIA, [WORKING_AGENT], true)).toBe(
        "expanded",
      );
    });
  });

  describe("Smart Context First default page selection", () => {
    it("opens straight to page 0 (Music) when ONLY music is active", () => {
      expect(resolveSmartDefaultPage(PLAYING_MEDIA, [])).toBe(0);
      expect(resolveSmartDefaultPage(PLAYING_MEDIA, [IDLE_AGENT])).toBe(0);
    });

    it("opens straight to page 1 (Vibe Coding) when ONLY coding is active", () => {
      expect(resolveSmartDefaultPage(IDLE_MEDIA, [WORKING_AGENT])).toBe(1);
      expect(resolveSmartDefaultPage(PAUSED_MEDIA, [NEEDS_INPUT_AGENT])).toBe(1);
    });

    it("opens straight to page 2 (Quick Tools) when BOTH music and coding are active", () => {
      expect(resolveSmartDefaultPage(PLAYING_MEDIA, [WORKING_AGENT])).toBe(2);
      expect(resolveSmartDefaultPage(PLAYING_MEDIA, [NEEDS_INPUT_AGENT])).toBe(2);
    });

    it("opens straight to page 2 (Quick Tools) when NEITHER is active", () => {
      expect(resolveSmartDefaultPage(IDLE_MEDIA, [])).toBe(2);
      expect(resolveSmartDefaultPage(PAUSED_MEDIA, [IDLE_AGENT, DONE_AGENT])).toBe(
        2,
      );
    });
  });

  describe("cutout width calculations", () => {
    it("returns compact rest width and gently wider peek widths plus breathing margin", () => {
      expect(getPillWidthForMode("rest")).toBe(PILL_WIDTHS.rest);
      expect(getPillWidthForMode("peek-music")).toBeGreaterThan(
        getPillWidthForMode("rest"),
      );
      expect(getPillWidthForMode("peek-coding")).toBeGreaterThan(
        getPillWidthForMode("rest"),
      );

      expect(getCutoutWidthForMode("rest")).toBe(
        PILL_WIDTHS.rest + CUTOUT_BREATHING_MARGIN_PX,
      );
      expect(getCutoutWidthForMode("peek-music")).toBe(
        PILL_WIDTHS["peek-music"] + CUTOUT_BREATHING_MARGIN_PX,
      );
      expect(getCutoutWidthForMode("peek-coding")).toBe(
        PILL_WIDTHS["peek-coding"] + CUTOUT_BREATHING_MARGIN_PX,
      );
    });
  });

  describe("subtle 2-second finish glow trigger", () => {
    const doneAlert: AgentAlertPayload = {
      agentId: "antigravity",
      agentName: "Antigravity",
      status: "done",
      message: "Antigravity finished refactoring",
      severity: "done",
      timestampMs: 10_000,
    };

    const needsInputAlert: AgentAlertPayload = {
      agentId: "opencode",
      agentName: "OpenCode",
      status: "needs_input",
      message: "OpenCode needs your approval",
      severity: "needs_input",
      timestampMs: 11_000,
    };

    const infoAlert: AgentAlertPayload = {
      agentId: "antigravity",
      agentName: "Antigravity",
      status: "working",
      message: "Started task",
      severity: "info",
      timestampMs: 12_000,
    };

    it("triggers done and needs_input glows when finishGlowEnabled is true", () => {
      expect(resolveAlertGlow(doneAlert, true)).toBe("done");
      expect(resolveAlertGlow(needsInputAlert, true)).toBe("needs_input");
    });

    it("ignores info alerts and suppresses glow when finishGlowEnabled is false", () => {
      expect(resolveAlertGlow(infoAlert, true)).toBeNull();
      expect(resolveAlertGlow(doneAlert, false)).toBeNull();
      expect(resolveAlertGlow(needsInputAlert, false)).toBeNull();
      expect(resolveAlertGlow(null, true)).toBeNull();
    });

    it("does NOT force the notch out of Rest Mode when a finish alert arrives", () => {
      expect(resolveAlertGlow(doneAlert, true)).toBe("done");
      expect(resolveBaseMode(IDLE_MEDIA, [DONE_AGENT])).toBe("rest");
      expect(resolveBaseMode(PLAYING_MEDIA, [WORKING_AGENT])).toBe("rest");
    });
  });
});
