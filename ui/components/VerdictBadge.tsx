import type { Verdict } from "@/api";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";

// A shape and a word as well as a colour, so the verdict never depends on colour alone.
const label: Record<Verdict, string> = { safe: "Safe", ask: "Ask", keep: "Keep" };
const colour: Record<Verdict, string> = {
  safe: "bg-safe/13 text-safe",
  ask: "bg-ask/13 text-ask",
  keep: "bg-keep/13 text-keep",
};

export function VerdictBadge({ verdict }: { verdict: Verdict }) {
  return (
    <Badge className={cn("gap-1 pr-2 pl-1.5 font-semibold", colour[verdict])}>
      <svg viewBox="0 0 16 16" aria-hidden="true">
        {verdict === "safe" && (
          <>
            <circle cx="8" cy="8" r="7" fill="currentColor" />
            <path
              d="M4.6 8.3l2.2 2.2 4.6-4.9"
              fill="none"
              stroke="var(--card)"
              strokeWidth="1.7"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </>
        )}
        {verdict === "ask" && (
          <>
            <path d="M8 1.2l6.8 6.8L8 14.8 1.2 8z" fill="currentColor" />
            <path
              d="M6.4 6.5a1.7 1.7 0 113 1c-.6.6-1.4.8-1.4 1.7"
              fill="none"
              stroke="var(--card)"
              strokeWidth="1.4"
              strokeLinecap="round"
            />
            <circle cx="8" cy="11.5" r=".9" fill="var(--card)" />
          </>
        )}
        {verdict === "keep" && (
          <>
            <rect x="3" y="7" width="10" height="7.5" rx="1.8" fill="currentColor" />
            <path d="M5.4 7V5.2a2.6 2.6 0 015.2 0V7" fill="none" stroke="currentColor" strokeWidth="1.6" />
          </>
        )}
      </svg>
      {label[verdict]}
    </Badge>
  );
}
