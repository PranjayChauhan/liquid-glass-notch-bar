import type { AppsState, SystemStatus, ThemeState } from "../../types/ipc";
import { cn } from "../../lib/cn";

export interface TopBarProps {
  apps: AppsState;
  system: SystemStatus;
  theme: ThemeState;
  children?: React.ReactNode;
  className?: string;
}

/**
 * Placeholder TopBar shell ready for the TopBar UI worker.
 * Renders left/right app wings flanking the centered Dynamic Island Notch slot.
 */
export function TopBar({
  apps,
  system,
  theme,
  children,
  className,
}: TopBarProps) {
  return (
    <header
      data-glass-theme={
        theme.glassMode === "auto-windows" && theme.isDark ? "dark" : "light"
      }
      className={cn(
        "liquid-glass-surface relative flex h-12 w-full items-center justify-between px-4 text-xs",
        className,
      )}
    >
      <div className="flex items-center gap-2">
        {apps.leftPinned.map((app) => (
          <span
            key={app.id}
            className={cn(
              "rounded-full px-2.5 py-1 font-medium transition-colors",
              app.focused
                ? "bg-black/10 text-[var(--glass-text)]"
                : "text-[var(--glass-text-muted)]",
            )}
          >
            {app.name}
          </span>
        ))}
      </div>

      <div className="flex items-center justify-center">{children}</div>

      <div className="flex items-center gap-3 text-[var(--glass-text-muted)]">
        <div className="flex items-center gap-2">
          {apps.rightPinned.map((app) => (
            <span key={app.id} className="rounded-full px-2 py-1 font-medium">
              {app.name}
            </span>
          ))}
        </div>
        <span className="tabular-nums">
          Vol {system.volumeMuted ? "Muted" : `${system.volumePercent}%`}
        </span>
        {system.batteryPresent && (
          <span className="tabular-nums">{system.batteryPercent}%</span>
        )}
      </div>
    </header>
  );
}

export default TopBar;
