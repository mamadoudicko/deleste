import { useEffect, useState } from "react";

const WORD_EVERY_MS = 45;

const prefersStillness = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/// Reveals `text` a word at a time, the way an assistant writes its answer.
/// Starts over when the text changes. Shows it all at once when the user has
/// asked their Mac for less motion.
export function useStreamedText(text: string) {
  const [still] = useState(prefersStillness);
  const [progress, setProgress] = useState({ text, words: 0 });
  const total = text === "" ? 0 : text.split(" ").length;

  useEffect(() => {
    if (still || total === 0) return;
    let words = 0;
    setProgress({ text, words });
    const timer = setInterval(() => {
      words += 1;
      setProgress({ text, words });
      // Nothing left to reveal: stop, so the page isn't redrawn for no reason.
      if (words >= total) clearInterval(timer);
    }, WORD_EVERY_MS);
    return () => clearInterval(timer);
  }, [text, total, still]);

  // Progress made on an earlier text says nothing about this one.
  const words = progress.text === text ? progress.words : 0;
  const streaming = !still && words < total;
  return { shown: streaming ? text.split(" ").slice(0, words).join(" ") : text, streaming };
}
