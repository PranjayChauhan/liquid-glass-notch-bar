import { useEffect, useState } from "react";
import {
  ArrowUpRight,
  Bot,
  Check,
  Copy,
  Sparkles,
  Terminal,
} from "lucide-react";
import { motion } from "motion/react";

import { cn } from "../../lib/cn";
import { ipc, type AgentStatus, type CodingAgent } from "../../types/ipc";

export interface VibeCodingPageProps {
  agents: CodingAgent[];
  isDarkGlass: boolean;
}

const HOOK_ENDPOINT_URL = "http://127.0.0.1:47821/agent-status";

function formatElapsed(startedAtMs: number | undefined, nowMs: number): string {
  if (!startedAtMs) return "00:00";
  const totalSeconds = Math.max(0, Math.floor((nowMs - startedAtMs) / 1000));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;

  if (hours > 0) {
    return `${hours}:${minutes.toString().padStart(2, "0")}:${seconds.toString().padStart(2, "0")}`;
  }
  return `${minutes.toString().padStart(2, "0")}:${seconds.toString().padStart(2, "0")}`;
}

function getStatusPresentation(status: AgentStatus, isDarkGlass: boolean) {
  switch (status) {
    case "working":
      return {
        label: "Working",
        dotColor: "var(--win-accent, var(--accent-hex, #0ea5e9))",
        pulse: true,
        pillBg: isDarkGlass
          ? "rgba(56, 189, 248, 0.16)"
          : "rgba(var(--win-accent-rgb, var(--accent-rgb, 14, 165, 233)), 0.14)",
        pillText: isDarkGlass
          ? "#7dd3fc"
          : "var(--win-accent, var(--accent-hex, #0369a1))",
      };
    case "needs_input":
      return {
        label: "Needs Input",
        dotColor: "#f59e0b",
        pulse: true,
        pillBg: isDarkGlass
          ? "rgba(245, 158, 11, 0.18)"
          : "rgba(245, 158, 11, 0.16)",
        pillText: isDarkGlass ? "#fcd34d" : "#b45309",
      };
    case "done":
      return {
        label: "Done",
        dotColor: "#10b981",
        pulse: false,
        pillBg: isDarkGlass
          ? "rgba(16, 185, 129, 0.18)"
          : "rgba(16, 185, 129, 0.15)",
        pillText: isDarkGlass ? "#6ee7b7" : "#047857",
      };
    case "idle":
    default:
      return {
        label: "Idle",
        dotColor: isDarkGlass ? "rgba(248, 250, 252, 0.35)" : "rgba(15, 23, 42, 0.32)",
        pulse: false,
        pillBg: isDarkGlass ? "rgba(255, 255, 255, 0.08)" : "rgba(15, 23, 42, 0.06)",
        pillText: isDarkGlass ? "rgba(248, 250, 252, 0.65)" : "rgba(15, 23, 42, 0.58)",
      };
  }
}

function AgentGlyph({ name }: { name: string }) {
  const lower = name.toLowerCase();
  if (lower.includes("antigravity")) {
    return <Sparkles className="h-3.5 w-3.5" />;
  }
  if (lower.includes("opencode") || lower.includes("terminal") || lower.includes("cli")) {
    return <Terminal className="h-3.5 w-3.5" />;
  }
  return <Bot className="h-3.5 w-3.5" />;
}

