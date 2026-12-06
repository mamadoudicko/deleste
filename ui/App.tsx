import { useRef } from "react";
import type { Item } from "@/api";
import { Brand } from "@/components/Brand";
import { ItemTable } from "@/components/ItemTable";
import { Overview } from "@/components/Overview";
import { ReviewSheet } from "@/components/ReviewSheet";
import { Dots, Thinking } from "@/components/Thinking";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { count } from "@/format";
import { useChoices } from "@/hooks/useChoices";
import { useReview } from "@/hooks/useReview";
import { useScan } from "@/hooks/useScan";
import { useSelection } from "@/hooks/useSelection";
import { once } from "@/lib/items";

/// What a scan does, in the order it does it. Shown one at a time while it runs.
const scanSteps = [
  "Looking at what AI tools have stored on this Mac…",
  "Reading conversations…",
  "Asking git about work copies created by agents…",
  "Measuring caches and old versions…",
  "Working out what is safe to recover…",
];

export default function App() {
  // Shared by the scan and the review sheet: no scan starts while the sheet is open.
  const sheetIsOpen = useRef(false);

  const { scan, setScan, scanning, busy, problem, setProblem, runScan } = useScan({
    blocked: sheetIsOpen,
    onScanned: (result) => {
      selection.reset(result.items);
      choices.load(result);
    },
  });
  const selection = useSelection(scan?.items);
  const choices = useChoices({
    shown: scan !== null,
    onSaved: (change) => setScan((was) => was && { ...was, ...change }),
    onProblem: setProblem,
  });
  const sheet = useReview({
    isOpen: sheetIsOpen,
    permanent: choices.permanent,
    onDone: () => void runScan(),
    onProblem: setProblem,
  });
  const { items, selectable, undecided, picked } = selection;

  /// Opens the review sheet for the ticked items, or for one item from its row.
  function review(only?: Item) {
    // Never open the sheet over a scan that has started: the list is about to change.
    if (!scan || scanning || busy.current) return;
    sheet.start(only ? [only] : once(picked), scan.scanned_at);
  }

  return (
    <>
      {/* Title bar: the window is dragged by it, and it holds the two main actions. */}
      <header data-tauri-drag-region className="flex h-[52px] flex-none items-center gap-2 pr-5 pl-[84px]">
        <Brand />
        {scan && (
          <>
            <Button variant="outline" onClick={() => void runScan()} disabled={scanning}>
              {scanning ? <>Scanning <Dots /></> : "Scan Again"}
            </Button>
            <Button className="font-semibold" disabled={picked.length === 0 || scanning} onClick={() => review()}>
              {picked.length === 0 ? "Nothing Selected" : `Review ${count(picked.length, "Item", "Items")}…`}
            </Button>
          </>
        )}
      </header>

      <main className="flex min-h-0 flex-1 flex-col px-5 pt-1">
        {!scan ? (
          <section className="m-auto max-w-[420px] pb-20 text-center">
            <h1 className="text-4xl font-bold tracking-tight">Deleste</h1>
            {problem ? (
              <>
                <p className="mt-2 text-base text-muted-foreground">The scan didn't finish: {problem}</p>
                <Button className="mt-4.5 font-semibold" onClick={() => void runScan()}>
                  Try Again
                </Button>
              </>
            ) : (
              <>
                <Thinking className="mt-3 text-base" steps={scanSteps} />
              </>
            )}
            <ul className="mt-11 leading-[1.9] text-muted-foreground">
              <li>Nothing leaves your Mac.</li>
              <li>Nothing is removed without your review.</li>
              <li>You choose each time: delete permanently, or move to the Trash.</li>
              <li>Open source: read every line.</li>
            </ul>
          </section>
        ) : (
          <>
            <Overview scan={scan} undecided={undecided} />

            {problem && (
              <p className="mt-2.5 text-ask" role="alert">
                {problem}
              </p>
            )}

            <Card className="mt-3 min-h-0 flex-1 gap-0 py-0">
              <section className="min-h-0 flex-1 overflow-y-auto" aria-label="What can be removed">
                <ItemTable
                  items={items}
                  scannedAt={scan.scanned_at}
                  selected={selection.selected}
                  pickedCount={picked.length}
                  selectableCount={selectable.length}
                  sort={selection.sort}
                  permanent={choices.permanent}
                  scanning={scanning}
                  onSelect={selection.select}
                  onSelectAll={selection.selectAll}
                  onSort={selection.sortBy}
                  onRemove={review}
                />
              </section>
            </Card>

            <footer className="flex-none px-0.5 pt-3 pb-3.5">
              <Label className="w-fit gap-1.5 font-normal">
                  <Checkbox
                    checked={choices.watch}
                    onCheckedChange={(on) => choices.chooseWatch(on === true)}
                  />
                  Tell me when free space drops below
                <Input
                  type="number"
                  min={1}
                  max={2000}
                  className="h-7 w-[68px] bg-card px-1.5"
                  value={choices.floorGb}
                  onChange={(event) => choices.setFloorGb(event.target.value)}
                  ref={choices.amountField}
                  aria-label="Free space to keep, in GB"
                />
                GB
              </Label>
              <p className="mt-1 text-xs text-muted-foreground">
                {choices.watch
                  ? "Deleste starts when you log in and checks every few hours. It never removes anything on its own."
                  : "Nothing leaves your Mac. Nothing is removed without your review."}
              </p>
            </footer>
          </>
        )}
      </main>

      <ReviewSheet
        open={sheet.open}
        items={sheet.items}
        receipt={sheet.receipt}
        removing={sheet.removing}
        permanent={choices.permanent}
        onPermanent={choices.choosePermanent}
        onConfirm={() => void sheet.confirm()}
        onClose={sheet.close}
      />
    </>
  );
}
