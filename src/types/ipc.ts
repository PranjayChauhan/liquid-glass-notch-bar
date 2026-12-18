import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// ============================================================================
// Shared Domain Types (1:1 with src-tauri/src/models.rs)
// ============================================================================

export type Wing = "left" | "right";

export type GlassMode = "light-locked" | "auto-windows";

export type AgentStatus = "working" | "needs_input" | "done" | "idle";

export interface AppItem {
  id: string;
  name: string;
  exePath: string;
  args?: string[];
  iconDataUrl?: string;
  wing: Wing;
  pinned: boolean;
  running: boolean;
  focused: boolean;
  hwnd?: number;
}

export interface AppsState {
  leftPinned: AppItem[];
  rightPinned: AppItem[];
  unpinnedRunning: AppItem[];
}

export interface ThemeState {
  isDark: boolean;
  accentHex: string;
  accentRgb: [number, number, number];
  glassMode: GlassMode;
}

export interface SystemStatus {
  wifiConnected: boolean;
  wifiSsid: string;
  wifiBars: 0 | 1 | 2 | 3;
  bluetoothEnabled: boolean;
  batteryPercent: number;
  batteryCharging: boolean;
  batteryPresent: boolean;
  volumePercent: number;
  volumeMuted: boolean;
  micMuted: boolean;
  fullscreenActive: boolean;
}

export interface MediaState {
  playing: boolean;
  hasSession: boolean;
  title: string;
  artist: string;
  albumArtDataUrl?: string;
  dominantColorHex?: string;
  sourceApp?: string;
}

export interface CodingAgent {
  id: string;
  name: "Antigravity" | "OpenCode" | (string & {});
  status: AgentStatus;
  taskSummary: string;
  startedAtMs?: number;
  updatedAtMs: number;
  windowTitle?: string;
  hwnd?: number;
  iconDataUrl?: string;
  launchPath?: string;
}

export interface PinnedAppConfig {
  id: string;
  name: string;
  exePath: string;
  args?: string[];
  wing: Wing;
  iconDataUrl?: string;
}

export interface AppConfig {
  configVersion?: number;
  glassMode: GlassMode;
  hideNativeTaskbar: boolean;
  showStartButton: boolean;
  finishGlowEnabled: boolean;
  leftPinned: PinnedAppConfig[];
  rightPinned: PinnedAppConfig[];
}

export interface HitRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface NotchBoundsPayload {
  expanded: boolean;
  windowHeight: number;
  cutoutWidth?: number;
  pillWidth?: number;
  hitRects: HitRect[];
}

export interface AgentAlertPayload {
  agentId: string;
  agentName: string;
  status: AgentStatus;
  message: string;
  severity: "done" | "needs_input" | "info";
  timestampMs: number;
}

export interface FullscreenChangedPayload {
  fullscreenActive: boolean;
}

// ============================================================================
// IPC Event Registry
// ============================================================================

export const IPC_EVENTS = {
  APPS_UPDATED: "apps-updated",
  SYSTEM_UPDATED: "system-updated",
  THEME_UPDATED: "theme-updated",
  MEDIA_UPDATED: "media-updated",
  AGENTS_UPDATED: "agents-updated",
  AGENT_ALERT: "agent-alert",
  FULLSCREEN_CHANGED: "fullscreen-changed",
} as const;

export interface IpcEventMap {
  [IPC_EVENTS.APPS_UPDATED]: AppsState;
  [IPC_EVENTS.SYSTEM_UPDATED]: SystemStatus;
  [IPC_EVENTS.THEME_UPDATED]: ThemeState;
  [IPC_EVENTS.MEDIA_UPDATED]: MediaState;
  [IPC_EVENTS.AGENTS_UPDATED]: CodingAgent[];
  [IPC_EVENTS.AGENT_ALERT]: AgentAlertPayload;
  [IPC_EVENTS.FULLSCREEN_CHANGED]: FullscreenChangedPayload;
}

