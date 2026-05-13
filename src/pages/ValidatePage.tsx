import { RotateCcw, Save } from "lucide-react";

import { Button } from "../components/ui/button";
import { ValidatePageProps } from "../types/dashboard";

export default function ValidatePage(props: ValidatePageProps) {
  const { busy, targetsText, setTargetsText, saveTargets, resetTargetsText } = props;

  const targetCount = targetsText
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean).length;

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 p-3">
      <section className="flex h-9 items-center justify-between gap-2 rounded-md border border-border/20 bg-background/55 px-2">
        <div className="text-[11px] text-muted-foreground">
          Validation Targets ({targetCount})
        </div>
        <div className="flex items-center gap-1.5">
          <Button
            size="sm"
            variant="secondary"
            className="h-7 px-2 text-[11px]"
            onClick={resetTargetsText}
            disabled={busy}
          >
            <RotateCcw className="size-3.5" />
            Reset
          </Button>
          <Button
            size="sm"
            className="h-7 px-2 text-[11px]"
            onClick={() => void saveTargets()}
            disabled={busy}
          >
            <Save className="size-3.5" />
            {busy ? "Saving..." : "Save"}
          </Button>
        </div>
      </section>

      <section className="min-h-0 flex-1 overflow-hidden rounded-md border border-border/20 bg-background/55">
        <textarea
          value={targetsText}
          onChange={(event) => setTargetsText(event.target.value)}
          placeholder={"One URL per line\nhttp://httpbin.org\nhttps://www.qq.com"}
          className="h-full w-full resize-none bg-transparent p-2 font-mono text-[11px] leading-5 text-foreground outline-none placeholder:text-muted-foreground/70"
          spellCheck={false}
        />
      </section>
    </div>
  );
}
