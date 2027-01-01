import { useState } from "react";
import { Star, FolderOpen, ShieldCheck } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import type {
  CatalogProduct,
  CatalogSnapshot,
  Operation,
} from "../bridge/models";
import { Button } from "../components/ui/button";
import { ReviewDialog } from "./Confirmation";
import { size } from "./format";

type Action =
  | "favorite"
  | "verify"
  | "repair"
  | "restore"
  | "reveal"
  | "decline"
  | "reapprove"
  | "recover";
type Offer = {
  product: string;
  name: string;
  tag: string;
  digest: string;
  review: string;
  bytes: number;
  category: CatalogProduct["category"];
  from: string;
};

export function updateFor(p: CatalogProduct): Offer | undefined {
  if (!p.installed || !p.review || p.source === "fixtures") return;
  const v = p.details.versions.find(
    (v) =>
      !v.beta &&
      (!("approved" in v) ||
        (v.approved && "compatible" in v && v.compatible)) &&
      p.releases.some(
        (r) => r.version === v.tag && r.action === "update" && !r.reason,
      ),
  );
  if (!v) return;
  return {
    product: p.id,
    name: p.name,
    from: p.installed,
    tag: v.tag,
    digest: v.digest,
    review: p.review,
    bytes: v.size,
    category: p.category,
  };
}

export function useLiveActions({
  product: p,
  operation,
  disabled,
  downloads,
}: {
  product: CatalogProduct;
  operation?: Operation;
  disabled: boolean;
  downloads: () => void;
}) {
  const [message, report] = useState("");
  const [running, setRunning] = useState(false);
  const [prompt, ask] = useState<{
    action: "repair" | "restore";
    digest: string;
    review?: string;
  }>();
  const offer = updateFor(p);
  const blocked = disabled || running || !p.review;
  async function run(action: Action, digest = p.activeDigest ?? "") {
    if (blocked) return;
    ask(undefined);
    setRunning(true);
    report("");
    try {
      const result = await invoke<{ preserved?: string }>("dispatch", {
        request: {
          command: "maintain",
          product: p.id,
          action,
          digest,
          review: p.review ?? "",
        },
      });
      if (action === "verify") report("Installed files verified.");
      if (action === "repair")
        report("Repair complete. Installed files verified.");
      if (action === "restore")
        report(
          result?.preserved
            ? "Backup restored. Previous files preserved in " + result.preserved
            : "Local backup restored.",
        );
    } catch (e) {
      report(String(e));
    } finally {
      setRunning(false);
    }
  }
  const local = !operation && !!p.activeDigest;
  return {
    running,
    favorite: (
      <Button
        disabled={blocked}
        variant="ghost"
        size="icon"
        aria-label={(p.favorite ? "Unfavorite " : "Favorite ") + p.name}
        aria-pressed={!!p.favorite}
        onClick={() => run("favorite")}
      >
        <Star size={18} fill={p.favorite ? "currentColor" : "none"} />
      </Button>
    ),
    progress: operation && (
      <>
        <Button variant="outline" onClick={downloads}>
          Downloads · {operation.phase}
        </Button>
        {operation.phase === "recovering" && (
          <Button disabled={blocked} onClick={() => run("recover")}>
            Retry recovery
          </Button>
        )}
      </>
    ),
    files: local && (
      <>
        <Button
          variant="outline"
          disabled={blocked}
          onClick={() => run("verify")}
        >
          <ShieldCheck size={16} /> Verify
        </Button>
        <Button
          variant="outline"
          disabled={blocked}
          onClick={() => run("reveal")}
        >
          <FolderOpen size={16} /> Show folder
        </Button>
      </>
    ),
    more: local && (p.repairable || p.localBackup || offer) && (
      <>
        {p.repairable && (
          <Button
            variant="outline"
            disabled={blocked}
            onClick={() =>
              ask({
                action: "repair",
                digest: p.activeDigest!,
                review: p.review,
              })
            }
          >
            Repair
          </Button>
        )}
        {p.localBackup && (
          <Button
            variant="outline"
            disabled={blocked}
            onClick={() =>
              ask({
                action: "restore",
                digest: p.localBackup!.digest,
                review: p.review,
              })
            }
          >
            Restore {p.localBackup.tag} offline
          </Button>
        )}
        {offer && (
          <Button
            variant="ghost"
            disabled={blocked}
            onClick={() =>
              run(
                offer.digest === p.declined ? "reapprove" : "decline",
                offer.digest,
              )
            }
          >
            {offer.digest === p.declined ? "Allow" : "Skip"} {offer.tag}
          </Button>
        )}
      </>
    ),
    message: message && (
      <p role="status" className="w-full">
        {message}
      </p>
    ),
    dialog: prompt && (
      <ReviewDialog
        close={() => ask(undefined)}
        action={
          <Button
            disabled={
              blocked ||
              !!operation ||
              prompt.review !== p.review ||
              prompt.digest !==
                (prompt.action === "repair"
                  ? p.activeDigest
                  : p.localBackup?.digest)
            }
            onClick={() => run(prompt.action, prompt.digest)}
          >
            Confirm {prompt.action}
          </Button>
        }
      >
        <h2 id="install-title">
          {prompt.action === "repair"
            ? "Repair " + p.installed
            : "Restore " + p.localBackup?.tag}{" "}
          · {p.name}
        </h2>
        <p>
          {prompt.action === "repair"
            ? "Close the product and any plugin hosts. Restore missing files from the verified local package. Changed or additional files stop repair."
            : `Switch to the previously installed unsigned ${p.category} from its verified local archive. Back up your ${p.category === "application" ? "projects" : "saves"} first.`}
        </p>
      </ReviewDialog>
    ),
  };
}

