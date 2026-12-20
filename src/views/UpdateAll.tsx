import { useRef, useState } from "react";
import type { Browse, ProductData, Quote, Snapshot } from "../bridge/models";
import { Button } from "../components/ui/button";
import { componentName, ReviewDialog } from "./Confirmation";
import { update } from "./QuickAction";
import { size } from "./format";

type Entry = { product: ProductData; quote: Quote };
export function UpdateAll({ browse }: { browse: Browse }) {
  const { products, run, offline, operations } = browse;
  const [entries, setEntries] = useState<Entry[]>([]),
    [busy, setBusy] = useState(false),
    [message, report] = useState(""),
    [outcome, setOutcome] = useState<"success" | "attention">();
  const trigger = useRef<HTMLButtonElement>(null);
  const eligible = products.filter(
    (p) =>
      p.installed &&
      p.health === "ready" &&
      update(p) &&
      !p.pin &&
      !p.approval &&
      !p.reason &&
      !operations?.some(
        (op) =>
          op.productId === p.id &&
          !["complete", "cancelled", "failed"].includes(op.phase),
      ),
  );
  function matches(rows: Entry[]) {
    return (
      !offline &&
      rows.every(
        ({ product, quote }) =>
          quote.elevation === false &&
          quote.action === "update" &&
          !!quote.quoteId &&
          quote.version === product.version &&
          !quote.removed?.length &&
          eligible.some(
            (p) =>
              p.id === product.id &&
              p.installed === product.installed &&
              p.version === product.version &&
              p.revision === product.revision,
          ),
      )
    );
  }
  async function preview() {
    if (busy || offline) return;
    setBusy(true);
    setOutcome(undefined);
    report("");
    try {
      const rows: Entry[] = [];
      for (const product of eligible) {
        const quote = (await run({
          command: "preview",
          action: "update",
          productId: product.id,
          selection: {},
        })) as Quote | undefined;
        if (!quote || !matches([{ product, quote }])) {
          report(
            "Could not safely preview " +
              product.name +
              ". No updates started. Review it separately.",
          );
          return;
        }
        rows.push({ product, quote });
      }
      setEntries(rows);
    } finally {
      setBusy(false);
    }
  }
  function close() {
    setEntries([]);
    trigger.current?.focus();
  }
  async function confirm() {
    if (busy || !matches(entries)) return;
    close();
    setBusy(true);
    report("Updating products. See Downloads for progress.");
    try {
      // Each signed selection is checked again by the native queue, which limits parallel transfers.
      const results = await Promise.all(
        entries.map(({ quote }) =>
          run({
            command: "confirm",
            quoteId: quote.quoteId,
            requestId: crypto.randomUUID(),
          }),
        ),
      );
      const snapshot = (await run({ command: "snapshot" })) as
        Snapshot | undefined;
      const pending = entries.filter(
        ({ product, quote }, i) =>
          !snapshot?.operations?.some(
            (op) =>
              op.id === results[i] &&
              op.productId === product.id &&
              op.action === "update" &&
              op.phase === "complete",
          ) ||
          !snapshot.products?.some(
            (p) =>
              p.id === product.id &&
              p.health === "ready" &&
              p.installed === quote.version,
          ),
      );
      setOutcome(pending.length ? "attention" : "success");
      report(
        pending.length
          ? entries.length -
              pending.length +
              " of " +
              entries.length +
              " updates verified. Check " +
              pending.map((e) => e.product.name).join(", ") +
              " in Downloads."
          : "All " + entries.length + " products updated successfully.",
      );
    } finally {
      setBusy(false);
    }
  }
  if (!entries.length && !busy && !message && (offline || eligible.length < 2))
    return null;
  return (
    <>
      <div className="batch" data-outcome={outcome}>
        <span role="status">
          {message || eligible.length + " eligible updates across your library"}
        </span>
        {outcome && browse.downloads && (
          <Button
            variant="outline"
            onClick={() => browse.downloads?.(outcome === "success")}
          >
            {outcome === "success"
              ? "View download history"
              : "Review downloads"}
          </Button>
        )}
        {!offline && eligible.length >= 2 && (
          <Button ref={trigger} disabled={busy} onClick={preview}>
            Update all
          </Button>
        )}
      </div>
      {entries.length > 0 && (
        <ReviewDialog
          close={close}
          action={
            matches(entries) ? (
              <Button onClick={confirm}>Confirm updates</Button>
            ) : null
          }
        >
          <h2 id="install-title">Review {entries.length} updates</h2>
          <p>
            {size(entries.reduce((sum, e) => sum + e.quote.bytes, 0))} total
            download · Up to{" "}
            {size(entries.reduce((sum, e) => sum + e.quote.peak, 0))} peak disk
            space
          </p>
          <div className="batch-items">
            {entries.map(({ product: p, quote: q }) => (
              <div key={p.id}>
                <strong>
                  {p.name} · {p.installed} → {q.version}
                </strong>
                <div>
                  {size(q.bytes)} download · {size(q.peak)} peak space
                </div>
                <details>
                  <summary>Components and locations</summary>
                  {q.components
                    .map((id) => componentName(p, id))
                    .join(", ")} ·{" "}
                  {(q.destinations ?? [q.destination]).join(", ")}
                </details>
              </div>
            ))}
          </div>
          <p>
            {matches(entries)
              ? "Each update replaces its previous backup and can succeed or fail independently. No administrator access."
              : "Your library changed. Cancel and review again."}
          </p>
        </ReviewDialog>
      )}
    </>
  );
}
