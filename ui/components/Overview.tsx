import type { Item, Scan, Tool } from "@/api";
import { StreamedText } from "@/components/StreamedText";
import { Card, CardContent } from "@/components/ui/card";
import { count, size, toolName } from "@/format";
import { once, sum } from "@/lib/items";
import { cn } from "@/lib/utils";

const tools = Object.keys(toolName) as Tool[];

// One accent colour, a step lighter for each tool shown, so a new tool needs no colour of its own.
const shade = (index: number) => `color-mix(in srgb, var(--primary) ${[100, 60, 38, 24, 14][index] ?? 14}%, var(--card))`;

const eyebrow = "text-xs font-semibold tracking-wider text-muted-foreground uppercase";
const stat = "mt-0.5 text-4xl leading-tight font-bold tracking-tight tabular-nums";

/// The line under the footprint: what is ready to recover, or what waits for a decision.
function summary(scan: Scan, undecided: Item[]): string {
  if (scan.recoverable > 0) return `About ${size(scan.recoverable)} can be safely recovered.`;
  if (undecided.length === 0) return "Nothing needs recovering right now.";
  const waiting = count(undecided.length, "item is", "items are");
  return `Nothing is selected for you. ${waiting} yours to decide, about ${size(sum(once(undecided)))}.`;
}

/// Two cards: what AI tools take, and what is left on the disk.
export function Overview({ scan, undecided }: { scan: Scan; undecided: Item[] }) {
  const byTool = tools
    .map((tool) => ({
      tool,
      bytes: scan.footprint.filter((entry) => entry.tool === tool).reduce((total, entry) => total + entry.bytes, 0),
    }))
    // A tool that stores nothing on this Mac isn't shown.
    .filter((share) => share.bytes > 0);
  const usedShare = scan.disk.total > 0 ? Math.min(1, Math.max(0, 1 - scan.disk.available / scan.disk.total)) : 0;

  return (
    <section className="grid flex-none grid-cols-[minmax(0,1.7fr)_minmax(0,1fr)] gap-3">
      <Card>
        <CardContent>
          <p className={eyebrow}>AI footprint</p>
          <p className={stat}>{size(scan.total)}</p>
          <p className="mt-0.5 text-muted-foreground">
            <StreamedText text={summary(scan, undecided)} />
          </p>
          <div
            className="mt-3.5 flex h-2 gap-0.5 overflow-hidden rounded bg-border"
            role="img"
            aria-label={byTool.map((share) => `${toolName[share.tool]} ${size(share.bytes)}`).join(", ")}
          >
            {byTool.map((share, index) => (
              <span key={share.tool} className="min-w-[3px] basis-0" style={{ flexGrow: share.bytes, background: shade(index) }} />
            ))}
          </div>
          <ul className="mt-2.5 flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
            {byTool.map((share, index) => (
              <li key={share.tool}>
                <span className="mr-1.5 inline-block size-2 rounded-full" style={{ background: shade(index) }} />
                {toolName[share.tool]} <strong className="font-semibold text-foreground">{size(share.bytes)}</strong>
              </li>
            ))}
          </ul>
          <details className="mt-2.5 text-xs">
            <summary className="w-fit cursor-pointer text-primary">What makes this up</summary>
            <table className="my-2">
              <tbody>
                {scan.footprint.map((entry) => (
                  <tr key={entry.tool + entry.category} className="text-muted-foreground">
                    <td className="py-0.5 pr-7">{toolName[entry.tool]}</td>
                    <td className="py-0.5 pr-7">{entry.category}</td>
                    <td className="py-0.5 text-right whitespace-nowrap text-foreground tabular-nums">{size(entry.bytes)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p className="text-muted-foreground">
              Deleste only removes what is listed below. Everything else is measured, so the total matches what you see
              in Finder.
            </p>
          </details>
        </CardContent>
      </Card>

      <Card>
        <CardContent>
          <p className={eyebrow}>Free space</p>
          <p className={stat}>{size(scan.disk.available)}</p>
          <p className="mt-0.5 text-muted-foreground">of {size(scan.disk.total)} on this Mac</p>
          <div
            className="mt-3.5 flex h-2 overflow-hidden rounded bg-border"
            role="img"
            aria-label={`${Math.round(usedShare * 100)}% of the disk is used`}
          >
            <span
              className={cn("flex-none", scan.low ? "bg-ask" : "bg-muted-foreground")}
              style={{ width: `${usedShare * 100}%` }}
            />
          </div>
          <p className={cn("mt-2.5 text-xs", scan.low ? "font-medium text-ask" : "text-muted-foreground")}>
            {scan.low ? "Below" : "Above"} the {size(scan.floor_bytes)} to keep free
          </p>
        </CardContent>
      </Card>
    </section>
  );
}
