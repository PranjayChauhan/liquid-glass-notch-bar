import { Bot } from "lucide-react";

import { cn } from "../../lib/cn";
import type { CodingAgent } from "../../types/ipc";

export interface AgentLogoProps {
  agent: Pick<CodingAgent, "id" | "name" | "iconDataUrl" | "status">;
  size?: "sm" | "md";
  isDarkGlass?: boolean;
}

/**
 * Renders the real extracted Windows application logo (`iconDataUrl`) for desktop & Store
 * coding agents (Antigravity, Claude, T3 Code, Hermes, Gemini, Cursor, Windsurf), or a crisp
 * authentic brand SVG mark for CLI-only agents (OpenCode, Codex, Kilo Code, Factory Droid, Pi, etc.).
 */
export function AgentLogo({
  agent,
  size = "md",
  isDarkGlass = true,
}: AgentLogoProps) {
  const isSm = size === "sm";
  const boxClass = isSm
    ? "h-[18px] w-[18px] rounded-[5px]"
    : "h-9 w-9 rounded-[11px]";
  const imgClass = isSm ? "h-[15px] w-[15px]" : "h-[24px] w-[24px]";
  const svgClass = isSm ? "h-3 w-3" : "h-[21px] w-[21px]";

  // 1. Real native Windows 48x48 icon extracted from the installed .exe / Store app
  if (agent.iconDataUrl) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center overflow-hidden",
          boxClass,
          isSm
            ? "bg-transparent"
            : isDarkGlass
              ? "bg-white/[0.08] shadow-[inset_0_1px_0_rgba(255,255,255,0.08)]"
              : "bg-white/85 shadow-[0_1px_3px_rgba(15,23,42,0.08)]",
        )}
      >
        <img
          src={agent.iconDataUrl}
          alt={agent.name}
          draggable={false}
          className={cn("object-contain select-none", imgClass)}
        />
      </div>
    );
  }

  const key = `${agent.id} ${agent.name}`.toLowerCase();

  // 2. OpenCode — authentic nested geometric block logo (opencode.ai)
  if (key.includes("opencode")) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center shadow-xs",
          boxClass,
        )}
        style={{ background: "linear-gradient(145deg, #1e222b 0%, #0d0f14 100%)" }}
      >
        <svg viewBox="0 0 24 24" className={svgClass} fill="none" aria-hidden="true">
          <path
            d="M5 4.5H19V19.5H5V4.5Z"
            stroke="#F8FAFC"
            strokeWidth="2.4"
            strokeLinejoin="miter"
          />
          <rect x="9" y="8.5" width="6" height="7" fill="#94A3B8" />
        </svg>
      </div>
    );
  }

  // 3. OpenAI Codex — authentic interwoven 6-petal blossom mark
  if (key.includes("codex") || key.includes("openai")) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center shadow-xs",
          boxClass,
        )}
        style={{ background: "linear-gradient(145deg, #171923 0%, #090a0f 100%)" }}
      >
        <svg viewBox="0 0 24 24" className={svgClass} fill="none" aria-hidden="true">
          <g stroke="#FFFFFF" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round">
            <circle cx="12" cy="12" r="2.7" />
            <path d="M12 3.2c2.1 0 3.7 1.3 4.1 3.2.2 1-.1 2-.7 2.8" />
            <path d="M19.6 7.6c1 1.8.6 3.9-.8 5.1-.8.7-1.8 1-2.8.8" />
            <path d="M19.6 16.4c-1 1.8-3 2.6-4.9 2.1-1-.3-1.8-1-2.2-1.9" />
            <path d="M12 20.8c-2.1 0-3.7-1.3-4.1-3.2-.2-1 .1-2 .7-2.8" />
            <path d="M4.4 16.4c-1-1.8-.6-3.9.8-5.1.8-.7 1.8-1 2.8-.8" />
            <path d="M4.4 7.6c1-1.8 3-2.6 4.9-2.1 1 .3 1.8 1 2.2 1.9" />
          </g>
        </svg>
      </div>
    );
  }

  // 4. Claude Code — Anthropic terracotta sunburst spark
  if (key.includes("claude")) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center shadow-xs",
          boxClass,
        )}
        style={{ background: "linear-gradient(145deg, #E28666 0%, #C96442 100%)" }}
      >
        <svg viewBox="0 0 24 24" className={svgClass} fill="none" aria-hidden="true">
          <g stroke="#FFFDF9" strokeWidth="2.1" strokeLinecap="round">
            <line x1="12" y1="3.5" x2="12" y2="20.5" />
            <line x1="4.6" y1="7.8" x2="19.4" y2="16.2" />
            <line x1="19.4" y1="7.8" x2="4.6" y2="16.2" />
            <line x1="7.8" y1="4.6" x2="16.2" y2="19.4" strokeWidth="1.5" opacity="0.88" />
            <line x1="16.2" y1="4.6" x2="7.8" y2="19.4" strokeWidth="1.5" opacity="0.88" />
          </g>
        </svg>
      </div>
    );
  }

  // 5. Kilo Code — bold yellow-gold geometric K mark on carbon black
  if (key.includes("kilo")) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center shadow-xs",
          boxClass,
        )}
        style={{ background: "linear-gradient(145deg, #27272a 0%, #111114 100%)" }}
      >
        <svg viewBox="0 0 24 24" className={svgClass} fill="none" aria-hidden="true">
          <path
            d="M6.5 5V19M6.5 12.2L15.5 5M10.4 9.5L17.2 19"
            stroke="#FACC15"
            strokeWidth="2.6"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      </div>
    );
  }

  // 6. Factory Droid — Factory orange geometric orbital visor mark
  if (key.includes("droid") || key.includes("factory")) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center shadow-xs",
          boxClass,
        )}
        style={{ background: "linear-gradient(145deg, #222024 0%, #111013 100%)" }}
      >
        <svg viewBox="0 0 24 24" className={svgClass} fill="none" aria-hidden="true">
          <circle cx="12" cy="12" r="7.2" stroke="#F97316" strokeWidth="2.1" />
          <path d="M8.4 10.6h7.2v2.8H8.4z" fill="#FFEDD5" rx="1.4" />
          <circle cx="10.2" cy="12" r="0.9" fill="#111013" />
          <circle cx="13.8" cy="12" r="0.9" fill="#111013" />
        </svg>
      </div>
    );
  }

  // 7. Pi Agent — crisp mathematical π glyph on deep indigo
  if (agent.id === "pi" || key.includes("pi agent")) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center shadow-xs",
          boxClass,
        )}
        style={{ background: "linear-gradient(145deg, #4f46e5 0%, #312e81 100%)" }}
      >
        <svg viewBox="0 0 24 24" className={svgClass} fill="none" aria-hidden="true">
          <path
            d="M5.5 7.5H18.5M9.2 7.5V17.5M14.8 7.5V15.4C14.8 16.9 15.8 17.7 17.3 17.2"
            stroke="#FFFFFF"
            strokeWidth="2.3"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      </div>
    );
  }

  // 8. Gemini / Gemini CLI — signature 4-point Gemini star
  if (key.includes("gemini")) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center shadow-xs",
          boxClass,
        )}
        style={{ background: "linear-gradient(145deg, #1b2238 0%, #0f1322 100%)" }}
      >
        <svg viewBox="0 0 24 24" className={svgClass} fill="none" aria-hidden="true">
          <defs>
            <linearGradient id="geminiStarGrad" x1="4" y1="4" x2="20" y2="20" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#60A5FA" />
              <stop offset="55%" stopColor="#A78BFA" />
              <stop offset="100%" stopColor="#F472B6" />
            </linearGradient>
          </defs>
          <path
            d="M12 2.5C12.8 8.3 15.7 11.2 21.5 12C15.7 12.8 12.8 15.7 12 21.5C11.2 15.7 8.3 12.8 2.5 12C8.3 11.2 11.2 8.3 12 2.5Z"
            fill="url(#geminiStarGrad)"
          />
        </svg>
      </div>
    );
  }

  // 9. T3 Code fallback
  if (key.includes("t3")) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center font-bold tracking-tight text-white shadow-xs",
          boxClass,
          isSm ? "text-[9px]" : "text-[13px]",
        )}
        style={{ background: "linear-gradient(145deg, #18181b 0%, #09090b 100%)" }}
      >
        T3
      </div>
    );
  }

  // 10. Antigravity fallback
  if (key.includes("antigravity")) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center shadow-xs",
          boxClass,
        )}
        style={{ background: "linear-gradient(135deg, #4f46e5 0%, #0ea5e9 100%)" }}
      >
        <svg viewBox="0 0 24 24" className={svgClass} fill="none" aria-hidden="true">
          <path
            d="M12 4L18.8 18.5H15.6L12 10.7L8.4 18.5H5.2L12 4Z"
            fill="#FFFFFF"
          />
        </svg>
      </div>
    );
  }

  // 11. Cursor fallback
  if (key.includes("cursor")) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center shadow-xs",
          boxClass,
        )}
        style={{ background: "linear-gradient(145deg, #1f2430 0%, #0e1117 100%)" }}
      >
        <svg viewBox="0 0 24 24" className={svgClass} fill="none" aria-hidden="true">
          <polygon points="12,3 20,7.6 20,16.4 12,21 4,16.4 4,7.6" stroke="#FFFFFF" strokeWidth="1.9" />
          <polygon points="12,12 20,7.6 12,3 4,7.6" fill="#FFFFFF" opacity="0.25" />
          <polygon points="12,12 20,7.6 20,16.4 12,21" fill="#FFFFFF" opacity="0.7" />
        </svg>
      </div>
    );
  }

  // 12. Hermes / Windsurf / Aider / Goose / generic agent fallback
  if (key.includes("hermes")) {
    return (
      <div
        className={cn(
          "flex shrink-0 items-center justify-center shadow-xs",
          boxClass,
        )}
        style={{ background: "linear-gradient(135deg, #0d9488 0%, #065f46 100%)" }}
      >
        <svg viewBox="0 0 24 24" className={svgClass} fill="none" aria-hidden="true">
          <path
            d="M6.5 5.5V18.5M17.5 5.5V18.5M6.5 12H17.5"
            stroke="#ECFDF5"
            strokeWidth="2.4"
            strokeLinecap="round"
          />
        </svg>
      </div>
    );
  }

  return (
    <div
      className={cn(
        "flex shrink-0 items-center justify-center",
        boxClass,
        isDarkGlass
          ? "bg-white/[0.08] text-white/85"
          : "bg-slate-900/[0.07] text-slate-700",
      )}
    >
      <Bot className={isSm ? "h-3 w-3" : "h-4 w-4"} />
    </div>
  );
}

export default AgentLogo;
