import { useEffect, useState } from "react";
import { ArrowUpRight } from "lucide-react";
import { motion } from "motion/react";

import { cn } from "../../lib/cn";
import { ipc, type CodingAgent } from "../../types/ipc";
import { AgentLogo } from "./AgentLogo";

export interface VibeCodingPageProps {
  agents: CodingAgent[];
  isDarkGlass: boolean;
}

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

function getStatusPresentation(
  agent: CodingAgent,
  isDarkGlass: boolean,
) {
  const isOpen = agent.hwnd !== undefined;

  switch (agent.status) {
    case "working":
      return {
        label: "Working",
        dotColor: "var(--win-accent, #38bdf8)",
        pulse: true,
        pillBg: isDarkGlass
          ? "rgba(56, 189, 248, 0.16)"
          : "rgba(var(--win-accent-rgb, 14, 165, 233), 0.14)",
        pillText: isDarkGlass
          ? "#7dd3fc"
          : "var(--win-accent, #0284c7)",
      };
    case "needs_input":
      return {
        label: "Needs Input",
        dotColor: "#f59e0b",
        pulse: true,
        pillBg: "rgba(245, 158, 11, 0.16)",
        pillText: isDarkGlass ? "#fcd34d" : "#b45309",
      };
    case "done":
      return {
        label: "Done",
        dotColor: "#10b981",
        pulse: false,
        pillBg: "rgba(16, 185, 129, 0.16)",
        pillText: isDarkGlass ? "#6ee7b7" : "#047857",
      };
    case "idle":
    default:
      return isOpen
        ? {
            label: "Open",
            dotColor: isDarkGlass ? "#a78bfa" : "#6366f1",
            pulse: false,
            pillBg: isDarkGlass
              ? "rgba(167, 139, 250, 0.14)"
              : "rgba(99, 102, 241, 0.12)",
            pillText: isDarkGlass ? "#c4b5fd" : "#4f46e5",
          }
        : {
            label: "Idle",
            dotColor: isDarkGlass
              ? "rgba(248, 250, 252, 0.30)"
              : "rgba(15, 23, 42, 0.28)",
            pulse: false,
            pillBg: isDarkGlass
              ? "rgba(255, 255, 255, 0.06)"
              : "rgba(15, 23, 42, 0.055)",
            pillText: isDarkGlass
              ? "rgba(248, 250, 252, 0.52)"
              : "rgba(15, 23, 42, 0.50)",
          };
  }
}

/**
 * Vibe Island-inspired live coding agent hub.
 * Auto-discovers every installed coding agent on this laptop with real app/brand logos.
 */
export function VibeCodingPage({ agents, isDarkGlass }: VibeCodingPageProps) {
  const [nowMs, setNowMs] = useState(() => Date.now());

  const activeCount = agents.filter(
    (a) => a.status === "working" || a.status === "needs_input",
  ).length;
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

  return (
    <div className="flex h-[168px] w-full flex-col px-3.5 pt-1 pb-2">
      {/* Subtle live status header */}
      <div className="mb-1.5 flex items-center justify-between px-1">
        <div className="flex items-center gap-1.5">
          <span
            className="h-1.5 w-1.5 rounded-full"
            style={{
              backgroundColor:
                activeCount > 0
                  ? "var(--win-accent, #38bdf8)"
                  : isDarkGlass
                    ? "rgba(255,255,255,0.28)"
                    : "rgba(15,23,42,0.25)",
            }}
          />
          <span className="text-[11px] font-medium text-[var(--glass-text-muted)]">
            {activeCount > 0
              ? `${activeCount} active · ${agents.length} detected`
              : `${agents.length} coding ${agents.length === 1 ? "agent" : "agents"} detected`}
          </span>
        </div>
        <span className="text-[10.5px] text-[var(--glass-text-muted)] opacity-65">
          {agents.length > 2 ? "Scroll · Click to open" : "Click to open"}
        </span>
      </div>

      {/* Sculpted tonal agent cards */}
      <div
        className="flex flex-1 flex-col gap-1.5 overflow-y-auto pb-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
        data-notch-scroll-vertical="true"
      >
        {agents.map((agent) => {
          const statusStyle = getStatusPresentation(agent, isDarkGlass);
          const isWorking = agent.status === "working";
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
                "group relative flex w-full shrink-0 items-center gap-2.5 overflow-hidden rounded-[14px] px-2.5 py-2 text-left transition-colors cursor-pointer",
                isWorking
                  ? isDarkGlass
                    ? "bg-white/[0.095] hover:bg-white/[0.13]"
                    : "bg-white/90 hover:bg-white shadow-[0_2px_10px_rgba(15,23,42,0.06)]"
                  : isDarkGlass
                    ? "bg-white/[0.05] hover:bg-white/[0.085]"
                    : "bg-slate-900/[0.04] hover:bg-slate-900/[0.07]",
              )}
            >
              {/* Soft animated activity shimmer bar along the bottom when working */}
              {isWorking && (
                <motion.span
                  aria-hidden="true"
                  className="pointer-events-none absolute bottom-0 left-0 h-[2px] w-2/5 rounded-full"
                  style={{
                    background:
                      "linear-gradient(90deg, transparent, var(--win-accent, #38bdf8), transparent)",
                  }}
                  animate={{ x: ["-100%", "340%"] }}
                  transition={{ duration: 2.1, repeat: Infinity, ease: "easeInOut" }}
                />
              )}

              <AgentLogo
                agent={agent}
                size="md"
                isDarkGlass={isDarkGlass}
              />

              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2">
                  <span className="truncate text-[13px] font-semibold leading-tight text-[var(--glass-text)]">
                    {agent.name}
                  </span>

                  <span
                    className="inline-flex shrink-0 items-center gap-1 rounded-full px-2 py-[2.5px] text-[10px] font-semibold leading-none"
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
                          animate={{ scale: [1, 2.2, 1], opacity: [0.65, 0, 0.65] }}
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

                <p className="mt-0.5 truncate text-[11.5px] text-[var(--glass-text-muted)]">
                  {agent.taskSummary || agent.windowTitle || "Not running"}
                </p>
              </div>

              <div className="flex shrink-0 flex-col items-end justify-center gap-1">
                {showTimer && (
                  <span className="font-mono text-[11px] font-medium tabular-nums text-[var(--glass-text-secondary)]">
                    {formatElapsed(agent.startedAtMs, nowMs)}
                  </span>
                )}
                <ArrowUpRight className="h-3.5 w-3.5 text-[var(--glass-text-muted)] opacity-45 transition-all group-hover:translate-x-[1px] group-hover:-translate-y-[1px] group-hover:opacity-100" />
              </div>
            </motion.button>
          );
        })}
      </div>
    </div>
  );
}

export default VibeCodingPage;
