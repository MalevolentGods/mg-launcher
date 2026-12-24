import { useEffect, useState, useRef } from "react";
import { TriangleAlert } from "lucide-react";
import { LiveActions, LiveBatch } from "./views/LiveActions";
import { Downloads } from "./views/Downloads";
import { ProductNav } from "./views/ProductNav";
import { Shell, useNavigation } from "./Shell";
import { Button } from "./components/ui/button";
import { GameCard, GameSettings, mb, type GamePrompt } from "./views/GameCard";
import { ReviewDialog } from "./views/Confirmation";
import { PluginCard } from "./PluginCard";
import { LauncherUpdates } from "./LauncherUpdates";
import { watchCatalog, request as sendControl } from "./bridge/client";
import { catalogPage, canChangeRelease } from "./bridge/catalog";
import {
  dispatchLive,
  enqueue,
  type GameCommand,
  type PluginCommand,
} from "./bridge/live";
import type { CatalogSnapshot } from "./bridge/models";
import "./preview.css";

export function App() {
  const nav = useNavigation();
  const [connection, reconnect] = useState(0);
  const [catalog, replace] = useState<CatalogSnapshot>();
  const [filter, filterBy] = useState("All");
  const [scope, limit] = useState("All products");
  const [query, search] = useState("");
  const [busy, working] = useState("Opening library…");
  const [error, fail] = useState("");
  const [warning, warn] = useState("");
  const [prompt, ask] = useState<(GamePrompt & { review?: string }) | null>(
    null,
  );
  const [updating, updateStatus] = useState("");
  const [transfer, track] = useState("");
  const [outcome, report] = useState("");
  const running = useRef(false);
  const activating = useRef(false);

  async function run(request: GameCommand | PluginCommand, label: string) {
    if (running.current || activating.current) return;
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
        return;
      }
      await dispatchLive(request);
    } catch (e) {
      (plugin ? warn : fail)(String(e));
      if (installing) report("Installation stopped. " + String(e));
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
    await run({ action: "refresh" }, "Checking games…");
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
        await run({ action: "refresh" }, "Checking games…");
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
  const actions = (id: string) => {
    const product = catalog?.products.find((p) => p.id === id);
    if (!product?.review) return;
    return (
      <LiveActions
        product={product}
        disabled={!!busy || !!updating}
        downloads={() => nav.downloads(false)}
        operation={catalog?.operations.find(
          (o) =>
            o.productId === id && !["complete", "cancelled"].includes(o.phase),
        )}
      />
    );
  };
  const detail = catalog?.products.find((p) => p.id === nav.id);
  const products = new Map(catalog?.products.map((p) => [p.id, p]));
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
  const games = (
    page
      ? page.products.flatMap((p) => (p.source === "games" ? [p.details] : []))
      : []
  ).filter((g) =>
    detail
      ? detail.id === "games:" + g.id
      : filter !== "Plugins" && (!library || g.installed) && visible(g.title),
  );
  const allPlugins = catalog
    ? catalog.products.flatMap((p) =>
        p.source === "plugins" ? [p.details] : [],
      )
    : [];
  const shown = (
    page
      ? page.products.flatMap((p) =>
          p.source === "plugins" ? [p.details] : [],
        )
      : allPlugins
  ).filter((p) =>
    detail
      ? detail.id === "plugins:" + p.id
      : filter !== "Games" && (!library || p.state.active) && visible(p.title),
  );
  const prompted = prompt && products.get(`games:${prompt.game.id}`);
  const canConfirm =
    prompt &&
    prompted?.source === "games" &&
    prompt.review === prompted.review &&
    prompted.installed === prompt.game.installed &&
    (prompt.target
      ? prompted.details.versions.some(
          (v) =>
            v.tag === prompt.target?.tag && v.digest === prompt.target.digest,
        ) && canChangeRelease(prompted, prompt.target.tag, "install")
      : prompted.actions.includes("uninstall"));
  function confirm() {
    if (!prompt) return;
    const { game, target } = prompt;

    ask(null);
    if (target)
      void run(
        {
          action: "install",
          id: game.id,
          tag: target.tag,
          digest: target.digest,
          consent: true,
        },
        "Downloading and verifying " + game.title + "…",
      );
    else if (game.installed)
      void run(
        { action: "uninstall", id: game.id, tag: game.installed },
        "Removing " + game.title + "…",
      );
  }

  return (
    <Shell
      nav={nav}
      detail={!!detail}
      busy={!!updating || !!busy}
      status={updating || busy || "Refresh catalog"}
      refresh={refresh}
      toolbar={
        <>
          <LauncherUpdates
            busy={!!updating || !!busy || !!prompt}
            working={(label) => {
              activating.current = !!label;
              updateStatus(label);
            }}
            version={catalog?.launcherVersion}
            settings={nav.page === "Settings"}
          />
          {catalog && (
            <LiveBatch
              catalog={catalog}
              disabled={!!updating || !!busy || !!prompt}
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
              <p>Games and plugins are verified independently.</p>
              {catalog?.feeds.map((f) => (
                <p key={f.source}>
                  {f.source === "games" ? "Games" : "Plugins"} · {f.status}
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
          {catalog?.products.map(
            (p) =>
              p.source === "games" &&
              p.installed && (
                <section key={p.id} className="setting">
                  <div>
                    <h2>
                      {p.name} · {p.installed}
                    </h2>
                    <GameSettings
                      game={p.details}
                      send={run}
                      disabled={
                        !!busy ||
                        !!updating ||
                        pending(p.id)?.phase === "replacing"
                      }
                    />
                  </div>
                </section>
              ),
          )}
          {allPlugins.map((p) => (
            <section className="setting" key={p.id}>
              <div className="min-w-0">
                <h2>{p.title} · VST3</h2>
                <p className="break-all">{p.path}</p>
              </div>
            </section>
          ))}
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
          className="preview-filters mb-5 flex gap-2"
        >
          {["All", "Games", "Plugins"].map((f) => (
            <Button
              key={f}
              aria-pressed={filter === f}
              variant={filter === f ? "default" : "outline"}
              onClick={() => filterBy(f)}
            >
              {f}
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

      {!busy && !games.length && !shown.length && (
        <p>
          {query || scope !== "All products" || filter !== "All"
            ? "No matching products."
            : library
              ? "Install a product from Discover to see it here."
              : "No products available. Refresh to try again."}
        </p>
      )}
      <div className={detail ? "catalog-detail" : "preview-grid"}>
        {games.map((g) => (
          <GameCard
            key={"games:" + g.id}
            detail={!!detail}
            open={() => nav.open("games:" + g.id)}
            product={products.get(`games:${g.id}`)}
            actions={actions("games:" + g.id)}
            game={g}
            busy={!!updating || !!busy}
            pending={pending("games:" + g.id)?.phase}
            ask={(q) =>
              ask({ ...q, review: products.get(`games:${g.id}`)?.review })
            }
            send={run}
          />
        ))}
        {shown.map((p) => (
          <PluginCard
            key={JSON.stringify(["plugins", p.id, !!detail])}
            detail={!!detail}
            open={() => nav.open("plugins:" + p.id)}
            product={products.get(`plugins:${p.id}`)}
            actions={actions("plugins:" + p.id)}
            plugin={p}
            busy={!!updating || !!busy || !!pending("plugins:" + p.id)}
            send={run}
          />
        ))}
      </div>
      {prompt && (
        <ReviewDialog
          close={() => ask(null)}
          action={
            <Button
              disabled={!!updating || !!busy || !canConfirm}
              onClick={confirm}
            >
              {prompt.target ? "Accept and continue" : "Uninstall"}
            </Button>
          }
        >
          <h2 id="install-title">
            {prompt.label} {prompt.game.title}{" "}
            {prompt.target?.tag ?? prompt.game.installed}?
          </h2>
          {!canConfirm && (
            <p role="alert">
              This release changed. Cancel and review it again.
            </p>
          )}
          {prompt.target ? (
            <>
              <p className="text-amber-200 flex gap-2 items-center">
                <TriangleAlert size={18} />
                Unsigned {prompt.target.beta ? "prerelease" : "game"}
              </p>
              <p>
                The catalog verifies the download. The operating system may warn
                or block launch. Only continue if you trust this build.
              </p>
              <p>
                {mb(prompt.target.size)} download · {mb(prompt.target.disk)}{" "}
                installed
              </p>
              {prompt.game.installed && (
                <p>
                  Back up your saves before switching versions. They may be
                  incompatible.
                </p>
              )}
            </>
          ) : (
            <p>
              Remove the installed game files from this library. Saves outside
              the game folder will stay on this device.
            </p>
          )}
        </ReviewDialog>
      )}
    </Shell>
  );
}
