import { useEffect, useState, useRef } from "react";
import { AccountControl } from "./views/AccountControl";
import type { Invitation } from "./views/Friends";
import { ProductCard } from "./views/ProductCard";
import { LiveBatch } from "./views/LiveActions";
import { Downloads } from "./views/Downloads";
import { ProductNav } from "./views/ProductNav";
import { Shell, useNavigation } from "./Shell";
import { Button } from "./components/ui/button";
import { LauncherUpdates } from "./LauncherUpdates";
import { watchCatalog, request as sendControl } from "./bridge/client";
import { catalogPage } from "./bridge/catalog";
import {
  dispatchLive,
  enqueue,
  type GameCommand,
  type PluginCommand,
} from "./bridge/live";
import type { CatalogSnapshot } from "./bridge/models";
import "./preview.css";

const productTypes = [
  ["all", "All"],
  ["game", "Games"],
  ["application", "Applications"],
  ["plugin", "Plugins"],
] as const;

export function App() {
  const nav = useNavigation();
  const [connection, reconnect] = useState(0);
  const [catalog, replace] = useState<CatalogSnapshot>();
  const [filter, filterBy] = useState<(typeof productTypes)[number][0]>("all");
  const [scope, limit] = useState("All products");
  const [query, search] = useState("");
  const [busy, working] = useState("Opening library…");
  const [error, fail] = useState("");
  const [warning, warn] = useState("");
  const [updating, updateStatus] = useState("");
  const [transfer, track] = useState("");
  const [outcome, report] = useState("");
  const running = useRef(false);
  const activating = useRef(false);

  async function run(request: GameCommand | PluginCommand, label: string) {
    if (running.current || activating.current) return false;
    running.current = true;
    working(label);
    const plugin = request.action.startsWith("plugin");
    const installing =
      request.action === "install" ||
      (request.action === "pluginChange" && request.operation === "install");
    if (installing) {
      track(label);
      report("");
    }
    if (plugin) warn("");
    else fail("");
    try {
      if (installing) {
        const product = catalog?.products.find(
          (p) => p.id === (plugin ? "plugins:" : "games:") + request.id,
        );
        const tag =
          request.action === "install"
            ? request.tag
            : product?.source === "plugins"
              ? product.details.versions.find(
                  (v) => v.digest === request.digest,
                )?.tag
              : undefined;
        if (!product?.review || !tag)
          throw new Error("Refresh the catalog and review this release again.");
        await enqueue(product.id, tag, request.digest, product.review);
        report("");
        return true;
      }
      await dispatchLive(request);
      return true;
    } catch (e) {
      (plugin ? warn : fail)(String(e));
      if (installing) report("Installation stopped. " + String(e));
      return false;
    } finally {
      if (installing) track("");
      running.current = false;
      working("");
    }
  }

  async function refresh() {
    if (!catalog) {
      reconnect((n) => n + 1);
      return;
    }
    await run({ action: "refresh" }, "Checking games and applications…");
    await run({ action: "pluginRefresh" }, "Checking plugins…");
  }
  useEffect(() => {
    let active = true;
    type Source = "games" | "plugins";
    const timers = new Map<Source, number>();
    const retries = new Map<Source, number>();
    function defer(source: Source, delay: number) {
      window.clearTimeout(timers.get(source));
      timers.set(
        source,
        window.setTimeout(
          () => void check(source),
          Math.min(delay, 2147483647),
        ),
      );
    }
    async function check(source: Source) {
      if (!active) return;
      window.clearTimeout(timers.get(source));
      timers.delete(source);
      const wait = (retries.get(source) ?? 0) - Date.now();
      if (wait > 0) return defer(source, wait);
      if (
        running.current ||
        activating.current ||
        document.querySelector("dialog[open]")
      )
        return defer(source, 1000);
      if (source === "games")
        await run({ action: "refresh" }, "Checking games and applications…");
      else await run({ action: "pluginRefresh" }, "Checking plugins…");
    }
    let stop: (() => void) | undefined;
    async function start() {
      // Reconcile before subscribing so startup recovery cannot race a
      // catalog invalidation against the game handler's exclusive lock.
      await run({ action: "pluginSnapshot" }, "Reading installed plugins…");
      if (!active) return;
      stop = await watchCatalog(
        (next) => {
          if (!active) return;
          for (const feed of next.feeds) {
            const source = feed.source;
            if (source === "fixtures") continue;
            const retry = (feed.retryAt ?? 0) * 1000;
            if (retry === (retries.get(source) ?? 0)) continue;
            retries.set(source, retry);
            window.clearTimeout(timers.get(source));
            timers.delete(source);
            if (retry > Date.now()) defer(source, retry - Date.now());
          }
          replace(next);
        },
        (e) => {
          if (active) fail(String(e));
        },
      );
      if (!active) {
        stop();
        return;
      }
      await check("games");
      await check("plugins");
    }
    void start().catch((e) => {
      if (active) {
        working("");
        fail(String(e));
      }
    });
    const timer = window.setInterval(async () => {
      await check("games");
      await check("plugins");
    }, 86400000);
    return () => {
      active = false;
      stop?.();
      window.clearInterval(timer);
      for (const id of timers.values()) window.clearTimeout(id);
    };
  }, [connection]);
  const pending = (id: string) =>
    catalog?.operations.find(
      (op) =>
        op.productId === id && !["complete", "cancelled"].includes(op.phase),
    );
  const detail = catalog?.products.find((p) => p.id === nav.id);
  // Friend invitations currently carry a Dan's Grove room code, not a product ID.
  const grove = catalog?.products.find((p) => p.id === "games:dans-grove");
  function invitation(): Invitation {
    if (grove?.source !== "games" || grove.category === "application")
      return { reason: "Dan’s Grove is unavailable in the catalog." };
    const operation = pending(grove.id);
    if (operation)
      return {
        reason:
          operation.phase === "failed" || operation.phase === "paused"
            ? "Check Downloads to resolve the interrupted transfer."
            : "Wait for the download or update to finish.",
      };
    if (!grove.installed) {
      return {
        viewGame: () => {
          if (nav.page === "Downloads" || nav.page === "Settings")
            nav.navigate("Discover");
          nav.open(grove.id);
        },
      };
    }
    if (busy || updating)
      return { reason: "The launcher is busy. Try again shortly." };
    if (!grove.details.connect || !grove.actions.includes("launch"))
      return { reason: "Online play is unavailable for this installation." };
    return { join: true };
  }

  const library = nav.page === "Library";
  const page =
    catalog &&
    catalogPage(catalog, library && !detail ? "Library" : "Discover");
  if (page && !detail)
    page.products = page.products.filter((p) =>
      scope === "Favorites"
        ? p.favorite
        : scope === "Installed"
          ? p.installed
          : scope === "Updates"
            ? p.releases.some((r) => r.action === "update" && !r.reason)
            : true,
    );
  const visible = (title: string) =>
    title.toLowerCase().includes(query.trim().toLowerCase());
  const shown =
    page?.products.filter((p) =>
      detail
        ? detail.id === p.id
        : (filter === "all" || filter === p.category) && visible(p.name),
    ) ?? [];
  return (
    <Shell
      nav={nav}
      account={
        <AccountControl
          account={catalog?.account}
          invitation={invitation()}
          opening={
            (!catalog && !error) || busy === "Checking games and applications…"
          }
          refresh={refresh}
        />
      }
      detail={!!detail}
      busy={!!updating || !!busy}
      status={updating || busy || "Refresh catalog"}
      refresh={refresh}
      toolbar={
        <>
          <LauncherUpdates
            busy={!!updating || !!busy}
            working={(label) => {
              activating.current = !!label;
              updateStatus(label);
            }}
            version={catalog?.launcherVersion}
            settings={nav.page === "Settings"}
          />
          {catalog && (
            <LiveBatch
              hidden={nav.page === "Settings"}
              catalog={catalog}
              disabled={!!updating || !!busy}
              downloads={() => nav.downloads(false)}
            />
          )}
          {error && (
            <p role="alert" className="mb-5 text-amber-200">
              {error}.{" "}
              {catalog?.feeds.some(
                (f) => f.source === "games" && f.status === "cached",
              )
                ? "Showing your last verified library."
                : ""}
            </p>
          )}
          {warning && (
            <p role="alert" className="mb-4 text-amber-200">
              {warning}{" "}
              <button
                className="underline"
                disabled={!!updating || !!busy}
                onClick={() =>
                  run({ action: "pluginRefresh" }, "Checking plugins…")
                }
              >
                Retry
              </button>
            </p>
          )}
          {page?.warnings.map(
            (w) =>
              w.message !== error &&
              w.message !== warning && (
                <p key={w.source} role="alert">
                  {w.source} · {w.message}
                </p>
              ),
          )}
        </>
      }
      downloads={
        <Downloads
          items={catalog?.operations ?? []}
          run={async (command) => {
            fail("");
            try {
              await sendControl(command);
            } catch (e) {
              fail(String(e));
            }
          }}
          activity={{ current: updating || transfer, outcome }}
        />
      }
      settings={
        <div className="settings">
          <section className="setting">
            <div>
              <h2>Catalog</h2>
              <p>
                Games and applications share a signed catalog. Plugins are
                verified separately.
              </p>
              {catalog?.feeds.map((f) => (
                <p key={f.source}>
                  {f.source === "games" ? "Games and applications" : "Plugins"}{" "}
                  · {f.status}
                  {f.sequence && f.sequence !== "0"
                    ? " · Revision " + f.sequence
                    : ""}
                  {f.lastSuccess
                    ? " · Last verified " +
                      new Date(f.lastSuccess * 1000).toLocaleString()
                    : ""}
                  {f.retryAt && f.retryAt * 1000 > Date.now()
                    ? " · Automatic checks deferred until " +
                      new Date(f.retryAt * 1000).toLocaleTimeString()
                    : ""}
                </p>
              ))}
            </div>
          </section>
        </div>
      }
    >
      {detail ? (
        <ProductNav
          name={detail.name}
          installed={detail.installed}
          back={() => nav.back(detail.id)}
        />
      ) : (
        <div
          role="group"
          aria-label="Product type"
          className="preview-filters mb-5 flex flex-wrap gap-2"
        >
          {productTypes.map(([f, label]) => (
            <Button
              key={f}
              aria-pressed={filter === f}
              variant={filter === f ? "default" : "outline"}
              onClick={() => filterBy(f)}
            >
              {label}
            </Button>
          ))}
          {catalog && (
            <select
              className="bg-zinc-900 rounded px-2"
              aria-label="Library filter"
              value={scope}
              onChange={(e) => limit(e.target.value)}
            >
              {["All products", "Favorites", "Installed", "Updates"].map(
                (v) => (
                  <option key={v}>{v}</option>
                ),
              )}
            </select>
          )}
          <input
            className="catalog-search"
            type="search"
            aria-label="Search catalog"
            placeholder="Search titles"
            value={query}
            onChange={(e) => search(e.target.value)}
          />
        </div>
      )}

      {!busy && !shown.length && (
        <p>
          {query || scope !== "All products" || filter !== "all"
            ? "No matching products."
            : library
              ? "Install a product from Discover to see it here."
              : "No products available. Refresh to try again."}
        </p>
      )}
      <div className={detail ? "catalog-detail" : "preview-grid"}>
        {shown.map(
          (product) =>
            product.source !== "fixtures" && (
              <ProductCard
                key={product.id}
                detail={!!detail}
                open={() => nav.open(product.id)}
                product={product}
                account={catalog?.account}
                busy={!!updating || !!busy}
                operation={pending(product.id)}
                downloads={() => nav.downloads(false)}
                send={run}
              />
            ),
        )}
      </div>
    </Shell>
  );
}
