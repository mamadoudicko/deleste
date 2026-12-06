import { useEffect, useState } from "react";

const STEP_EVERY_MS = 1400;

/// While `active`, moves through `steps` one at a time and stays on the last.
/// The steps name what the work does; they don't report its real progress.
export function useSteps(steps: string[], active: boolean): string {
  const [index, setIndex] = useState(0);

  useEffect(() => {
    if (!active) return;
    setIndex(0);
    const timer = setInterval(() => setIndex((was) => Math.min(was + 1, steps.length - 1)), STEP_EVERY_MS);
    return () => clearInterval(timer);
  }, [active, steps.length]);

  return steps[index];
}