export function VibeCodingPage({ agents, isDarkGlass }: VibeCodingPageProps) {
  const [nowMs, setNowMs] = useState(() => Date.now());
  const [copiedHook, setCopiedHook] = useState(false);

  const hasTickingAgent = agents.some(
    (a) =>
      (a.status === "working" || a.status === "needs_input") &&
      a.startedAtMs !== undefined,
  );

  useEffect(() => {
    if (!hasTickingAgent) return;
    setNowMs(Date.now());
    const id = window.setInterval(() => setNowMs(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [hasTickingAgent]);

  const handleCopyHook = async () => {
    try {
      await navigator.clipboard.writeText(HOOK_ENDPOINT_URL);
      setCopiedHook(true);
      window.setTimeout(() => setCopiedHook(false), 1600);
    } catch {
      // Fallback if clipboard API is unavailable
    }
  };

  return (
    <div className="flex h-[166px] w-full flex-col justify-between px-3.5 py-2">
      {/* Stacked glass mini-cards */}
      <div
        className="flex flex-1 flex-col gap-1.5 overflow-y-auto pr-0.5 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
        data-notch-scroll-vertical="true"
      >
        {agents.length === 0 ? (
          <div className="flex flex-1 flex-col items-center justify-center text-center">
            <p className="text-[12.5px] font-medium text-[var(--glass-text)]">
              No coding agents connected
            </p>
            <p className="mt-0.5 text-[11px] text-[var(--glass-text-muted)]">
              Open Antigravity or OpenCode to track live progress here.
            </p>
          </div>
        ) : (
          agents.map((agent) => {
            const statusStyle = getStatusPresentation(agent.status, isDarkGlass);
            const showTimer =
              (agent.status === "working" || agent.status === "needs_input") &&
              agent.startedAtMs !== undefined;

            return (
              <motion.button
                key={agent.id}
                type="button"
                whileHover={{ y: -0.5 }}
                whileTap={{ scale: 0.985 }}
                transition={{ type: "spring", stiffness: 520, damping: 34 }}
                onClick={() => void ipc.focusAgentWindow(agent.id, agent.hwnd)}
                className={cn(
                  "group flex w-full items-center gap-2.5 rounded-2xl border px-2.5 py-2 text-left transition-colors cursor-pointer",
                  isDarkGlass
                    ? "border-white/10 bg-white/[0.06] hover:bg-white/[0.11]"
                    : "border-white/80 bg-white/60 hover:bg-white/85 shadow-[inset_0_1px_0_rgba(255,255,255,0.85)]",
                )}
              >
                {/* Agent icon badge */}
                <div
                  className={cn(
                    "flex h-8 w-8 shrink-0 items-center justify-center rounded-xl border",
                    isDarkGlass
                      ? "border-white/12 bg-white/10 text-white/90"
                      : "border-white/90 bg-white/85 text-slate-700 shadow-xs",
                  )}
                >
                  <AgentGlyph name={agent.name} />
                </div>

                {/* Middle: Name + state pill + short task summary */}
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="truncate text-[12.5px] font-semibold leading-tight text-[var(--glass-text)]">
                      {agent.name}
                    </span>

                    <span
                      className="inline-flex shrink-0 items-center gap-1 rounded-full px-1.5 py-[2px] text-[10px] font-semibold leading-none"
                      style={{
                        backgroundColor: statusStyle.pillBg,
                        color: statusStyle.pillText,
                      }}
                    >
                      <span className="relative flex h-1.5 w-1.5 items-center justify-center">
                        {statusStyle.pulse && (
                          <motion.span
                            aria-hidden="true"
                            className="absolute inline-flex h-full w-full rounded-full"
                            style={{ backgroundColor: statusStyle.dotColor }}
                            animate={{ scale: [1, 2.2, 1], opacity: [0.6, 0, 0.6] }}
                            transition={{
                              duration: 1.8,
                              repeat: Infinity,
                              ease: "easeOut",
                            }}
                          />
                        )}
                        <span
                          className="relative inline-flex h-1.5 w-1.5 rounded-full"
                          style={{ backgroundColor: statusStyle.dotColor }}
                        />
                      </span>
                      {statusStyle.label}
                    </span>
                  </div>

                  <p className="mt-0.5 truncate text-[11px] text-[var(--glass-text-muted)]">
                    {agent.taskSummary || agent.windowTitle || "Ready"}
                  </p>
                </div>

                {/* Right: Live elapsed timer + focus jump arrow */}
                <div className="flex shrink-0 flex-col items-end justify-center gap-0.5">
                  {showTimer ? (
                    <span className="font-mono text-[11px] font-medium tabular-nums text-[var(--glass-text-muted)]">
                      {formatElapsed(agent.startedAtMs, nowMs)}
                    </span>
                  ) : (
                    <span className="text-[10px] text-[var(--glass-text-muted)] opacity-60">
                      Jump
                    </span>
                  )}
                  <ArrowUpRight className="h-3.5 w-3.5 text-[var(--glass-text-muted)] opacity-50 transition-all group-hover:translate-x-[1px] group-hover:-translate-y-[1px] group-hover:opacity-100" />
                </div>
              </motion.button>
            );
          })
        )}
      </div>

      {/* Subtle footer to copy local hook endpoint */}
      <div className="mt-1.5 flex items-center justify-between px-1">
        <span className="truncate font-mono text-[10px] text-[var(--glass-text-muted)] opacity-75">
          {HOOK_ENDPOINT_URL}
        </span>
        <button
          type="button"
          onClick={() => void handleCopyHook()}
          className={cn(
            "inline-flex shrink-0 items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-medium transition-colors cursor-pointer",
            isDarkGlass
              ? "text-white/75 hover:bg-white/10 hover:text-white"
              : "text-slate-600 hover:bg-slate-900/[0.06] hover:text-slate-900",
          )}
          title="Copy local agent hook endpoint"
        >
          {copiedHook ? (
            <>
              <Check className="h-3 w-3 text-emerald-500" />
              <span className="text-emerald-600 dark:text-emerald-400">Copied</span>
            </>
          ) : (
            <>
              <Copy className="h-3 w-3" />
              <span>Copy hook</span>
            </>
          )}
        </button>
      </div>
    </div>
  );
}

export default VibeCodingPage;
