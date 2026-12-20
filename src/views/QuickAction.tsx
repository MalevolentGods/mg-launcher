import { useState, useRef } from "react";
import type { Browse, ProductData, Quote } from "../bridge/models";
import { Button } from "../components/ui/button";
import { Confirmation } from "./Confirmation";
export function update(p: ProductData) {
  return (
    p.update ??
    (!!p.installed &&
      !!p.version &&
      p.version.localeCompare(p.installed, "en", { numeric: true }) > 0)
  );
}
export function Status({ p }: { p: ProductData }) {
  const warning =
    p.health && !["absent", "ready"].includes(p.health)
      ? p.health
      : p.reason
        ? "Unavailable"
        : null;
  return (
    <span className="availability">
      {warning ||
        (update(p)
          ? "Update available"
          : p.installed
            ? "Installed · " + p.installed
            : p.version
              ? "Available · " + p.version
              : "Unavailable")}
    </span>
  );
}
export function QuickAction({ p, browse }: { p: ProductData; browse: Browse }) {
  const { open, run, offline, operations } = browse;
  const [quote, setQuote] = useState<Quote>(),
    [busy, setBusy] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const active = operations?.some(
    (o) =>
      o.productId === p.id &&
      !["complete", "cancelled", "failed"].includes(o.phase),
  );
  const plugin = p.category === "plugin";
  const action =
    active ||
    p.approval ||
    (p.installed ? p.health !== "ready" : p.reason || !p.version)
      ? "Details"
      : !p.installed
        ? plugin
          ? "Choose parts"
          : "Install"
        : update(p) && !offline
          ? "Update"
          : plugin && !p.selected?.includes("portable")
            ? "Manage"
            : p.category === "game"
              ? "Play"
              : "Launch";
  function close() {
    setQuote(undefined);
    trigger.current?.focus();
  }
  async function start() {
    setBusy(true);
    try {
      if (action === "Play" || action === "Launch")
        await run({
          command: "launch",
          productId: p.id,
          componentId: "portable",
        });
      else if (action === "Install" || action === "Update") {
        const kind = action === "Install" ? "install" : "update";
        const q = (await run({
          command: "preview",
          productId: p.id,
          action: kind,
          selection: {},
        })) as Quote | undefined;
        if (q) setQuote({ ...q, action: kind });
      } else open(p.id);
    } finally {
      setBusy(false);
    }
  }
  async function confirm() {
    if (!quote || quote.elevation !== false || busy) return;
    close();
    setBusy(true);
    try {
      await run({
        command: "confirm",
        quoteId: quote.quoteId,
        requestId: crypto.randomUUID(),
      });
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <Button
        ref={trigger}
        aria-label={action + " " + p.name}
        disabled={busy || (action === "Install" && offline)}
        onClick={start}
      >
        {action}
      </Button>
      {quote && (
        <Confirmation p={p} quote={quote} close={close} confirm={confirm} />
      )}
    </>
  );
}