export type IpcEventName = keyof IpcEventMap;

// ============================================================================
// Runtime Detection
// ============================================================================

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in window &&
    typeof (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ ===
      "object"
  );
}

// ============================================================================
// Browser Preview Fallback Mock Provider (when __TAURI_INTERNALS__ is absent)
// ============================================================================

type MockListener<T> = (payload: T) => void;

const MOCK_TRACKS: MediaState[] = [
  {
    playing: true,
    hasSession: true,
    title: "Midnight City (Liquid Edit)",
    artist: "M83",
    dominantColorHex: "#38BDF8",
    sourceApp: "Spotify",
  },
  {
    playing: true,
    hasSession: true,
    title: "Resonance",
    artist: "HOME",
    dominantColorHex: "#A78BFA",
    sourceApp: "Spotify",
  },
  {
    playing: true,
    hasSession: true,
    title: "Nightcall",
    artist: "Kavinsky",
    dominantColorHex: "#F472B6",
    sourceApp: "Spotify",
  },
];

function createMockStore() {
  const listeners = new Map<IpcEventName, Set<MockListener<unknown>>>();
  let trackIndex = 0;

  let config: AppConfig = {
    glassMode: "light-locked",
    hideNativeTaskbar: true,
    showStartButton: true,
    finishGlowEnabled: true,
    leftPinned: [
      {
        id: "explorer",
        name: "File Explorer",
        exePath: "C:\\Windows\\explorer.exe",
        wing: "left",
      },
      {
        id: "browser",
        name: "Chrome",
        exePath: "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
        wing: "left",
      },
      {
        id: "terminal",
        name: "Terminal",
        exePath: "wt.exe",
        wing: "left",
      },
    ],
    rightPinned: [
      {
        id: "vscode",
        name: "VS Code",
        exePath: "code.exe",
        wing: "right",
      },
      {
        id: "spotify",
        name: "Spotify",
        exePath: "Spotify.exe",
        wing: "right",
      },
    ],
  };

  let appsState: AppsState = {
    leftPinned: [
      {
        id: "explorer",
        name: "File Explorer",
        exePath: "C:\\Windows\\explorer.exe",
        wing: "left",
        pinned: true,
        running: true,
        focused: false,
        hwnd: 1001,
      },
      {
        id: "browser",
        name: "Chrome",
        exePath: "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
        wing: "left",
        pinned: true,
        running: true,
        focused: true,
        hwnd: 1002,
      },
      {
        id: "terminal",
        name: "Terminal",
        exePath: "wt.exe",
        wing: "left",
        pinned: true,
        running: false,
        focused: false,
      },
    ],
    rightPinned: [
      {
        id: "vscode",
        name: "VS Code",
        exePath: "code.exe",
        wing: "right",
        pinned: true,
        running: true,
        focused: false,
        hwnd: 1003,
      },
      {
        id: "spotify",
        name: "Spotify",
        exePath: "Spotify.exe",
        wing: "right",
        pinned: true,
        running: true,
        focused: false,
        hwnd: 1004,
      },
    ],
    unpinnedRunning: [
      {
        id: "notepad",
        name: "Notepad",
        exePath: "C:\\Windows\\System32\\notepad.exe",
        wing: "right",
        pinned: false,
        running: true,
        focused: false,
        hwnd: 1005,
      },
    ],
  };

  let themeState: ThemeState = {
    isDark: false,
    accentHex: "#0078D4",
    accentRgb: [0, 120, 212],
    glassMode: "light-locked",
  };

  let systemStatus: SystemStatus = {
    wifiConnected: true,
    wifiSsid: "Studio-5G",
    wifiBars: 3,
    bluetoothEnabled: true,
    batteryPercent: 86,
    batteryCharging: true,
    batteryPresent: true,
    volumePercent: 68,
    volumeMuted: false,
    micMuted: false,
    fullscreenActive: false,
  };

  let mediaState: MediaState = { ...MOCK_TRACKS[0] };

  const now = Date.now();
  let codingAgents: CodingAgent[] = [
    {
      id: "antigravity",
      name: "Antigravity",
      status: "working",
      taskSummary: "Refactoring Win32 acrylic glass backdrop & hit-testing",
      startedAtMs: now - 42_000,
      updatedAtMs: now,
      windowTitle: "Antigravity — liquid-glass-notch-bar",
      hwnd: 2001,
    },
    {
      id: "opencode",
      name: "OpenCode",
      status: "idle",
      taskSummary: "Ready for next workspace command",
      updatedAtMs: now - 120_000,
      windowTitle: "OpenCode — terminal",
      hwnd: 2002,
    },
  ];

  function emit<K extends IpcEventName>(event: K, payload: IpcEventMap[K]): void {
    const set = listeners.get(event);
    if (!set) return;
    for (const fn of set) {
      fn(payload);
    }
  }

  function subscribe<K extends IpcEventName>(
    event: K,
    handler: MockListener<IpcEventMap[K]>,
  ): UnlistenFn {
    let set = listeners.get(event);
    if (!set) {
      set = new Set();
      listeners.set(event, set);
    }
    const wrapped = handler as MockListener<unknown>;
    set.add(wrapped);
    return () => {
      set?.delete(wrapped);
    };
  }

  function clone<T>(val: T): T {
    return structuredClone(val);
  }

  return {
    subscribe,
    emit,
    getAppsState(): AppsState {
      return clone(appsState);
    },
    launchOrFocusApp(appId: string, _exePath?: string, _args?: string[], hwnd?: number): void {
      const updateList = (items: AppItem[]) =>
        items.map((item) => {
          const isTarget =
            item.id === appId || (hwnd !== undefined && item.hwnd === hwnd);
          return {
            ...item,
            running: isTarget ? true : item.running,
            focused: isTarget,
            hwnd: isTarget ? (item.hwnd ?? Math.floor(3000 + Math.random() * 5000)) : item.hwnd,
          };
        });
      appsState = {
        leftPinned: updateList(appsState.leftPinned),
        rightPinned: updateList(appsState.rightPinned),
        unpinnedRunning: updateList(appsState.unpinnedRunning),
      };
      emit(IPC_EVENTS.APPS_UPDATED, clone(appsState));
    },
    pinApp(app: PinnedAppConfig): AppsState {
      const targetWingList = app.wing === "left" ? "leftPinned" : "rightPinned";
      const existing = appsState[targetWingList].some((item) => item.id === app.id);
      if (!existing) {
        const runningMatch = appsState.unpinnedRunning.find((u) => u.id === app.id);
        const newItem: AppItem = {
          id: app.id,
          name: app.name,
          exePath: app.exePath,
          args: app.args,
          iconDataUrl: app.iconDataUrl,
          wing: app.wing,
          pinned: true,
          running: runningMatch?.running ?? false,
          focused: runningMatch?.focused ?? false,
          hwnd: runningMatch?.hwnd,
        };
        appsState = {
          ...appsState,
          [targetWingList]: [...appsState[targetWingList], newItem],
          unpinnedRunning: appsState.unpinnedRunning.filter((u) => u.id !== app.id),
        };
        config = {
          ...config,
          [targetWingList]: [...config[targetWingList], app],
        };
      }
      emit(IPC_EVENTS.APPS_UPDATED, clone(appsState));
      return clone(appsState);
    },
    unpinApp(appId: string): AppsState {
      const removed =
        appsState.leftPinned.find((i) => i.id === appId) ??
        appsState.rightPinned.find((i) => i.id === appId);
      appsState = {
        leftPinned: appsState.leftPinned.filter((i) => i.id !== appId),
        rightPinned: appsState.rightPinned.filter((i) => i.id !== appId),
        unpinnedRunning:
          removed && removed.running
            ? [...appsState.unpinnedRunning, { ...removed, pinned: false }]
            : appsState.unpinnedRunning,
      };
      config = {
        ...config,
        leftPinned: config.leftPinned.filter((i) => i.id !== appId),
        rightPinned: config.rightPinned.filter((i) => i.id !== appId),
      };
      emit(IPC_EVENTS.APPS_UPDATED, clone(appsState));
      return clone(appsState);
    },
    closeAppWindow(hwnd: number): void {
      const clearWindow = (items: AppItem[]) =>
        items.map((item) =>
          item.hwnd === hwnd
            ? { ...item, running: false, focused: false, hwnd: undefined }
            : item,
        );
      appsState = {
        leftPinned: clearWindow(appsState.leftPinned),
        rightPinned: clearWindow(appsState.rightPinned),
        unpinnedRunning: appsState.unpinnedRunning.filter((i) => i.hwnd !== hwnd),
      };
      emit(IPC_EVENTS.APPS_UPDATED, clone(appsState));
    },
    getSystemStatus(): SystemStatus {
      return clone(systemStatus);
    },
    getThemeState(): ThemeState {
      return clone(themeState);
    },
    setVolume(percent: number): SystemStatus {
      const clamped = Math.max(0, Math.min(100, Math.round(percent)));
      systemStatus = {
        ...systemStatus,
        volumePercent: clamped,
        volumeMuted: clamped === 0 ? true : false,
      };
      emit(IPC_EVENTS.SYSTEM_UPDATED, clone(systemStatus));
      return clone(systemStatus);
    },
    toggleMute(): SystemStatus {
      systemStatus = { ...systemStatus, volumeMuted: !systemStatus.volumeMuted };
      emit(IPC_EVENTS.SYSTEM_UPDATED, clone(systemStatus));
      return clone(systemStatus);
    },
    toggleMicMute(): SystemStatus {
      systemStatus = { ...systemStatus, micMuted: !systemStatus.micMuted };
      emit(IPC_EVENTS.SYSTEM_UPDATED, clone(systemStatus));
      return clone(systemStatus);
    },
    toggleBluetooth(): SystemStatus {
      systemStatus = {
        ...systemStatus,
        bluetoothEnabled: !systemStatus.bluetoothEnabled,
      };
      emit(IPC_EVENTS.SYSTEM_UPDATED, clone(systemStatus));
      return clone(systemStatus);
    },
    getMediaState(): MediaState {
      return clone(mediaState);
    },
    mediaPlayPause(): MediaState {
      mediaState = { ...mediaState, hasSession: true, playing: !mediaState.playing };
      emit(IPC_EVENTS.MEDIA_UPDATED, clone(mediaState));
      return clone(mediaState);
    },
    mediaNext(): MediaState {
      trackIndex = (trackIndex + 1) % MOCK_TRACKS.length;
      mediaState = { ...MOCK_TRACKS[trackIndex], playing: true };
      emit(IPC_EVENTS.MEDIA_UPDATED, clone(mediaState));
      return clone(mediaState);
    },
    mediaPrevious(): MediaState {
      trackIndex = (trackIndex - 1 + MOCK_TRACKS.length) % MOCK_TRACKS.length;
      mediaState = { ...MOCK_TRACKS[trackIndex], playing: true };
      emit(IPC_EVENTS.MEDIA_UPDATED, clone(mediaState));
      return clone(mediaState);
    },
    getCodingAgents(): CodingAgent[] {
      return clone(codingAgents);
    },
    simulateAgentState(
      agentId: string,
      status: AgentStatus,
      taskSummary?: string,
    ): CodingAgent[] {
      const ts = Date.now();
      let matchedAgent: CodingAgent | undefined;
      codingAgents = codingAgents.map((agent) => {
        if (agent.id !== agentId) return agent;
        matchedAgent = {
          ...agent,
          status,
          taskSummary: taskSummary ?? agent.taskSummary,
          startedAtMs: status === "working" ? (agent.startedAtMs ?? ts) : agent.startedAtMs,
          updatedAtMs: ts,
        };
        return matchedAgent;
      });
      if (!matchedAgent) {
        matchedAgent = {
          id: agentId,
          name: agentId,
          status,
          taskSummary: taskSummary ?? "Simulated agent task",
          startedAtMs: status === "working" ? ts : undefined,
          updatedAtMs: ts,
        };
        codingAgents = [...codingAgents, matchedAgent];
      }
      emit(IPC_EVENTS.AGENTS_UPDATED, clone(codingAgents));
      if (status === "done" || status === "needs_input") {
        emit(IPC_EVENTS.AGENT_ALERT, {
          agentId: matchedAgent.id,
          agentName: matchedAgent.name,
          status,
          message:
            status === "done"
              ? `${matchedAgent.name} finished: ${matchedAgent.taskSummary}`
              : `${matchedAgent.name} needs your input`,
          severity: status,
          timestampMs: ts,
        });
      }
      return clone(codingAgents);
    },
    getConfig(): AppConfig {
      return clone(config);
    },
    updateConfig(nextConfig: AppConfig): AppConfig {
      config = clone(nextConfig);
      themeState = {
        ...themeState,
        glassMode: config.glassMode,
      };
      emit(IPC_EVENTS.THEME_UPDATED, clone(themeState));
      return clone(config);
    },
    setFullscreenPreview(fullscreenActive: boolean): void {
      systemStatus = { ...systemStatus, fullscreenActive };
      emit(IPC_EVENTS.SYSTEM_UPDATED, clone(systemStatus));
      emit(IPC_EVENTS.FULLSCREEN_CHANGED, { fullscreenActive });
    },
  };
}

