import { PluginSelection } from "./PluginSelection";
import { useState, useRef, useEffect } from "react";
import { ArrowLeft, Download, Play } from "lucide-react";
import { Button } from "../components/ui/button";
import { Artwork } from "../components/Artwork";
import { Favorite } from "./Discover";
import {
  category,
  type ProductData,
  type Send,
  type Quote,
  type Location,
  type Browse,
} from "../bridge/models";
function size(bytes: number) {
  return new Intl.NumberFormat().format(bytes) + " bytes";
}
export function Product({
  p,
  back,
  run,
  favorite,
}: {
  p: ProductData;
  back: () => void;
  run: Send;
  favorite: Browse["favorite"];
}) {
  const [quote, setQuote] = useState<Quote>(),
    [location, setLocation] = useState<Location>(),
    [busy, setBusy] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null),
    preview = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (quote) preview.current?.showModal?.();
  }, [quote]);
  const available = p.category !== "plugin" && !p.reason && !!p.version;
  async function choose() {
    const chosen = (await run({
      command: "chooseRoot",
      purpose: "product",
    })) as Location | null;
    if (chosen) setLocation(chosen);
  }
  async function install() {
    const q = (await run({
      command: "preview",
      action: "install",
      productId: p.id,
      selection: { rootId: location?.rootId },
    })) as Quote | undefined;
    setQuote(q);
  }
  function close() {
    setQuote(undefined);
    trigger.current?.focus();
  }
  async function confirm() {
    if (!quote || busy) return;
    setBusy(true);
    close();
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
      <Button variant="ghost" className="mb-4 pl-0" onClick={back}>
        <ArrowLeft size={16} />
        Back
      </Button>
      <section className={"hero " + (p.category !== "game" ? "detail" : "")}>
        <Artwork product={p} />
        <div className="hero-copy">
          <div className="eyebrow">{category[p.category]}</div>
          <h1>{p.name}</h1>
          <p>{p.description}</p>
          <div className="flex gap-3">
            {p.installed ? (
              <Button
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
            ) : available ? (
              <Button ref={trigger} disabled={busy} onClick={install}>
                <Download size={16} />
                {busy ? "Installing…" : "Install"}
              </Button>
            ) : null}
            <Favorite p={p} click={favorite} />
          </div>
        </div>
      </section>
      <section className="setting">
        <div>
          <h2>
            {p.installed
              ? "Installed " + p.installed
              : "Available version " + (p.version ?? "—")}
          </h2>
          <p>
            {p.reason ??
              (available
                ? "Compatible with this device"
                : "Audio installation is unavailable in this build.")}
          </p>
          {location && <small>{location.path}</small>}
        </div>
        {!p.installed && available && (
          <Button variant="outline" onClick={choose}>
            Change folder
          </Button>
        )}
      </section>
      <section className="setting">
        <div>
          <h2>Release notes · {p.version}</h2>
          <p>{p.notes}</p>
        </div>
      </section>
      {p.parts?.length ? (
        <PluginSelection key={p.version} parts={p.parts} />
      ) : null}
      {quote && (
        <dialog
          ref={preview}
          open={
            typeof HTMLDialogElement.prototype.showModal !== "function" ||
            undefined
          }
          aria-labelledby="install-title"
          onCancel={close}
        >
          <h2 id="install-title">
            Install {p.name} {p.version}
          </h2>
          <dl>
            {[
              ["Components", quote.components.join(", ")],
              ["Download", size(quote.bytes)],
              ["Peak disk space", size(quote.peak)],
              ["Location", quote.destination],
              ["Permissions", "Current user · No administrator access"],
            ].map(([name, value]) => (
              <div key={name}>
                <dt>{name}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
          <footer>
            <Button variant="ghost" onClick={close}>
              Cancel
            </Button>
            <Button onClick={confirm}>Confirm</Button>
          </footer>
        </dialog>
      )}
    </>
  );
}
