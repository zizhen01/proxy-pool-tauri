import { Copy, ShieldCheck, ShieldX, Trash2, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { Badge } from "../components/ui/badge";
import { Button } from "../components/ui/button";
import { Input } from "../components/ui/input";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "../components/ui/table";
import { PoolPageProps } from "../types/dashboard";

export default function PoolPage(props: PoolPageProps) {
  const { rows, query, setQuery, checkBusy, runFetch, runResetAll, runCheck, remove } = props;
  const [selectedProxy, setSelectedProxy] = useState<string | null>(null);
  const [visibleRowsLimit, setVisibleRowsLimit] = useState(300);

  const selectedRow = useMemo(
    () => rows.find((row) => row.proxy === selectedProxy) ?? null,
    [rows, selectedProxy],
  );
  const visibleRows = useMemo(() => rows.slice(0, visibleRowsLimit), [rows, visibleRowsLimit]);
  const hasMoreRows = visibleRowsLimit < rows.length;

  useEffect(() => {
    if (selectedProxy && !selectedRow) {
      setSelectedProxy(null);
    }
  }, [selectedProxy, selectedRow]);

  useEffect(() => {
    setVisibleRowsLimit(300);
  }, [rows, query]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setSelectedProxy(null);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  async function copyProxy() {
    if (!selectedRow) {
      return;
    }
    try {
      await navigator.clipboard.writeText(selectedRow.proxy);
    } catch {
      // noop
    }
  }

  return (
    <div className="relative h-full min-h-0 w-full p-3">
      <section className="flex h-full min-w-0 flex-1 flex-col overflow-hidden rounded-md border border-border/20 bg-background/55">
        <div className="flex h-9 items-center justify-between gap-2 border-b border-border/20 px-2">
          <div className="flex items-center gap-1.5">
            <Button
              variant="secondary"
              size="sm"
              className="h-7 px-2 text-[11px]"
              onClick={() => void runFetch()}
            >
              Fetch
            </Button>
            <Button
              variant="secondary"
              size="sm"
              className="h-7 px-2 text-[11px]"
              onClick={() => void runCheck()}
              disabled={checkBusy}
            >
              {checkBusy ? "Checking..." : "Check"}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              className="h-7 px-2 text-[11px]"
              onClick={() => void runResetAll()}
            >
              Reset All
            </Button>
          </div>
          <div className="w-full max-w-xs">
            <Input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search proxy/source/tier..."
              className="h-7 text-[11px]"
            />
          </div>
        </div>

        <div className="min-h-0 flex-1 overflow-auto">
          <Table className="text-[11px]">
            <TableHeader className="[&_th]:sticky [&_th]:top-0 [&_th]:z-10 [&_th]:bg-background/85 [&_th]:backdrop-blur">
              <TableRow className="hover:bg-transparent">
                <TableHead className="h-8 px-2 py-0 text-[10px]">Proxy</TableHead>
                <TableHead className="h-8 px-2 py-0 text-[10px]">HTTPS</TableHead>
                <TableHead className="h-8 px-2 py-0 text-[10px]">Tier</TableHead>
                <TableHead className="h-8 px-2 py-0 text-[10px]">Score</TableHead>
                <TableHead className="h-8 px-2 py-0 text-[10px]">Last Sync</TableHead>
                <TableHead className="h-8 w-10 px-2 py-0 text-right text-[10px]"> </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {visibleRows.map((row) => {
                const isSelected = row.proxy === selectedProxy;

                return (
                  <TableRow
                    key={row.proxy}
                    className={`group h-8 cursor-pointer ${isSelected ? "bg-muted/45 hover:bg-muted/45" : ""}`}
                    onClick={() => setSelectedProxy(isSelected ? null : row.proxy)}
                  >
                    <TableCell className="px-2 py-0 font-mono text-[11px]">{row.proxy}</TableCell>
                    <TableCell className="px-2 py-0">
                      <Badge
                        variant={row.https ? "success" : "secondary"}
                        className="h-5 gap-1 rounded-sm px-1.5 py-0 text-[10px]"
                      >
                        {row.https ? <ShieldCheck className="size-3" /> : <ShieldX className="size-3" />}
                        {row.https ? "Yes" : "No"}
                      </Badge>
                    </TableCell>
                    <TableCell className="px-2 py-0">
                      <Badge
                        variant={row.source_tier === "paid" ? "warning" : "secondary"}
                        className="h-5 rounded-sm px-1.5 py-0 text-[10px]"
                      >
                        {row.source_tier}
                      </Badge>
                    </TableCell>
                    <TableCell className="px-2 py-0 font-mono text-[10px]">{row.score.toFixed(2)}</TableCell>
                    <TableCell className="px-2 py-0 text-[10px] text-muted-foreground">{row.last_time || "—"}</TableCell>
                    <TableCell className="px-2 py-0 text-right">
                      <Button
                        size="icon"
                        variant="ghost"
                        className="h-6 w-6 text-destructive opacity-0 transition-opacity hover:bg-destructive/10 group-hover:opacity-100"
                        onClick={(event) => {
                          event.stopPropagation();
                          void remove(row.proxy);
                        }}
                      >
                        <Trash2 className="size-3.5" />
                      </Button>
                    </TableCell>
                  </TableRow>
                );
              })}
              {rows.length === 0 && (
                <TableRow>
                  <TableCell colSpan={6} className="h-24 text-center text-xs text-muted-foreground">
                    No proxies found.
                  </TableCell>
                </TableRow>
              )}
            </TableBody>
          </Table>
          {hasMoreRows && (
            <div className="flex items-center justify-center border-t border-border/20 p-2">
              <Button
                size="sm"
                variant="secondary"
                className="h-7 px-2 text-[11px]"
                onClick={() => setVisibleRowsLimit((prev) => prev + 300)}
              >
                Load More ({visibleRows.length}/{rows.length})
              </Button>
            </div>
          )}
        </div>
      </section>

      <aside
        className={`pointer-events-none absolute bottom-3 right-3 top-3 overflow-hidden rounded-md border border-border/20 bg-background/65 shadow-lg transition-[transform,opacity] duration-200 ${
          selectedRow ? "translate-x-0 opacity-100" : "translate-x-4 opacity-0"
        }`}
      >
        {selectedRow && (
          <div className="pointer-events-auto flex h-full w-72 flex-col">
            <div className="flex h-9 items-center justify-between border-b border-border/20 px-2">
              <p className="text-[11px] font-semibold">Proxy Detail</p>
              <Button size="icon" variant="ghost" className="h-6 w-6" onClick={() => setSelectedProxy(null)}>
                <X className="size-3.5" />
              </Button>
            </div>
            <div className="flex flex-col gap-2 p-2 text-[11px]">
              <div className="rounded-sm border border-border/20 bg-background/60 p-2">
                <p className="text-[10px] text-muted-foreground">Proxy</p>
                <p className="mt-1 break-all font-mono">{selectedRow.proxy}</p>
                <Button size="sm" variant="secondary" className="mt-2 h-6 px-2 text-[10px]" onClick={() => void copyProxy()}>
                  <Copy className="size-3" />
                  Copy
                </Button>
              </div>
              <DetailItem label="Source" value={selectedRow.source || "—"} mono={false} />
              <DetailItem label="Fail Count" value={String(selectedRow.fail_count)} />
              <DetailItem label="Tier" value={selectedRow.source_tier} mono={false} />
              <DetailItem label="Score" value={selectedRow.score.toFixed(2)} />
              <DetailItem label="HTTPS" value={selectedRow.https ? "Yes" : "No"} mono={false} />
              <DetailItem label="Last Sync" value={selectedRow.last_time || "—"} mono={false} />
              <div className="pt-1">
                <Button
                  size="sm"
                  variant="destructive"
                  className="h-7 w-full text-[11px]"
                  onClick={() => void remove(selectedRow.proxy)}
                >
                  <Trash2 className="size-3.5" />
                  Delete Proxy
                </Button>
              </div>
            </div>
          </div>
        )}
      </aside>
    </div>
  );
}

type DetailItemProps = {
  label: string;
  value: string;
  mono?: boolean;
};

function DetailItem({ label, value, mono = true }: DetailItemProps) {
  return (
    <div className="rounded-sm border border-border/20 bg-background/60 p-2">
      <p className="text-[10px] text-muted-foreground">{label}</p>
      <p className={`mt-1 break-all text-[11px] ${mono ? "font-mono" : ""}`}>{value}</p>
    </div>
  );
}
