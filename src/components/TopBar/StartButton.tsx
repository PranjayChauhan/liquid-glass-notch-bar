import { useState } from "react";
import { AnimatePresence, motion } from "motion/react";

import { ipc } from "../../types/ipc";
import { cn } from "../../lib/cn";

export interface StartButtonProps {
  className?: string;
}

const BUTTON_SPRING = {
  type: "spring" as const,
  stiffness: 520,
  damping: 34,
  mass: 0.75,
};

/**
 * Refined Windows 11 Start button anchored at the far-left of the TopBar.
 */
export function StartButton({ className }: StartButtonProps) {
  const [hovered, setHovered] = useState(false);

  const handleClick = () => {
    void ipc.openStartMenu();
  };

  return (
    <div className="relative flex items-center justify-center">
      <motion.button
        type="button"
        aria-label="Open Windows Start Menu"
        onClick={handleClick}
        onMouseEnter={() => setHovered(true)}
        onMouseLeave={() => setHovered(false)}
        whileHover={{ scale: 1.08, y: -1 }}
        whileTap={{ scale: 0.92, y: 0 }}
        transition={BUTTON_SPRING}
        className={cn(
          "glass-focus-ring group relative flex h-[34px] w-[34px] cursor-pointer items-center justify-center rounded-[10px]",
          "text-[var(--glass-text)] transition-colors duration-150",
          "hover:bg-[var(--glass-hover)] active:bg-[var(--glass-active)]",
          className,
        )}
      >
        {/* Subtle accent hover bloom */}
        <span
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 rounded-[10px] opacity-0 transition-opacity duration-200 group-hover:opacity-100"
          style={{
            background:
              "radial-gradient(circle at 50% 30%, rgba(var(--win-accent-rgb), 0.14), transparent 72%)",
          }}
        />

        {/* Crisp 4-pane Windows 11 Start mark */}
        <svg
          width="15"
          height="15"
          viewBox="0 0 16 16"
          fill="none"
          aria-hidden="true"
          className="relative z-10 transition-transform duration-150"
        >
          <rect
            x="1.2"
            y="1.2"
            width="6"
            height="6"
            rx="1.3"
            fill="currentColor"
            className="opacity-90 group-hover:opacity-100"
          />
          <rect
            x="8.8"
            y="1.2"
            width="6"
            height="6"
            rx="1.3"
            fill="var(--win-accent)"
            className="opacity-85 transition-opacity duration-150 group-hover:opacity-100"
          />
          <rect
            x="1.2"
            y="8.8"
            width="6"
            height="6"
            rx="1.3"
            fill="currentColor"
            className="opacity-80 group-hover:opacity-95"
          />
          <rect
            x="8.8"
            y="8.8"
            width="6"
            height="6"
            rx="1.3"
            fill="currentColor"
            className="opacity-90 group-hover:opacity-100"
          />
        </svg>
      </motion.button>

      {/* Floating frosted tooltip below bar */}
      <AnimatePresence>
        {hovered && (
          <motion.div
            initial={{ opacity: 0, y: -4, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -3, scale: 0.97 }}
            transition={{ type: "spring", stiffness: 540, damping: 36, mass: 0.7 }}
            className="liquid-glass-tooltip pointer-events-none absolute top-[45px] left-1/2 z-50 -translate-x-1/2 whitespace-nowrap rounded-lg px-2.5 py-1 text-[11px] font-medium tracking-[-0.01em]"
          >
            Start
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

export default StartButton;
