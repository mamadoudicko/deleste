import { Dots } from "@/components/Thinking";
import * as api from "@/api";
import type { Item, Receipt } from "@/api";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { count, size } from "@/format";
import { sum } from "@/lib/items";

interface Props {
  open: boolean;
  /// The items the user is reviewing: a copy taken when the sheet opened.
  items: Item[];
  /// Set once the removal has run; the sheet then shows what happened.
  receipt: Receipt | null;
  removing: boolean;
  permanent: boolean;
  onPermanent: (permanent: boolean) => void;
  onConfirm: () => void;
  onClose: () => void;
}

function Lines({ rows }: { rows: { id: string; title: string; detail: string }[] }) {
  return (
    <ul className="mt-2 max-h-[132px] overflow-y-auto rounded-lg border bg-muted">
      {rows.map((row) => (
        <li key={row.id} className="flex justify-between gap-3 border-b px-2.5 py-1.5 text-xs last:border-b-0">
          <strong className="truncate font-medium">{row.title}</strong>
          <span className="max-w-[60%] flex-none text-muted-foreground">{row.detail}</span>
        </li>
      ))}
    </ul>
  );
}

const heading = "mt-4 mb-1 text-sm font-semibold";
const text = "text-muted-foreground";

/// What the confirm button says: it names the action the click will take.
function confirmLabel(items: number, permanent: boolean, removing: boolean): string {
  if (removing) return "Removing";
  const what = count(items, "Item", "Items");
  if (permanent) return `Delete ${what} Permanently`;
  return `Remove ${what}`;
}

/// The last look before anything is removed, and afterwards what happened.
export function ReviewSheet(props: Props) {
  const { items, receipt, removing, permanent } = props;
  const toTrash = items.filter((item) => item.action === "trash");
  const toDelete = items.filter((item) => item.action === "delete");
  const sizes = (list: Item[]) => list.map((item) => ({ id: item.id, title: item.title, detail: size(item.bytes) }));

  return (
    <Dialog open={props.open} onOpenChange={(open) => !open && !removing && props.onClose()}>
      <DialogContent
        showCloseButton={false}
        aria-describedby={undefined}
        className="block max-h-[80vh] overflow-y-auto p-6 sm:max-w-[480px]"
        // Only the buttons and Escape close the sheet, and nothing does while removing.
        onInteractOutside={(event) => event.preventDefault()}
        onEscapeKeyDown={(event) => removing && event.preventDefault()}
      >
        {receipt ? (
          <>
            <DialogTitle className="mb-3.5 text-lg font-semibold">Done</DialogTitle>
            <div className="space-y-2">
              {receipt.freed_now > 0 && <p className={text}>Freed about {size(receipt.freed_now)} now.</p>}
              {receipt.in_trash > 0 && (
                <p className={text}>
                  About {size(receipt.in_trash)} is in the Trash. That space comes back when the Trash is emptied; until
                  then you can put anything back.
                </p>
              )}
              {receipt.removed.length === 0 && <p className={text}>Nothing was removed.</p>}
            </div>
            {receipt.skipped.length > 0 && (
              <>
                <h3 className={heading}>{count(receipt.skipped.length, "item was", "items were")} left alone</h3>
                <Lines rows={receipt.skipped.map((skipped) => ({ id: skipped.id, title: skipped.title, detail: skipped.reason }))} />
              </>
            )}
            <div className="mt-5 flex justify-end gap-2">
              {receipt.in_trash > 0 && (
                <Button variant="outline" onClick={() => void api.openTrash()}>
                  Show Trash
                </Button>
              )}
              <Button onClick={props.onClose}>Done</Button>
            </div>
          </>
        ) : (
          <>
            <DialogTitle className="mb-3.5 text-lg font-semibold">
              Remove {count(items.length, "item", "items")}, about {size(sum(items))}
            </DialogTitle>
            {toTrash.length > 0 && (
              <>
                {permanent ? (
                  <>
                    <h3 className={heading}>Deleted permanently · about {size(sum(toTrash))}</h3>
                    <p className={text}>
                      These can't be put back. Conversations among them can't be resumed afterwards.
                    </p>
                  </>
                ) : (
                  <>
                    <h3 className={heading}>Moved to the Trash · about {size(sum(toTrash))}</h3>
                    <p className={text}>
                      You can put these back until the Trash is emptied. After that, conversations can't be resumed.
                      The space comes back when the Trash is emptied.
                    </p>
                  </>
                )}
                <Lines rows={sizes(toTrash)} />
              </>
            )}
            {toDelete.length > 0 && (
              <>
                <h3 className={heading}>Deleted now · about {size(sum(toDelete))}</h3>
                <p className={text}>
                  These can't be put back. Your tools recreate them the next time you install or build.
                </p>
                <Lines rows={sizes(toDelete)} />
              </>
            )}
            {toTrash.length > 0 && (
              <Label className="mt-4 font-normal">
                <Checkbox
                  checked={permanent}
                  disabled={removing}
                  onCheckedChange={(on) => props.onPermanent(on === true)}
                />
                Delete permanently instead of moving to the Trash
              </Label>
            )}
            <p className="mt-3 text-xs text-muted-foreground">
              Sizes are estimates. Each item is checked again before it is removed.
            </p>
            <div className="mt-5 flex justify-end gap-2">
              <Button variant="outline" onClick={props.onClose} disabled={removing}>
                Cancel
              </Button>
              <Button onClick={props.onConfirm} disabled={removing}>
                {confirmLabel(items.length, permanent, removing)}
                {removing && <Dots className="[&>span]:bg-current" />}
              </Button>
            </div>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}
