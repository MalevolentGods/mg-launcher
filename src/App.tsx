import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import {
  Compass,
  CloudDownload,
  LibraryBig,
  Settings2,
  RefreshCw,
  CloudOff,
} from "lucide-react";
import { Button } from "./components/ui/button";
import mark from "./mark.svg";
import { request, connect, subscribe } from "./bridge/client";
import type { Send, Snapshot, ProductData } from "./bridge/models";
import { Discover } from "./views/Discover";
import { Library } from "./views/Library";
import { Settings, time } from "./views/Settings";
import { Downloads } from "./views/Downloads";
import { Product } from "./views/Product";

const pages = [
  ["Discover", Compass],
  ["Library", LibraryBig],
  ["Downloads", CloudDownload],
  ["Settings", Settings2],
] as const;
const initial: Snapshot = {
  products: [],
  status: "unchecked",
  revision: 0,
  profile: "Development",
  folder: undefined,
};
export function App({ send = request }: { send?: Send }) {
  const [data, replace] = useState(initial),
    [page, go] = useState("Discover"),
    [showHistory, setHistory] = useState(false),
    [id, open] = useState<string>(),
    [error, setError] = useState(""),
    [errorSource, source] = useState<string>(),
    [loading, busy] = useState(false);
  const returnTo = useRef<string | undefined>(undefined);
  useLayoutEffect(() => {
    if (id || !returnTo.current) return;
    const target = Array.from(
      document.querySelectorAll<HTMLButtonElement>("[data-details]"),
    ).find((button) => button.dataset.details === returnTo.current);
    (
      target ??
      document.querySelector<HTMLButtonElement>('nav [aria-current="page"]')
    )?.focus();
    returnTo.current = undefined;
  }, [id]);
  const native = send === request;
  const load = useCallback(
    async () => (await send({ command: "snapshot" })) as Snapshot,
    [send],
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
            "The library is unavailable. Start the isolated test profile and retry.",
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
      if (active)
        setError("Open the isolated fixture build to connect to a library.");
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
    downloads: (history: boolean) => {
      setHistory(history);
      go("Downloads");
      open(undefined);
      document.documentElement.scrollTop = 0;
    },
    products: data.products,
    open,
    favorite,
    run,
    offline,
    operations: data.operations,
  };
  return (
    <>
      <header>
        <div className="frame bar">
          <div className="brand">
            <img src={mark} width="34" height="34" alt="" />
            MG Launcher
          </div>
          <nav>
            {pages.map(([label, Icon]) => (
              <button
                key={label}
                onClick={() => {
                  setHistory(false);
                  go(label);
                  document.documentElement.scrollTop = 0;
                  open(undefined);
                }}
                aria-current={page === label ? "page" : undefined}
              >
                <Icon size={17} />
                {label}
              </button>
            ))}
          </nav>
          <span className="profile">{data.profile}</span>
        </div>
      </header>
      <main className="frame">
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
        {current ? (
          <Product
            key={current.id}
            p={current}
            offline={offline}
            operations={data.operations?.filter(
              (o) => o.productId === current.id,
            )}
            run={run}
            back={() => {
              returnTo.current = current.id;
              open(undefined);
            }}
            favorite={favorite}
          />
        ) : (
          <>
            <div className="title">
              <h1>{page}</h1>
              <button
                onClick={refresh}
                disabled={loading}
                aria-label="Refresh catalog"
                className="status"
              >
                <RefreshCw
                  className={loading ? "animate-spin" : ""}
                  size={15}
                />
                {loading
                  ? "Checking catalog…"
                  : data.status === "verified"
                    ? "Catalog verified"
                    : "Refresh catalog"}
              </button>
            </div>
            {page === "Downloads" ? (
              <Downloads
                showHistory={showHistory}
                items={data.operations ?? []}
                run={run}
              />
            ) : page === "Settings" ? (
              <Settings run={run} data={data} refresh={refresh} />
            ) : !data.products.length ? (
              <div className="empty">
                <LibraryBig size={38} />
                <h2>
                  {loading ? "Opening your library…" : "No catalog available"}
                </h2>
                <p>
                  Connect to the fixture service to discover games, applications
                  and plugins.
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
      </main>
    </>
  );
}
