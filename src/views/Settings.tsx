import { version } from "../../package.json";
import { useState } from "react";
import { UpdateSettings } from "./UpdateSettings";
import { FolderOpen, RefreshCw } from "lucide-react";
import { Button } from "../components/ui/button";
import type { Location, Snapshot, Send } from "../bridge/models";
export function time(seconds?: number) {
  return seconds
    ? new Date(seconds * 1000).toLocaleString()
    : "Never checked successfully";
}
export function Settings({
  data,
  run,
  refresh,
}: {
  data: Snapshot;
  run: Send;
  refresh: () => void;
}) {
  const [offer, offerUpdate] = useState<{
      updateId: string;
      version: string;
      notes?: string;
    }>(),
    [message, setMessage] = useState("");
  async function check() {
    const result = (await run({ command: "checkLauncher" })) as
      typeof offer | null;
    offerUpdate(result ?? undefined);
    setMessage(
      result === null ? "Rehearsal complete. No newer fixture version." : "",
    );
  }
  async function apply() {
    if (
      offer &&
      (await run({ command: "applyLauncher", updateId: offer.updateId }))
    ) {
      offerUpdate(undefined);
      setMessage(
        "Update rehearsal complete. The launcher binary is unchanged.",
      );
    }
  }
  async function choose() {
    const picked = (await run({
      command: "chooseRoot",
      purpose: "default",
    })) as Location | null;
    if (picked) await run({ command: "setDefaultRoot", rootId: picked.rootId });
  }
  return (
    <div className="settings">
      <section className="setting">
        <div>
          <h2>Default library</h2>
          <p>{data.folder ?? "Folder unavailable"}</p>
          <small>
            Use Library or Alternate in this test profile. Existing
            installations stay in place.
          </small>
        </div>
        <Button variant="outline" onClick={choose}>
          <FolderOpen size={17} /> Choose folder
        </Button>
      </section>
      <section className="setting">
        <div>
          <h2>Catalog</h2>
          <p>Last successful check · {time(data.lastSuccess)}</p>
        </div>
        <Button variant="outline" onClick={refresh}>
          <RefreshCw size={16} /> Refresh
        </Button>
      </section>
      {data.products
        .filter((p) => p.installed)
        .map((p) => (
          <UpdateSettings key={p.id} run={run} p={p} />
        ))}
      {data.products
        .filter((p) => p.category === "plugin")
        .map((p) => (
          <section className="setting" key={p.id}>
            <div className="grow">
              <h2>{p.name} locations</h2>
              {p.parts
                ?.filter((part) => !p.installed || part.selected)
                .map((part) => (
                  <div className="location" key={part.id}>
                    <p>
                      {part.label} · {part.location}
                    </p>
                    {p.installed && p.health === "ready" && part.selected && (
                      <Button
                        variant="outline"
                        aria-label={
                          "Open folder for " + p.name + " " + part.label
                        }
                        onClick={() =>
                          run({
                            command: "openFolder",
                            productId: p.id,
                            componentId: part.id,
                          })
                        }
                      >
                        <FolderOpen size={16} />
                        Open folder
                      </Button>
                    )}
                  </div>
                ))}
            </div>
          </section>
        ))}
      <section className="setting">
        <div>
          <h2>Launcher update rehearsal</h2>
          <p>Installed version {version} · Signed test data only.</p>
          <p role="status">{offer?.notes || message}</p>
        </div>
        {offer ? (
          <Button onClick={apply}>Simulate update to {offer.version}</Button>
        ) : (
          <Button variant="outline" onClick={check}>
            Check launcher
          </Button>
        )}
      </section>
    </div>
  );
}
