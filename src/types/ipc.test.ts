import { describe, expect, it } from "vitest";
import { IPC_EVENTS, ipc, isTauriRuntime, listenIpcEvent } from "./ipc";

describe("IPC contract & browser preview fallback", () => {
  it("detects non-Tauri runtime in node/browser preview", () => {
    expect(isTauriRuntime()).toBe(false);
  });

  it("loads initial state cleanly from mock provider", async () => {
    const [apps, system, theme, media, agents, config] = await Promise.all([
      ipc.getAppsState(),
      ipc.getSystemStatus(),
      ipc.getThemeState(),
      ipc.getMediaState(),
      ipc.getCodingAgents(),
      ipc.getConfig(),
    ]);

    expect(apps.leftPinned.length).toBeGreaterThan(0);
    expect(apps.rightPinned.length).toBeGreaterThan(0);
    expect(system.volumePercent).toBeGreaterThanOrEqual(0);
    expect(theme.glassMode).toBe("light-locked");
    expect(media.hasSession).toBe(true);
    expect(agents.length).toBeGreaterThanOrEqual(2);
    expect(config.glassMode).toBe("light-locked");
  });

  it("emits agents-updated and agent-alert when simulating done state", async () => {
    const alerts: string[] = [];
    const unlisten = await listenIpcEvent(IPC_EVENTS.AGENT_ALERT, (payload) => {
      alerts.push(`${payload.agentId}:${payload.status}`);
    });

    const updated = await ipc.simulateAgentState(
      "antigravity",
      "done",
      "Finished IPC scaffold verification",
    );

    unlisten();

    const ag = updated.find((a) => a.id === "antigravity");
    expect(ag?.status).toBe("done");
    expect(alerts).toEqual(["antigravity:done"]);
  });
});
