import { Confirmation } from "./Confirmation";
import { PluginSelection } from "./PluginSelection";
import { useState, useRef, useEffect } from "react";
import { ArrowLeft, Download, Play } from "lucide-react";
import { Button } from "../components/ui/button";
import { Artwork } from "../components/Artwork";
import { Favorite } from "./Discover";
import { UpdateSettings } from "./UpdateSettings";
import { VersionActions, type Preview } from "./VersionActions";
import {
  category,
  type ProductData,
  type Send,
  type Quote,
  type Location,
  type Browse,
  type Operation,
} from "../bridge/models";
import { Downloads } from "./Downloads";
export function Product({
  p,
  back,
  run,
  favorite,
  offline = false,
  operations = [],
}: {
  p: ProductData;
  back: () => void;
  run: Send;
  favorite: Browse["favorite"];
  offline?: boolean;
  operations?: Operation[];
}) {
  const [quote, setQuote] = useState<Quote>(),
    [location, setLocation] = useState<Location>(),
    [busy, setBusy] = useState(false),
    [manage, toggle] = useState(false),
    [report, setReport] = useState("");
  const firstAction = useRef<HTMLButtonElement>(null),
    backButton = useRef<HTMLButtonElement>(null),
    returnAfter = useRef<"install" | "uninstall" | null>(null),
    trigger = useRef<HTMLElement | null>(null);
  useEffect(() => {
    if (!returnAfter.current || busy) return;
    if ((returnAfter.current === "install") !== Boolean(p.installed)) return;
    returnAfter.current = null;
    if (document.activeElement === document.body) {
      const action = firstAction.current;
      (action && !action.disabled ? action : backButton.current)?.focus();
    }
  }, [p.installed, busy]);
  const plugin = p.category === "plugin",
    active = operations.filter(
      (o) => !["complete", "failed", "cancelled"].includes(o.phase),
    ),
    blocked =
      !!active.length ||
      busy ||
      p.health === "recovering" ||
      p.health === "unavailable";
  const preview: Preview = async (action, selection = {}) => {
    trigger.current = document.activeElement as HTMLElement;
    const q = (await run({
      command: "preview",
      action,
      productId: p.id,
      selection:
        action === "install"
          ? { ...selection, rootId: location?.rootId }
          : selection,
    })) as Quote | undefined;
    if (q) setQuote({ ...q, action });
  };
  function close() {
    setQuote(undefined);
    trigger.current?.focus();
  }
  async function confirm() {
    if (!quote || busy || quote.elevation !== false) return;
    setBusy(true);
    close();
    setReport("");
    try {
      const receipt = await run({
        command: "confirm",
        quoteId: quote.quoteId,
        requestId: crypto.randomUUID(),
      });
      if (receipt) {
        if (quote.action === "install" || quote.action === "uninstall")
          returnAfter.current = quote.action;
        toggle(false);
      }
    } finally {
      setBusy(false);
    }
  }
  async function verify() {
    const result = (await run({ command: "verify", productId: p.id })) as
      | { missing: string[]; modified: string[]; preserved: string[] }
      | undefined;
    if (result)
      setReport(
        [
          ...result.missing.map((f) => "Missing · " + f),
          ...result.modified.map((f) => "Modified · " + f),
          ...result.preserved.map((f) => "Preserved · " + f),
        ].join("\n") || "Verified all managed files.",
      );
  }
  async function choose() {
    const picked = (await run({
      command: "chooseRoot",
      purpose: "product",
    })) as Location | null;
    if (picked) setLocation(picked);
  }
  return (
    <>
      <div className="product-nav">
        <Button
          ref={backButton}
          autoFocus
          variant="ghost"
          className="pl-0"
          onClick={back}
        >
          <ArrowLeft size={16} />
          Back
        </Button>
        <strong>{p.name}</strong>
        {p.installed && <span>Installed · {p.installed}</span>}
      </div>
      <section className={"hero " + (p.category !== "game" ? "detail" : "")}>
        <Artwork product={p} />
        <div className="hero-copy">
          <div className="eyebrow">{category[p.category]}</div>
          <h1>{p.name}</h1>
          <p>{p.description}</p>
          <div className="flex flex-wrap gap-3">
            {p.installed ? (
              <>
                {(!plugin || p.selected?.includes("portable")) && (
                  <Button
                    ref={firstAction}
                    disabled={p.health !== "ready"}
                    onClick={() =>
                      run({
                        command: "launch",
                        productId: p.id,
                        componentId: "portable",
                      })
                    }
                  >
                    <Play size={16} />
                    {p.category === "game" ? "Play" : "Launch"}
                  </Button>
                )}
                {plugin && (
                  <Button
                    disabled={blocked}
                    aria-expanded={manage}
                    onClick={() => toggle(!manage)}
                  >
                    Manage
                  </Button>
                )}
                {p.update && (
                  <Button
                    variant="outline"
                    disabled={blocked || offline || p.health !== "ready"}
                    onClick={() => preview("update")}
                  >
                    Update
                  </Button>
                )}
              </>
            ) : (
              !plugin &&
              !p.reason &&
              p.version && (
                <Button
                  ref={firstAction}
                  disabled={offline || blocked}
                  onClick={() => preview("install")}
                >
                  <Download size={16} />
                  Install
                </Button>
              )
            )}
            <Favorite p={p} click={favorite} />
          </div>
        </div>
      </section>
      {p.approval && (
        <section className="setting">
          <div role="status">
            <h2>Awaiting approval · {p.approval.version}</h2>
            <p>{p.approval.reason}</p>
          </div>
          <Button
            disabled={offline || blocked}
            onClick={() => preview("update")}
          >
            Review
          </Button>
          <Button
            variant="outline"
            onClick={() =>
              run({
                command: "control",
                operationId: p.approval!.id,
                action: "cancel",
              })
            }
          >
            Cancel
          </Button>
        </section>
      )}
      {active.length > 0 && <Downloads items={active} run={run} />}
      <section className="setting">
        <div>
          <h2>
            <span role="status" aria-label="Installation status">
              {p.installed
                ? "Installed " + p.installed + " · " + p.health
                : "Available version " + (p.version ?? "—")}
            </span>
          </h2>
          <p>
            {p.reason ??
              (plugin
                ? "Isolated test folder only. No DAW rescan is needed."
                : "Compatible with this device")}
          </p>
          {location && <small>{location.path}</small>}
        </div>
        {!p.installed && !p.reason && (
          <Button variant="outline" onClick={choose}>
            Change folder
          </Button>
        )}
      </section>
      {plugin && p.parts?.length && (!p.installed || manage) ? (
        <PluginSelection
          key={[p.installed, ...(p.selected ?? [])].join(",")}
          parts={
            location
              ? p.parts.map((part) => ({
                  ...part,
                  location: part.location.replace(
                    /^(Library|Alternate)(?=[/\\])/,
                    location.path,
                  ),
                }))
              : p.parts
          }
          installed={!!p.installed}
          disabled={blocked || (!p.installed && offline)}
          review={(components) =>
            preview(p.installed ? "components" : "install", { components })
          }
        />
      ) : null}
      <section className="setting">
        <div>
          <h2>Release notes · {p.version ?? "Unavailable"}</h2>
          <p>{p.notes}</p>
        </div>
      </section>
      {p.installed && (
        <>
          <UpdateSettings p={p} run={run} />
          {!blocked && (
            <VersionActions p={p} preview={preview} offline={offline} />
          )}
          <section className="setting">
            <div>
              <h2>Managed files</h2>
              <p
                role="status"
                aria-label="Verification result"
                className="whitespace-pre-line"
              >
                {report}
              </p>
            </div>
            <div className="flex gap-2">
              <Button disabled={blocked} variant="outline" onClick={verify}>
                Verify
              </Button>
              {p.health === "damaged" && (
                <Button
                  disabled={blocked || offline || !p.repairable}
                  onClick={() => preview("repair")}
                >
                  Repair
                </Button>
              )}
              <Button
                disabled={blocked}
                variant="ghost"
                onClick={() => preview("uninstall")}
              >
                Uninstall
              </Button>
            </div>
          </section>
        </>
      )}
      {quote && (
        <Confirmation p={p} quote={quote} close={close} confirm={confirm} />
      )}
    </>
  );
}
