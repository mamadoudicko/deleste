import { ChevronRight, ChevronUp } from "lucide-react";
import { Fragment, useState } from "react";
import * as api from "@/api";
import type { Item } from "@/api";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { VerdictBadge } from "@/components/VerdictBadge";
import { ago, consequence, size, toolName } from "@/format";
import { columns, type Sort, type SortKey } from "@/lib/items";
import { cn } from "@/lib/utils";

interface Props {
  items: Item[];
  scannedAt: number;
  selected: Record<string, boolean>;
  /// How many of the selectable items are ticked, for the heading's checkbox.
  pickedCount: number;
  selectableCount: number;
  sort: Sort;
  permanent: boolean;
  scanning: boolean;
  onSelect: (id: string, on: boolean) => void;
  onSelectAll: (on: boolean) => void;
  onSort: (key: SortKey) => void;
  /// Opens the review sheet for one item.
  onRemove: (item: Item) => void;
}

const width: Record<SortKey, string> = {
  verdict: "w-[84px]",
  name: "",
  used: "w-[110px]",
  tool: "w-[106px]",
  size: "w-[84px]",
};

/// The heading's checkbox: ticked when every selectable row is, a dash when only some are.
function allTicked(picked: number, selectable: number): boolean | "indeterminate" {
  if (picked === 0 || selectable === 0) return false;
  if (picked === selectable) return true;
  return "indeterminate";
}

/// Everything that could be removed. Click a heading to sort, a row to see where it is.
export function ItemTable(props: Props) {
  const { items, selected, sort, pickedCount, selectableCount } = props;
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const [copied, setCopied] = useState("");
  const toggle = (id: string) => setOpen((was) => ({ ...was, [id]: !was[id] }));

  /// Copies the command that reopens a conversation in its tool.
  async function copy(id: string, text: string) {
    await navigator.clipboard.writeText(text);
    setCopied(id);
    setTimeout(() => setCopied(""), 1500);
  }

  if (items.length === 0) {
    return (
      <p className="px-4 py-14 text-center text-muted-foreground">
        Nothing here can be removed. Your AI tools are travelling light.
      </p>
    );
  }

  return (
    <Table className="table-fixed">
      {/* Column headings stay in place while the rows scroll. */}
      <TableHeader className="sticky top-0 z-10 bg-muted shadow-[0_1px_0_var(--border)]">
        <TableRow className="hover:bg-transparent">
          <TableHead className="w-11 pl-4">
            <Checkbox
              checked={allTicked(pickedCount, selectableCount)}
              disabled={selectableCount === 0}
              onCheckedChange={(on) => props.onSelectAll(on === true)}
              aria-label="Select everything that can be removed"
            />
          </TableHead>
          {columns.map((column) => {
            const active = sort.key === column.key;
            return (
              <TableHead key={column.key} className={cn(width[column.key], column.right && "text-right")}>
                <button
                  type="button"
                  className={cn(
                    "inline-flex cursor-pointer items-center gap-1 text-xs font-semibold tracking-wider uppercase hover:text-foreground",
                    active ? "text-foreground" : "text-muted-foreground",
                  )}
                  aria-pressed={active}
                  title={`Sort by ${column.label.toLowerCase()}`}
                  onClick={() => props.onSort(column.key)}
                >
                  {column.label}
                  <ChevronUp
                    aria-hidden="true"
                    strokeWidth={2.5}
                    className={cn("size-3", !active && "invisible", sort.down && "rotate-180")}
                  />
                </button>
              </TableHead>
            );
          })}
          <TableHead className="w-10">
            <span className="sr-only">Details</span>
          </TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {items.map((item) => {
          const locked = item.verdict === "keep";
          const isOpen = !!open[item.id];
          return (
            <Fragment key={item.id}>
              <TableRow className={cn("hover:bg-primary/6", isOpen && "border-b-0")}>
                <TableCell className="pl-4">
                  <Checkbox
                    checked={!locked && !!selected[item.id]}
                    disabled={locked}
                    onCheckedChange={(on) => props.onSelect(item.id, on === true)}
                    aria-label={
                      locked ? `${item.title}. Kept: ${item.reason}` : `Select ${item.title}, ${size(item.bytes)}`
                    }
                  />
                </TableCell>
                <TableCell>
                  <VerdictBadge verdict={item.verdict} />
                </TableCell>
                <TableCell className="p-0">
                  <button
                    type="button"
                    className="grid w-full min-w-0 cursor-pointer p-2 text-left"
                    aria-expanded={isOpen}
                    onClick={() => toggle(item.id)}
                  >
                    <span className={cn("truncate font-medium", locked && "text-muted-foreground")}>{item.title}</span>
                    <span className="truncate text-xs text-muted-foreground">{item.reason}</span>
                  </button>
                </TableCell>
                <TableCell className="text-xs text-muted-foreground">{ago(item.last_used, props.scannedAt)}</TableCell>
                <TableCell className="text-xs text-muted-foreground">{toolName[item.tool]}</TableCell>
                <TableCell className="text-right tabular-nums">{size(item.bytes)}</TableCell>
                <TableCell className="pr-3 pl-0">
                  {/* The arrow shows that a row opens. It turns down when the row is open. */}
                  <button
                    type="button"
                    className="grid size-5 cursor-pointer place-items-center text-muted-foreground"
                    tabIndex={-1}
                    aria-hidden="true"
                    onClick={() => toggle(item.id)}
                  >
                    <ChevronRight className={cn("size-3.5 transition-transform", isOpen && "rotate-90")} />
                  </button>
                </TableCell>
              </TableRow>
              {isOpen && (
                <TableRow className="bg-muted hover:bg-muted">
                  <TableCell colSpan={7} className="py-3 pr-4 pl-[136px] whitespace-normal">
                    <dl className="grid grid-cols-[80px_minmax(0,1fr)] gap-x-3 gap-y-2 text-xs">
                      {!locked && (
                        <>
                          <dt className="text-muted-foreground">If removed</dt>
                          <dd className="select-text">{consequence(item.kind, item.action, props.permanent)}</dd>
                        </>
                      )}
                      <dt className="text-muted-foreground">Where</dt>
                      <dd className="select-text">
                        {item.targets.map((target) => (
                          <code key={target.path} className="block font-mono text-[11px]/[1.6] wrap-anywhere text-muted-foreground">
                            {target.path}
                          </code>
                        ))}
                      </dd>
                      <dt />
                      <dd className="mt-0.5 flex flex-wrap gap-2">
                        {!locked && (
                          <Button variant="outline" size="sm" onClick={() => props.onRemove(item)} disabled={props.scanning}>
                            Remove…
                          </Button>
                        )}
                        <Button variant="outline" size="sm" onClick={() => void api.reveal(item.id)}>
                          Show in Finder
                        </Button>
                        {item.resume && (
                          <Button variant="outline" size="sm" onClick={() => void copy(item.id, item.resume ?? "")}>
                            {copied === item.id ? "Copied" : "Copy Command to Reopen"}
                          </Button>
                        )}
                      </dd>
                    </dl>
                  </TableCell>
                </TableRow>
              )}
            </Fragment>
          );
        })}
      </TableBody>
    </Table>
  );
}
