import { Filter } from "lucide-react";
import { useMemo, useState } from "react";

import { Input } from "../components/ui/input";
import { LogPageProps } from "../types/dashboard";

export default function LogPage(props: LogPageProps) {
  const { logs, busy } = props;
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("all");

  const categories = useMemo(() => {
    const set = new Set(logs.map((item) => item.category));
    return ["all", ...Array.from(set)];
  }, [logs]);

  const lines = useMemo(() => {
    const q = query.trim().toLowerCase();
    return logs
      .filter((item) => {
        const passCategory = category === "all" || item.category === category;
        const passQuery =
          !q ||
          item.category.toLowerCase().includes(q) ||
          item.message.toLowerCase().includes(q);
        return passCategory && passQuery;
      })
      .map((item) => {
        const ms = item.created_at > 10_000_000_000 ? item.created_at : item.created_at * 1000;
        const ts = new Date(ms).toLocaleString();
        return `[${ts}] [${item.category}] ${item.message}`;
      })
      .join("\n");
  }, [logs, query, category]);

  return (
    <div className="flex h-full min-h-0 w-full flex-col gap-2 p-3">
      <div className="flex h-9 items-center gap-2 rounded-md border border-border/20 bg-background/55 px-2">
        <Input
          className="h-7 max-w-xs text-[11px]"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="Search logs..."
        />
        <div className="flex items-center gap-1 rounded-sm border border-border/20 px-1.5 py-1">
          <Filter className="size-3 text-muted-foreground" />
          <select
            value={category}
            onChange={(event) => setCategory(event.target.value)}
            className="bg-transparent text-[11px] text-foreground outline-none"
          >
            {categories.map((value) => (
              <option key={value} value={value}>
                {value}
              </option>
            ))}
          </select>
        </div>
        <span className="ml-auto text-[10px] text-muted-foreground">{busy ? "Refreshing..." : `${logs.length} total`}</span>
      </div>

      <div className="min-h-0 flex-1 overflow-auto rounded-md border border-border/20 bg-black/30 p-2">
        {lines ? (
          <pre className="whitespace-pre-wrap break-words font-mono text-[11px] leading-5 text-foreground">
            {lines}
          </pre>
        ) : (
          <div className="flex h-full items-center justify-center text-[11px] text-muted-foreground">
            No logs found.
          </div>
        )}
      </div>
    </div>
  );
}
