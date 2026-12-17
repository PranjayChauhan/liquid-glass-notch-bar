import type { SystemStatus } from "../../types/ipc";
import { BatteryIcon } from "./BatteryIcon";
import { RollingClock } from "./RollingClock";
import { WifiBarsIcon } from "./WifiBarsIcon";

export interface RestModeViewProps {
  system: SystemStatus;
}

/**
 * Alcove-inspired ultra-minimal Rest Mode pill:
 * Rolling Clock + Tiny 3-bar Wi-Fi Icon + Battery Icon ONLY (strictly no percentage).
 */
export function RestModeView({ system }: RestModeViewProps) {
  return (
    <div className="flex h-full w-full items-center justify-center gap-2.5 px-3.5 text-[var(--glass-text)]">
      <RollingClock className="text-[12.5px]" />

      <span
        aria-hidden="true"
        className="h-2.5 w-px rounded-full bg-current opacity-15"
      />

      <div className="flex items-center gap-2">
        <WifiBarsIcon
          bars={system.wifiBars}
          connected={system.wifiConnected}
        />
        {system.batteryPresent && (
          <BatteryIcon
            percent={system.batteryPercent}
            charging={system.batteryCharging}
          />
        )}
      </div>
    </div>
  );
}

export default RestModeView;
