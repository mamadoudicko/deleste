import { useSteps } from "@/hooks/useSteps";
import { cn } from "@/lib/utils";

/// Three dots that take turns: work is under way.
export function Dots({ className }: { className?: string }) {
  return (
    <span className={cn("dots", className)} aria-hidden>
      <span />
      <span />
      <span />
    </span>
  );
}

/// The pending line: dots, and a shimmering sentence that says what is being done.
export function Thinking({ steps, className }: { steps: string[]; className?: string }) {
  const step = useSteps(steps);
  return (
    <p className={cn("flex items-center justify-center gap-2.5", className)} role="status">
      {/* Read out once. The steps that follow are decoration, not real progress. */}
      <span className="sr-only">{steps[0]}</span>
      <Dots />
      <span key={step} className="shimmer" aria-hidden>
        {step}
      </span>
    </p>
  );
}
