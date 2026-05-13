import { Badge } from "../components/ui/badge";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "../components/ui/table";
import { OverviewPageProps } from "../types/dashboard";

export default function OverviewPage(props: OverviewPageProps) {
  const { count, leaseStats, adminDashboard, httpsRatio } = props;
  const riskyRows = (adminDashboard?.risky_proxies ?? []).slice(0, 6);
  const metrics = [
    { key: "Total Proxies", value: count.total },
    { key: "HTTPS Ratio", value: httpsRatio },
    { key: "Available", value: leaseStats?.available ?? 0 },
    { key: "Leased", value: leaseStats?.leased ?? 0 },
    { key: "Cooling", value: leaseStats?.cooling ?? 0 },
    { key: "Health Score", value: leaseStats?.avg_score ?? 0 },
    { key: "Events 5m", value: leaseStats?.events_5m ?? 0 },
    { key: "Success Rate 5m", value: `${leaseStats?.success_rate_5m ?? 0}%` },
    { key: "Ban Rate 5m", value: `${leaseStats?.ban_rate_5m ?? 0}%` },
    { key: "Paid Source", value: adminDashboard?.paid_count ?? 0 },
    { key: "Free Source", value: adminDashboard?.free_count ?? 0 },
    { key: "Avg Latency", value: `${adminDashboard?.avg_latency_ms ?? 0}ms` },
  ];

  return (
    <div className="flex h-full flex-col gap-2 overflow-hidden p-3">
      <header className="flex items-center justify-between border-b border-border/20 pb-2">
        <div>
          <h2 className="text-xl font-semibold tracking-tight">Overview</h2>
          <p className="mt-0.5 text-xs text-muted-foreground">
            Single-page global health and risky IP snapshot.
          </p>
        </div>
        <Badge variant="success" className="h-5 px-2 py-0 text-[10px]">Live</Badge>
      </header>

      <section className="rounded-md border border-border/20 bg-background/40 p-2">
        <p className="mb-2 text-[10px] font-bold uppercase tracking-wider text-muted-foreground">Metrics</p>
        <div className="grid grid-cols-2 gap-x-4 gap-y-1 text-[11px] lg:grid-cols-3 xl:grid-cols-4">
          {metrics.map((item) => (
            <div key={item.key} className="flex items-center justify-between border-b border-border/10 py-0.5">
              <span className="text-muted-foreground">{item.key}</span>
              <span className="font-mono text-foreground">{item.value}</span>
            </div>
          ))}
        </div>
      </section>

      <section className="min-h-0 rounded-md border border-border/20 bg-background/40 p-2">
        <div className="mb-2 flex items-center justify-between">
          <p className="text-[10px] font-bold uppercase tracking-wider text-muted-foreground">Risky IP List</p>
          <span className="text-[10px] text-muted-foreground">Top {riskyRows.length}</span>
        </div>
        <Table className="text-[11px]">
          <TableHeader>
            <TableRow>
              <TableHead className="h-8 px-2 py-0 text-[10px]">Proxy</TableHead>
              <TableHead className="h-8 px-2 py-0 text-[10px]">Fail</TableHead>
              <TableHead className="h-8 px-2 py-0 text-[10px]">Streak</TableHead>
              <TableHead className="h-8 px-2 py-0 text-[10px]">Score</TableHead>
              <TableHead className="h-8 px-2 py-0 text-[10px]">Tier</TableHead>
              <TableHead className="h-8 px-2 py-0 text-[10px]">Latency</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {riskyRows.map((row) => (
              <TableRow key={row.proxy} className="h-8">
                <TableCell className="px-2 py-0 font-mono text-[11px]">{row.proxy}</TableCell>
                <TableCell className="px-2 py-0">{row.fail_count}</TableCell>
                <TableCell className="px-2 py-0">{row.fail_streak}</TableCell>
                <TableCell className="px-2 py-0 font-mono text-[10px]">{row.score.toFixed(2)}</TableCell>
                <TableCell className="px-2 py-0">
                  <Badge variant={row.source_tier === "paid" ? "warning" : "secondary"} className="h-5 px-1.5 py-0 text-[10px]">
                    {row.source_tier}
                  </Badge>
                </TableCell>
                <TableCell className="px-2 py-0 font-mono text-[10px]">{row.avg_latency_ms}ms</TableCell>
              </TableRow>
            ))}
            {riskyRows.length === 0 && (
              <TableRow>
                <TableCell colSpan={6} className="h-16 text-center text-[11px] text-muted-foreground">
                  No risky proxies.
                </TableCell>
              </TableRow>
            )}
          </TableBody>
        </Table>
      </section>
    </div>
  );
}
