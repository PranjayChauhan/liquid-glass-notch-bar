import { useEffect, useState } from "react";

import { Notch } from "./components/Notch";
import { TopBar } from "./components/TopBar";
import {
  IPC_EVENTS,
  ipc,
  listenIpcEvent,
  type AgentAlertPayload,
  type AppsState,
  type CodingAgent,
  type MediaState,
  type SystemStatus,
  type ThemeState,
} from "./types/ipc";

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

export function App() {
  const [apps, setApps] = useState<AppsState>(EMPTY_APPS);
  const [system, setSystem] = useState<SystemStatus>(DEFAULT_SYSTEM);
  const [theme, setTheme] = useState<ThemeState>(DEFAULT_THEME);
  const [media, setMedia] = useState<MediaState>(EMPTY_MEDIA);
  const [agents, setAgents] = useState<CodingAgent[]>([]);
  const [activeAlert, setActiveAlert] = useState<AgentAlertPayload | null>(null);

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
      ] = await Promise.all([
        ipc.getAppsState(),
        ipc.getSystemStatus(),
        ipc.getThemeState(),
        ipc.getMediaState(),
        ipc.getCodingAgents(),
      ]);

      if (!mounted) return;
      setApps(initialApps);
      setSystem(initialSystem);
      setTheme(initialTheme);
      setMedia(initialMedia);
      setAgents(initialAgents);

      const registrations = await Promise.all([
        listenIpcEvent(IPC_EVENTS.APPS_UPDATED, setApps),
        listenIpcEvent(IPC_EVENTS.SYSTEM_UPDATED, setSystem),
        listenIpcEvent(IPC_EVENTS.THEME_UPDATED, setTheme),
        listenIpcEvent(IPC_EVENTS.MEDIA_UPDATED, setMedia),
        listenIpcEvent(IPC_EVENTS.AGENTS_UPDATED, setAgents),
        listenIpcEvent(IPC_EVENTS.AGENT_ALERT, (alert) => {
          setActiveAlert(alert);
          window.setTimeout(() => {
            setActiveAlert((curr) =>
              curr?.timestampMs === alert.timestampMs ? null : curr,
            );
          }, 2000);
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
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  if (system.fullscreenActive) {
    return null;
  }

  return (
    <main className="relative h-full w-full bg-transparent">
      <TopBar apps={apps} system={system} theme={theme}>
        <Notch media={media} agents={agents} activeAlert={activeAlert} />
      </TopBar>
    </main>
  );
}

export default App;
