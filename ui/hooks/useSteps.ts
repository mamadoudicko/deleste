import { useEffect, useState } from "react";

const STEP_EVERY_MS = 1400;

/// Moves through `steps` one at a time and stays on the last.
/// The steps name what the work does; they don't report its real progress.
export function useSteps(steps: string[]): string {
  const [index, setIndex] = useState(0);
  const last = steps.length - 1;

  useEffect(() => {
    let step = 0;
    setIndex(step);
    if (last <= 0) return;
    const timer = setInterval(() => {
      step += 1;
      setIndex(step);
      if (step >= last) clearInterval(timer);
    }, STEP_EVERY_MS);
    return () => clearInterval(timer);
  }, [last]);

  return steps[Math.min(index, last)] ?? "";
}
