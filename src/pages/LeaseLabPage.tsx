import { Copy, Play, PlugZap, Trash2 } from "lucide-react";

import { Badge } from "../components/ui/badge";
import { Button } from "../components/ui/button";
import { Input } from "../components/ui/input";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "../components/ui/table";
import { LeaseLabPageProps } from "../types/dashboard";

export default function LeaseLabPage(props: LeaseLabPageProps) {
  const {
    busy,
    leaseClientId,
    setLeaseClientId,
    leaseTargetHost,
    setLeaseTargetHost,
    leaseTtl,
    setLeaseTtl,
    leasePreferredPort,
    setLeasePreferredPort,
    runLease,
    leaseGateway,
    activeGateways,
    releaseLeaseById,
    leaseTestBusy,
    runLeaseAndTest,
    leaseTestResult,
  } = props;

  async function copyText(value: string) {
    if (!value) {
      return;
    }
    try {
      await navigator.clipboard.writeText(value);
    } catch {
      // noop
    }
  }

  function formatLeaseUntil(ts: number) {
    if (!ts) {
      return "—";
    }
    return new Date(ts * 1000).toLocaleTimeString();
  }

  return (
    <div className="relative h-full min-h-0 w-full p-3">
      <section className="flex h-full min-w-0 flex-1 flex-col overflow-hidden rounded-md border border-border/20 bg-background/55">
        <div className="flex h-9 items-center gap-2 border-b border-border/20 px-2">
          <Input
            className="h-7 min-w-36 text-[11px]"
            value={leaseClientId}
            onChange={(event) => setLeaseClientId(event.target.value)}
            placeholder="Client ID"
          />
          <Input
            className="h-7 min-w-44 text-[11px]"
            value={leaseTargetHost}
            onChange={(event) => setLeaseTargetHost(event.target.value)}
            placeholder="Target Host or URL"
          />
          <Input
            className="h-7 w-28 text-[11px]"
            type="number"
            min={1}
            value={leaseTtl}
            onChange={(event) => setLeaseTtl(event.target.value)}
            placeholder="TTL(s)"
          />
          <Input
            className="h-7 w-28 text-[11px]"
            type="number"
            min={1}
            max={65535}
            value={leasePreferredPort}
            onChange={(event) => setLeasePreferredPort(event.target.value)}
            placeholder="Port (auto)"
          />
          <Button
            size="sm"
            variant="secondary"
            className="h-7 px-2 text-[11px]"
            onClick={() => void runLease()}
            disabled={busy}
          >
            <PlugZap className="size-3.5" />
            Lease Port
          </Button>
          <Button
            size="sm"
            variant="secondary"
            className="h-7 px-2 text-[11px]"
            onClick={() => void runLeaseAndTest()}
            disabled={busy || leaseTestBusy}
          >
            <Play className="size-3.5" />
            {leaseTestBusy ? "Testing..." : "Lease & Test"}
          </Button>
        </div>

        {leaseTestResult && (
          <div className="flex items-center gap-2 border-b border-border/20 bg-muted/10 px-2 py-1.5 text-[11px]">
            <Badge variant={leaseTestResult.success ? "success" : "destructive"} className="h-5 px-1.5 py-0 text-[10px]">
              {leaseTestResult.result}
            </Badge>
            <span className="font-mono text-muted-foreground">{leaseTestResult.latency_ms}ms</span>
            {leaseTestResult.status_code ? (
              <span className="font-mono text-muted-foreground">HTTP {leaseTestResult.status_code}</span>
            ) : null}
            <span className="truncate text-muted-foreground">{leaseTestResult.tested_url}</span>
            <span className="ml-auto text-[10px] text-muted-foreground">
              {leaseTestResult.reported ? "Auto reported" : "Not reported"}
            </span>
          </div>
        )}

        <div className="min-h-0 flex-1 border-b border-border/20">
          <div className="flex h-8 items-center justify-between px-2">
            <p className="text-[10px] font-bold uppercase tracking-wider text-muted-foreground">Leases & Port Mapping</p>
            <span className="text-[10px] text-muted-foreground">{activeGateways.length}</span>
          </div>
          <div className="h-[calc(100%-2rem)] overflow-auto border-t border-border/10">
            <Table className="text-[11px]">
              <TableHeader className="[&_th]:sticky [&_th]:top-0 [&_th]:z-10 [&_th]:bg-background/85">
                <TableRow className="hover:bg-transparent">
                  <TableHead className="h-7 px-2 py-0 text-[10px]">Lease</TableHead>
                  <TableHead className="h-7 px-2 py-0 text-[10px]">Client</TableHead>
                  <TableHead className="h-7 px-2 py-0 text-[10px]">Target</TableHead>
                  <TableHead className="h-7 px-2 py-0 text-[10px]">Port</TableHead>
                  <TableHead className="h-7 px-2 py-0 text-[10px]">Upstream</TableHead>
                  <TableHead className="h-7 px-2 py-0 text-[10px]">Until</TableHead>
                  <TableHead className="h-7 w-20 px-2 py-0 text-right text-[10px]"> </TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {activeGateways.map((gateway) => (
                  <TableRow
                    key={gateway.lease_id}
                    className={`h-7 ${leaseGateway?.lease.lease_id === gateway.lease_id ? "bg-green-500/5" : ""}`}
                  >
                    <TableCell className="px-2 py-0 font-mono text-[10px]">{gateway.lease_id.slice(0, 8)}...</TableCell>
                    <TableCell className="px-2 py-0">{gateway.client_id}</TableCell>
                    <TableCell className="max-w-32 truncate px-2 py-0 text-muted-foreground">{gateway.target_host}</TableCell>
                    <TableCell className="px-2 py-0 font-mono text-[10px]">{gateway.proxy_url}</TableCell>
                    <TableCell className="max-w-32 truncate px-2 py-0 font-mono text-[10px]">{gateway.upstream_proxy}</TableCell>
                    <TableCell className="px-2 py-0 font-mono text-[10px]">{formatLeaseUntil(gateway.lease_until)}</TableCell>
                    <TableCell className="px-2 py-0 text-right">
                      <Button
                        size="icon"
                        variant="ghost"
                        className="h-6 w-6 hover:bg-muted"
                        onClick={() => void copyText(gateway.proxy_url)}
                      >
                        <Copy className="size-3.5" />
                      </Button>
                      <Button
                        size="icon"
                        variant="ghost"
                        className="h-6 w-6 text-destructive hover:bg-destructive/10"
                        onClick={() => void releaseLeaseById(gateway.lease_id, gateway.client_id)}
                      >
                        <Trash2 className="size-3.5" />
                      </Button>
                    </TableCell>
                  </TableRow>
                ))}
                {activeGateways.length === 0 && (
                  <TableRow>
                    <TableCell colSpan={7} className="h-12 text-center text-[11px] text-muted-foreground">
                      No active leases with ports.
                    </TableCell>
                  </TableRow>
                )}
              </TableBody>
            </Table>
          </div>
        </div>
      </section>
    </div>
  );
}
