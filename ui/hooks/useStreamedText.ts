import { useEffect, useState } from "react";

const WORD_EVERY_MS = 45;

const prefersStillness = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/// Reveals `text` a word at a time, the way an assistant writes its answer.
/// Starts over when the text changes. Shows it all at once when the user has
/// asked their Mac for less motion.
export function useStreamedText(text: string) {
  const words = text.split(" ");
  const [shownWords, setShownWords] = useState(0);

  useEffect(() => {
    if (prefersStillness()) {
      setShownWords(Infinity);
      return;
    }
    setShownWords(0);
    const timer = setInterval(() => setShownWords((shown) => shown + 1), WORD_EVERY_MS);
    return () => clearInterval(timer);
  }, [text]);

  const streaming = shownWords < words.length;
  return { shown: streaming ? words.slice(0, shownWords).join(" ") : text, streaming };
}