export const mockStore = createMockStore();

// ============================================================================
// Typed IPC Event Subscription
// ============================================================================

export async function listenIpcEvent<K extends IpcEventName>(
  event: K,
  handler: (payload: IpcEventMap[K]) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return mockStore.subscribe(event, handler);
  }
  return listen<IpcEventMap[K]>(event, (e) => handler(e.payload));
}

// ============================================================================
// Typed IPC Command Wrappers
// ============================================================================

export const ipc = {
  // --- Apps & Launcher ---
  async getAppsState(): Promise<AppsState> {
    if (!isTauriRuntime()) return mockStore.getAppsState();
    return invoke<AppsState>("get_apps_state");
  },

  async launchOrFocusApp(params: {
    appId: string;
    exePath?: string;
    args?: string[];
    hwnd?: number;
  }): Promise<void> {
    if (!isTauriRuntime()) {
      mockStore.launchOrFocusApp(
        params.appId,
        params.exePath,
        params.args,
        params.hwnd,
      );
      return;
    }
    await invoke<void>("launch_or_focus_app", {
      appId: params.appId,
      exePath: params.exePath ?? null,
      args: params.args ?? null,
      hwnd: params.hwnd ?? null,
    });
  },

  async pinApp(app: PinnedAppConfig): Promise<AppsState> {
    if (!isTauriRuntime()) return mockStore.pinApp(app);
    return invoke<AppsState>("pin_app", { app });
  },

  async unpinApp(appId: string): Promise<AppsState> {
    if (!isTauriRuntime()) return mockStore.unpinApp(appId);
    return invoke<AppsState>("unpin_app", { appId });
  },

  async syncWindowsTaskbarPins(): Promise<AppsState> {
    if (!isTauriRuntime()) return mockStore.getAppsState();
    return invoke<AppsState>("sync_windows_taskbar_pins");
  },

  async closeAppWindow(hwnd: number): Promise<void> {
    if (!isTauriRuntime()) {
      mockStore.closeAppWindow(hwnd);
      return;
    }
    await invoke<void>("close_app_window", { hwnd });
  },

  async openStartMenu(): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke<void>("open_start_menu");
  },

  // --- System & Theme ---
  async getSystemStatus(): Promise<SystemStatus> {
    if (!isTauriRuntime()) return mockStore.getSystemStatus();
    return invoke<SystemStatus>("get_system_status");
  },

  async getThemeState(): Promise<ThemeState> {
    if (!isTauriRuntime()) return mockStore.getThemeState();
    return invoke<ThemeState>("get_theme_state");
  },

  async setVolume(percent: number): Promise<SystemStatus> {
    if (!isTauriRuntime()) return mockStore.setVolume(percent);
    return invoke<SystemStatus>("set_volume", {
      percent: Math.max(0, Math.min(100, Math.round(percent))),
    });
  },

  async toggleMute(): Promise<SystemStatus> {
    if (!isTauriRuntime()) return mockStore.toggleMute();
    return invoke<SystemStatus>("toggle_mute");
  },

  async toggleMicMute(): Promise<SystemStatus> {
    if (!isTauriRuntime()) return mockStore.toggleMicMute();
    return invoke<SystemStatus>("toggle_mic_mute");
  },

  async toggleBluetooth(): Promise<SystemStatus> {
    if (!isTauriRuntime()) return mockStore.toggleBluetooth();
    return invoke<SystemStatus>("toggle_bluetooth");
  },

  async openWifiSettings(): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke<void>("open_wifi_settings");
  },

  async openNotificationCenter(): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke<void>("open_notification_center");
  },

  async openSystemTray(): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke<void>("open_system_tray");
  },

  // --- Media ---
  async getMediaState(): Promise<MediaState> {
    if (!isTauriRuntime()) return mockStore.getMediaState();
    return invoke<MediaState>("get_media_state");
  },

  async mediaPlayPause(): Promise<MediaState> {
    if (!isTauriRuntime()) return mockStore.mediaPlayPause();
    return invoke<MediaState>("media_play_pause");
  },

  async mediaNext(): Promise<MediaState> {
    if (!isTauriRuntime()) return mockStore.mediaNext();
    return invoke<MediaState>("media_next");
  },

  async mediaPrevious(): Promise<MediaState> {
    if (!isTauriRuntime()) return mockStore.mediaPrevious();
    return invoke<MediaState>("media_previous");
  },

  // --- Coding Agents ---
  async getCodingAgents(): Promise<CodingAgent[]> {
    if (!isTauriRuntime()) return mockStore.getCodingAgents();
    return invoke<CodingAgent[]>("get_coding_agents");
  },

  async focusAgentWindow(agentId: string, hwnd?: number): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke<void>("focus_agent_window", {
      agentId,
      hwnd: hwnd ?? null,
    });
  },

  async simulateAgentState(
    agentId: string,
    status: AgentStatus,
    taskSummary?: string,
  ): Promise<CodingAgent[]> {
    if (!isTauriRuntime()) {
      return mockStore.simulateAgentState(agentId, status, taskSummary);
    }
    return invoke<CodingAgent[]>("simulate_agent_state", {
      agentId,
      status,
      taskSummary: taskSummary ?? null,
    });
  },

  // --- Config & Notch Bounds ---
  async getConfig(): Promise<AppConfig> {
    if (!isTauriRuntime()) return mockStore.getConfig();
    return invoke<AppConfig>("get_config");
  },

  async updateConfig(config: AppConfig): Promise<AppConfig> {
    if (!isTauriRuntime()) return mockStore.updateConfig(config);
    return invoke<AppConfig>("update_config", { config });
  },

  async setNotchExpandedBounds(bounds: NotchBoundsPayload): Promise<void> {
    if (!isTauriRuntime()) return;
    await invoke<void>("set_notch_expanded_bounds", { bounds });
  },
};
