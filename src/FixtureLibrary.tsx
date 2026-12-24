import { useCallback, useEffect, useState } from "react";
import { LibraryBig, CloudOff } from "lucide-react";
import { Button } from "./components/ui/button";

import { request, connect, subscribe } from "./bridge/client";
import type { Send, Snapshot, ProductData } from "./bridge/models";
import { Discover } from "./views/Discover";
import { Library } from "./views/Library";
import { Settings, time } from "./views/Settings";
import { Downloads } from "./views/Downloads";
import { Product } from "./views/Product";

import { Shell, useNavigation } from "./Shell";

import { fixtureSnapshot } from "./bridge/catalog";

const initial: Snapshot = {
  products: [],
  status: "unchecked",
  revision: 0,
  profile: "Development",
  folder: undefined,
};
export function FixtureLibrary({ send = request }: { send?: Send }) {
  const [data, replace] = useState(initial),
    [error, setError] = useState(""),
    [errorSource, source] = useState<string>(),
    [loading, busy] = useState(false);
  const nav = useNavigation();
  const { page, showHistory, id, open, back } = nav;
  const native = send === request;
  const load = useCallback(
    async () =>
      native
        ? fixtureSnapshot(await request({ command: "catalogSnapshot" }))
        : ((await send({ command: "snapshot" })) as Snapshot),
    [send, native],
  );
  const run: Send = useCallback(
    async (req) => {
      source(undefined);
      setError("");
      try {
        const result = await send(req);
        if (req.command === "snapshot") replace(result as Snapshot);
        if (
          [
            "confirm",
            "control",
            "verify",
            "refresh",
            "setDefaultRoot",
            "setPreference",
          ].includes(req.command)
        )
          replace(await load());
        return result;
      } catch (e) {
        source(
          req.command === "refresh"
            ? "refresh"
            : (e as { operationId?: string })?.operationId,
        );
        setError(
          (e as { message?: string })?.message ??
            "The library is unavailable. Reconnect and retry.",
        );
        try {
          replace(await load());
        } catch {
          /* Keep the prior local snapshot. */
        }
      }
    },
    [send, load],
  );
  const refresh = useCallback(async () => {
    busy(true);
    try {
      await run({ command: "refresh" });
    } finally {
      busy(false);
    }
  }, [run]);
  useEffect(() => {
    let active = true;
    const sync = connect(
      load,
      (s) => {
        if (active) replace(s);
      },
      (event) => {
        if (
          active &&
          event.kind === "operationChanged" &&
          Array.isArray(event.payload)
        ) {
          replace((current) =>
            event.revision < current.revision
              ? current
              : {
                  ...current,
                  operations: event.payload as Snapshot["operations"],
                },
          );
          return;
        }
        if (active)
          void load()
            .then(replace)
            .catch(() => setError("Library disconnected. Retry to reconnect."));
      },
    );
    async function start() {
      await sync.reconnect();
      if (native && active) {
        await subscribe((e) => {
          if (active) void sync.event(e);
        });
        if (active) await refresh();
      }
    }
    void start().catch(() => {
      if (active) setError("Unable to connect to the library.");
    });
    const timer = native
      ? window.setInterval(
          () => {
            if (active) void refresh();
          },
          24 * 60 * 60 * 1000,
        )
      : undefined;
    return () => {
      window.clearInterval(timer);
      active = false;
    };
  }, [load, native, refresh]);
  const current = data.products.find((p) => p.id === id);
  function favorite(p: ProductData) {
    void run({
      command: "setPreference",
      productId: p.id,
      revision: p.revision,
      change: { type: "favorite", value: !p.favorite },
    });
  }
  const offline =
    data.status === "offline" ||
    data.status === "invalid" ||
    data.status === "throttled";
  const inlineError =
    (offline && errorSource === "refresh") ||
    (!current &&
      page === "Downloads" &&
      data.operations?.some(
        (op) =>
          op.id === errorSource &&
          ["recovering", "committed", "failed", "waiting"].includes(op.phase),
      ));
  const browse = {
    downloads: nav.downloads,
    products: data.products,
    open,
    favorite,
    run,
    offline,
    operations: data.operations,
  };
  return (
    <Shell
      nav={nav}
      profile={data.profile}
      downloads={
        <Downloads
          showHistory={showHistory}
          items={data.operations ?? []}
          run={run}
        />
      }
      settings={<Settings run={run} data={data} refresh={refresh} />}
      refresh={refresh}
      status={
        loading
          ? "Checking catalog…"
          : data.status === "verified"
            ? "Catalog verified"
            : "Refresh catalog"
      }
      busy={loading}
      detail={!!current}
      banners={
        <>
          {error && !inlineError && <div role="alert">{error}</div>}
          {offline && (
            <div className="offline" role="status">
              <CloudOff size={16} />
              {data.status === "throttled"
                ? "Rate limited · Retry after " + time(data.retryAt)
                : data.status === "invalid"
                  ? "Verification failed"
                  : "Offline · Installed apps still work. Reconnect for updates."}{" "}
              {data.status !== "offline" &&
                " · Last check · " + time(data.lastSuccess)}
              <Button variant="outline" onClick={refresh}>
                Retry
              </Button>
            </div>
          )}
        </>
      }
    >
      {current ? (
        <Product
          key={current.id}
          p={current}
          offline={offline}
          operations={data.operations?.filter(
            (o) => o.productId === current.id,
          )}
          run={run}
          back={() => back(current.id)}
          favorite={favorite}
        />
      ) : (
        <>
          {!data.products.length ? (
            <div className="empty">
              <LibraryBig size={38} />
              <h2>
                {loading ? "Opening your library…" : "No catalog available"}
              </h2>
              <p>
                Refresh the catalog to discover games, applications and plugins.
              </p>
              {!offline && (
                <Button disabled={loading} onClick={refresh}>
                  Retry
                </Button>
              )}
            </div>
          ) : page === "Library" ? (
            <Library {...browse} />
          ) : (
            <Discover {...browse} />
          )}
        </>
      )}
    </Shell>
  );
}
