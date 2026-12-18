import { motion } from "motion/react";

import type { CodingAgent } from "../../types/ipc";
import { AgentLogo } from "./AgentLogo";

export interface PeekCodingViewProps {
  activeAgents: CodingAgent[];
}

/**
 * Single-Task Auto-Peek (Vibe Coding Only):
 * Calm live status pill showing active agent name(s) with a breathing status dot.
 */
export function PeekCodingView({ activeAgents }: PeekCodingViewProps) {
  const needsInput = activeAgents.some((a) => a.status === "needs_input");
  const primary =
    activeAgents.find((a) => a.status === "needs_input") ?? activeAgents[0];

  const label =
    activeAgents.length <= 1
      ? (primary?.name ?? "Agent")
      : activeAgents.length === 2
        ? `${activeAgents[0].name} · ${activeAgents[1].name}`
        : `${primary?.name ?? "Agent"} +${activeAgents.length - 1}`;

  const dotColor = needsInput
    ? "#f59e0b"
    : "var(--win-accent, var(--accent-hex, #0ea5e9))";

  return (
    <div className="flex h-full w-full items-center justify-between gap-2 px-2.5 text-[var(--glass-text)]">
      {/* Left: Real agent logo + live status dot + agent name(s) */}
      <div className="flex min-w-0 items-center gap-1.5">
        {primary && (
          <div className="relative flex shrink-0 items-center justify-center">
            <AgentLogo agent={primary} size="sm" />
            <motion.span
              aria-hidden="true"
              className="absolute -right-0.5 -bottom-0.5 h-2 w-2 rounded-full ring-[1.5px] ring-black/60"
              style={{ backgroundColor: dotColor }}
              animate={{ scale: [1, 1.35, 1], opacity: [1, 0.72, 1] }}
              transition={{ duration: 1.9, repeat: Infinity, ease: "easeInOut" }}
            />
          </div>
        )}

        <span className="truncate text-[12px] font-semibold tracking-[-0.01em]">
          {label}
        </span>
      </div>

      {/* Right: Crisp calm status word */}
      <span
        className="shrink-0 rounded-full px-2 py-[2px] text-[10.5px] font-medium leading-none tracking-[0.01em]"
        style={{
          backgroundColor: needsInput
            ? "rgba(245, 158, 11, 0.16)"
            : "rgba(var(--win-accent-rgb, var(--accent-rgb, 14, 165, 233)), 0.14)",
          color: needsInput
            ? "#b45309"
            : "var(--win-accent, var(--accent-hex, #0284c7))",
        }}
      >
        {needsInput ? "Input" : "Working"}
      </span>
    </div>
  );
}

export default PeekCodingView;
