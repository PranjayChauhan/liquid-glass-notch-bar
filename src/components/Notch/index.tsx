import type {
  AgentAlertPayload,
  CodingAgent,
  MediaState,
} from "../../types/ipc";
import { cn } from "../../lib/cn";

export interface NotchProps {
  media: MediaState;
  agents: CodingAgent[];
  activeAlert: AgentAlertPayload | null;
  className?: string;
}

/**
 * Placeholder Notch shell ready for the Dynamic Island / Notch UI worker.
 */
export function Notch({ media, agents, activeAlert, className }: NotchProps) {
  const workingCount = agents.filter((a) => a.status === "working").length;

  return (
    <div
      className={cn(
        "liquid-glass-pill flex h-9 min-w-[220px] items-center justify-between gap-3 rounded-full px-4 text-xs font-medium",
        activeAlert && "ring-2 ring-sky-400/80",
        className,
      )}
    >
      <span className="truncate max-w-[150px]">
        {media.hasSession ? `${media.title} — ${media.artist}` : "Liquid Notch"}
      </span>
      <span className="text-[11px] text-[var(--glass-text-muted)] tabular-nums">
        {workingCount > 0 ? `${workingCount} agent active` : "Idle"}
      </span>
    </div>
  );
}

export default Notch;
