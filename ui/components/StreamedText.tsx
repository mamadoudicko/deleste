import { useStreamedText } from "@/hooks/useStreamedText";

/// Text that writes itself out. Screen readers get the whole sentence at once.
export function StreamedText({ text }: { text: string }) {
  const { shown, streaming } = useStreamedText(text);
  return (
    <>
      <span className="sr-only">{text}</span>
      <span aria-hidden>
        {shown}
        {streaming && <span className="caret" />}
      </span>
    </>
  );
}
