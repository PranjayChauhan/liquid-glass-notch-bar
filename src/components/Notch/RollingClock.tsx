import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "motion/react";

import { cn } from "../../lib/cn";

export interface RollingClockProps {
  className?: string;
}

function formatCurrentTime(date: Date): string {
  const hours = date.getHours();
  const minutes = date.getMinutes();
  return `${hours.toString().padStart(2, "0")}:${minutes.toString().padStart(2, "0")}`;
}

export function RollingClock({ className }: RollingClockProps) {
  const [timeText, setTimeText] = useState<string>(() =>
    formatCurrentTime(new Date()),
  );

  useEffect(() => {
    const sync = () => {
      setTimeText(formatCurrentTime(new Date()));
    };
    sync();
    const intervalId = window.setInterval(sync, 1000);
    return () => window.clearInterval(intervalId);
  }, []);

  const chars = timeText.split("");

  return (
    <span
      className={cn(
        "inline-flex items-center font-semibold tracking-[-0.02em] tabular-nums leading-none select-none",
        className,
      )}
      aria-label={`Current time ${timeText}`}
    >
      {chars.map((char, index) => {
        if (char === ":") {
          return (
            <span
              key={`colon-${index}`}
              className="mx-[1px] inline-flex items-center opacity-75"
            >
              :
            </span>
          );
        }

        return (
          <span
            key={`slot-${index}`}
            className="relative inline-flex h-[1.15em] w-[0.64em] items-center justify-center overflow-hidden"
          >
            <AnimatePresence mode="popLayout" initial={false}>
              <motion.span
                key={`${index}-${char}`}
                initial={{ y: 8, opacity: 0, filter: "blur(2px)" }}
                animate={{ y: 0, opacity: 1, filter: "blur(0px)" }}
                exit={{ y: -8, opacity: 0, filter: "blur(2px)" }}
                transition={{
                  type: "spring",
                  stiffness: 520,
                  damping: 36,
                  mass: 0.7,
                }}
                className="inline-block"
              >
                {char}
              </motion.span>
            </AnimatePresence>
          </span>
        );
      })}
    </span>
  );
}

export default RollingClock;