type Result = { product: string; operationId: string; digest: string };
export function LiveBatch({
  catalog,
  hidden,
  disabled,
  downloads,
}: {
  catalog: CatalogSnapshot;
  hidden?: boolean;
  disabled: boolean;
  downloads: () => void;
}) {
  const [review, show] = useState<Offer[]>([]);
  const [accepted, accept] = useState<string[]>([]);
  const [results, record] = useState<Result[]>([]);
  const [error, report] = useState("");
  const [sending, send] = useState(false);
  if (hidden) return null;
  const offers = catalog.products.flatMap((p) => {
    const offer = updateFor(p);
    return offer &&
      offer.digest !== p.declined &&
      !catalog.operations.some(
        (o) =>
          o.productId === p.id && !["complete", "cancelled"].includes(o.phase),
      ) &&
      !catalog.feeds.some((f) => f.source === p.source && f.warning)
      ? [offer]
      : [];
  });
  const safe =
    review.length > 0 &&
    review.every(
      (e) =>
        accepted.includes(e.product) &&
        offers.some(
          (o) =>
            o.product === e.product &&
            o.digest === e.digest &&
            o.review === e.review &&
            o.tag === e.tag,
        ),
    );
  async function confirm() {
    if (!safe || disabled || sending) return;
    send(true);
    report("");
    record([]);
    const entries = review.map(({ product, digest, tag, review }) => ({
      product,
      digest,
      tag,
      review,
      requestId: crypto.randomUUID(),
      consent: true,
    }));
    show([]);
    try {
      record(
        await invoke<Result[]>("dispatch", {
          request: { command: "batch", entries },
        }),
      );
    } catch (e) {
      report(String(e));
    } finally {
      send(false);
    }
  }
  const failed: string[] = [];
  let verified = 0;
  for (const item of results) {
    const op = catalog.operations.find(
      (o) => o.id === item.operationId && o.productId === item.product,
    );
    const p = catalog.products.find((p) => p.id === item.product);
    const phase = op?.phase ?? catalog.batchOutcomes?.[item.operationId];
    if (!phase) continue;
    if (phase === "complete" && p?.activeDigest === item.digest) verified++;
    else if (
      ["complete", "cancelled", "waiting", "failed", "recovering"].includes(
        phase,
      )
    )
      failed.push(p?.name ?? item.product);
  }
  return (
    <>
      {offers.length > 0 && (
        <Button
          variant="outline"
          className="mb-4"
          disabled={disabled || sending}
          onClick={() => {
            accept([]);
            show(offers);
          }}
        >
          Update all ({offers.length})
        </Button>
      )}
      {error && <p role="alert">{error}</p>}
      {sending && <p role="status">Rechecking all selections…</p>}
      {!!results.length && (
        <p role="status">
          {verified} of {results.length} updates verified.{" "}
          {failed.length > 0 && "Check " + failed.join(", ") + ". "}
          <button className="underline" onClick={downloads}>
            View downloads
          </button>
        </p>
      )}
      {!!review.length && (
        <ReviewDialog
          close={() => show([])}
          action={
            <Button disabled={!safe || disabled || sending} onClick={confirm}>
              Install reviewed updates
            </Button>
          }
        >
          <h2 id="install-title">Review updates across the library</h2>
          <p>
            Filters do not limit this list. Only accept unsigned builds you
            trust. Back up saves and projects. Close games, applications, plugin
            hosts and scanners.
          </p>
          {review.map((o) => (
            <label key={o.product} className="flex gap-2 my-3">
              <input
                type="checkbox"
                checked={accepted.includes(o.product)}
                onChange={(e) =>
                  accept(
                    e.target.checked
                      ? [...accepted, o.product]
                      : accepted.filter((id) => id !== o.product),
                  )
                }
              />
              {o.name} · {o.from} → {o.tag} · {size(o.bytes)} ·{" "}
              {o.category === "plugin"
                ? "Host approved VST3"
                : o.category === "application"
                  ? "Application"
                  : "Game"}
            </label>
          ))}
          {review.some(
            (e) =>
              !offers.some(
                (o) =>
                  o.product === e.product &&
                  o.digest === e.digest &&
                  o.review === e.review,
              ),
          ) && <p role="alert">Selection changed. Cancel and review again.</p>}
        </ReviewDialog>
      )}
    </>
  );
}
