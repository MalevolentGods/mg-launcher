import { dispatchLive } from "./bridge/live";
import { useCallback, useEffect, useRef, useState } from "react";
import { ArrowDownToLine, RefreshCw } from "lucide-react";
import { Button } from "./components/ui/button";

const interval = 6 * 60 * 60 * 1000;
type Check = {
  current: string;
  update: null | { version: string; notes: string; offer: string };
};

export function LauncherUpdates({
  busy,
  working,
  settings = true,
  version,
}: {
  busy: boolean;
  settings?: boolean;
  version?: string;
  working: (message: string) => void;
}) {
  const [result, setResult] = useState<Check>();
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState("");
  const [dismissed, dismiss] = useState("");
  const [manual, setManual] = useState(false);
  const pending = useRef(false);

  const check = useCallback(async (explicit = false) => {
    if (pending.current) return;
    pending.current = true;
    setChecking(true);
    setManual(explicit);
    setError("");
    if (explicit) dismiss("");
    try {
      setResult(await dispatchLive<Check>({ action: "checkLauncher" }));
    } catch {
      setError("Launcher update check unavailable. Try again later.");
    } finally {
      pending.current = false;
      setChecking(false);
    }
  }, []);
  useEffect(() => {
    void check();
    const timer = window.setInterval(() => void check(), interval);
    return () => window.clearInterval(timer);
  }, [check]);

  const next = result?.update;
  async function install() {
    if (!next || busy || pending.current) return;
    pending.current = true;
    working("Downloading and verifying launcher…");
    setError("");
    try {
      await dispatchLive({ action: "updateLauncher", offer: next.offer });
    } catch (e) {
      setError("Launcher update failed. " + String(e));
      working("");
      pending.current = false;
    }
  }

  if (!settings && !error && (!next || next.offer === dismissed)) return null;
  return (
    <section
      aria-label="Launcher updates"
      className={settings ? "launcher-updates" : "mb-5"}
    >
      {settings && <h2 className="text-xl font-bold">Launcher updates</h2>}
      {next && next.offer !== dismissed ? (
        <div className="rounded-xl border border-primary/40 bg-primary/5 p-4 flex items-center justify-between gap-6">
          <div>
            <h2 className="font-bold text-primary">
              MG Launcher {next.version} available
            </h2>
            <p className="mt-1 text-sm whitespace-pre-line">{next.notes}</p>
            <p className="text-xs text-zinc-400 mt-2">
              The launcher will restart. Installed products and settings stay in
              place. Resume paused transfers in Downloads after restart.
            </p>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() => dismiss(next.offer)}
            >
              Later
            </Button>
            <Button disabled={busy || checking} onClick={install}>
              <ArrowDownToLine size={16} />
              Update and restart
            </Button>
          </div>
        </div>
      ) : null}
      <div
        className="flex flex-wrap items-center gap-3 text-xs text-zinc-400 mt-2"
        role="status"
      >
        {settings && (result?.current || version) && (
          <span>MG Launcher {result?.current || version}</span>
        )}
        {error ? (
          <span className="text-amber-200">{error}</span>
        ) : manual && !checking && !next ? (
          <span>Up to date</span>
        ) : null}
        {settings && (
          <button
            className="flex gap-1.5 items-center hover:text-white disabled:opacity-60"
            disabled={checking || busy}
            onClick={() => check(true)}
          >
            <RefreshCw size={13} className={checking ? "animate-spin" : ""} />
            {checking
              ? "Checking for launcher updates…"
              : "Check for launcher updates"}
          </button>
        )}
      </div>
    </section>
  );
}
